//! Design tokens, document language/direction bindings, and the root font rule
//! are source edits. Previewing another locale never calls these operations.
use super::*;
use crate::{
    css::{
        mutation::{append, replace},
        selector::Selector,
        syntax::{Declaration, Rule, Sheet},
    },
    html::{Document, patched},
};

pub(crate) fn locale(tag: &str) -> Option<String> {
    let tag = tag.trim().replace('_', "-").to_ascii_lowercase();
    if tag.is_empty() || tag == "default" {
        return Some("default".into());
    }
    if tag.len() > 63 {
        return None;
    }
    let mut parts = tag.split('-');
    let first = parts.next()?;
    if !first.bytes().all(|b| b.is_ascii_alphabetic())
        || first.len() > 8
        || first.len() < 2 && (!matches!(first, "x" | "i") || !tag.contains('-'))
    {
        return None;
    }
    let mut result = first.to_string();
    for part in parts {
        if part.is_empty() || part.len() > 8 || !part.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        result.push('-');
        if part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()) {
            result.push_str(&part.to_ascii_uppercase())
        } else if part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphabetic()) {
            result.push_str(&part[..1].to_ascii_uppercase());
            result.push_str(&part[1..])
        } else {
            result.push_str(part)
        }
    }
    Some(result)
}

fn token_name(name: &str) -> bool {
    name.strip_prefix("--")
        .is_some_and(|s| !s.starts_with("og-") && html::identifier(s))
}
fn token_list(sheet: &Sheet) -> Vec<Value> {
    let mut tokens = Vec::<Value>::new();
    for rule in &sheet.rules {
        if !rule.at.is_empty()
            || !rule
                .selectors
                .iter()
                .any(|s| s.raw == CONTRACT["designTokens"]["selector"])
        {
            continue;
        }
        for d in &rule.declarations {
            if !token_name(&d.name) {
                continue;
            }
            let category = d.name[2..].split('-').next().unwrap_or("token");
            tokens.retain(|t| t["name"] != d.name);
            tokens.push(json!({"name":d.name,"category":category,"reference":format!("var({})",d.name),"value":d.value}));
        }
    }
    tokens
}
impl Project {
    pub fn language(&mut self, args: &Args) -> Result<Value> {
        match args.command.as_str() {
            c if c.starts_with("design-token ") => self.design_token(args),
            c if c.starts_with("locale-typography ") => self.typography(args),
            _ => self.i18n(args),
        }
    }
    pub fn design_token(&mut self, args: &Args) -> Result<Value> {
        let path = self.library.clone();
        let css = self.source(&path)?;
        let sheet = Sheet::parse(&css, &[]);
        let mut result = json!({"schemaVersion":SCHEMA,"path":display(&path),"diagnostics":[],"tokens":token_list(&sheet)});
        if args.command == "design-token list" {
            return Ok(result);
        }
        let key = args.need("name")?.trim();
        let value = match args.command.as_str() {
            "design-token set" => args.need("value")?.trim(),
            "design-token remove" => "",
            _ => {
                return Err(Failure::usage(
                    "design-token は list / set / remove を指定してください。",
                ));
            }
        };
        result["updated"] = json!(false);
        if !token_name(key) {
            result["diagnostics"] = json!([error(
                "invalid-design-token-name",
                format!(
                    "{key} は design token として保存できる CSS custom property 名ではありません。"
                ),
                &path,
                None
            )]);
            return Err(Failure::response(result));
        }
        if !value.is_empty() && !css::values::valid(key, value) {
            result["diagnostics"] = json!([error(
                "invalid-design-token-value",
                "CSS カスタムプロパティには単一の値を指定してください。",
                &path,
                None
            )]);
            return Err(Failure::response(result));
        }
        let root = text(&CONTRACT["designTokens"], "selector");
        let winner = sheet
            .rules
            .iter()
            .filter(|r| r.at.is_empty() && r.selectors.iter().any(|s| s.raw == root))
            .flat_map(|r| {
                r.declarations
                    .iter()
                    .filter(|d| d.name == key)
                    .map(move |d| (r, d))
            })
            .max_by_key(|(_, d)| (d.important, d.order));
        let next = if let Some((r, d)) = winner {
            patched(&css, vec![replace(&css, r, d, value)])?
        } else if !value.is_empty() {
            append(&css, root, &[], key, value, false)?
        } else {
            css.clone()
        };
        let items = token_list(&Sheet::parse(&next, &[]));
        if let Some(token) = items.iter().find(|t| t["name"] == key) {
            result["token"] = token.clone()
        }
        result["tokens"] = Value::Array(items);
        if next != css {
            self.stage(&path, Some(next.into_bytes()))?;
            result["updated"] = json!(true);
        }
        Ok(result)
    }

    pub fn document_context(&mut self, args: &Args) -> Result<Value> {
        let card = self.target(args)?;
        let path = card.path(self)?;
        let html = self.source(&path)?;
        let doc = Document::parse(&html, &path);
        let root = doc.elements.iter().find(|e| e.tag == "html");
        let get = |k: &str, attr: &str, default: &str| -> String {
            args.get(k)
                .or_else(|| root.and_then(|e| e.data(attr)).map(|a| a.value.as_str()))
                .unwrap_or(default)
                .trim()
                .to_owned()
        };
        let lang = get("lang", "lang", "");
        let dir = get("dir", "dir", "").to_ascii_lowercase();
        let ls = get("lang-source", "data-og-lang-source", "literal");
        let ds = get("dir-source", "data-og-dir-source", "literal");
        let lf = if ls == "binding" {
            get("lang-field", "data-og-lang-field", "")
        } else {
            String::new()
        };
        let df = if ds == "binding" {
            get("dir-field", "data-og-dir-field", "")
        } else {
            String::new()
        };
        if !matches!(ls.as_str(), "binding" | "literal")
            || !matches!(ds.as_str(), "binding" | "auto" | "literal")
        {
            return Err(Failure::usage(
                "lang-source / dir-source の指定が不正です。",
            ));
        }
        let mut out = json!({"schemaVersion":SCHEMA,"updated":false,"path":display(&path),"diagnostics":[],
            "context":{"langSource":ls,"langValue":lang,"langField":lf,"dirSource":ds,"dirValue":dir,"dirField":df}});
        let mut reject = |code: &str, msg: &str| {
            out["diagnostics"] = json!([error(code, msg, &path, None)]);
            Failure::response(out.clone())
        };
        let e =
            root.ok_or_else(|| reject("missing-html-root", "<html> 開始タグが見つかりません。"))?;
        if ls == "binding" && lf.is_empty() {
            return Err(reject(
                "missing-lang-field",
                "HTML Lang の Binding には field 名が必要です。",
            ));
        }
        if ds == "binding" && df.is_empty() {
            return Err(reject(
                "missing-dir-field",
                "Text Dir の Binding には field 名が必要です。",
            ));
        }
        if !matches!(dir.as_str(), "" | "ltr" | "rtl" | "auto") {
            return Err(reject(
                "invalid-dir-value",
                "dir 属性の fallback は ltr / rtl / auto のいずれか、または空にしてください。",
            ));
        }
        let mut patches = Vec::new();
        for (k, v) in [
            ("lang", lang),
            ("data-og-lang-source", ls),
            ("data-og-lang-field", lf),
            ("dir", dir),
            ("data-og-dir-source", ds),
            ("data-og-dir-field", df),
        ] {
            patches.push(e.patch_attr(&html, k, (!v.is_empty()).then_some(v.as_str()))?);
        }
        let next = patched(&html, patches)?;
        if next != html {
            self.stage(&path, Some(next.into_bytes()))?;
            out["updated"] = json!(true)
        }
        Ok(out)
    }
}

struct Family<'a> {
    rule: &'a Rule,
    selector: &'a Selector,
    declaration: &'a Declaration,
    base: &'a str,
    locale: String,
}
impl Family<'_> {
    fn rank(&self) -> (bool, css::selector::Specificity, usize) {
        (
            self.declaration.important,
            self.selector.specificity,
            self.declaration.order,
        )
    }
    fn json(&self) -> Value {
        let at = self
            .rule
            .at
            .iter()
            .map(|s| {
                let (name, prelude) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
                json!({"name":name.trim_start_matches('@'),"prelude":prelude.trim()})
            })
            .collect::<Vec<_>>();
        json!({"locale":self.locale,"selector":self.selector.raw,"property":"font-family","value":self.declaration.value,
            "important":self.declaration.important,"sourceOrder":self.declaration.order,"atRules":at})
    }
}
fn families<'a>(sheet: &'a Sheet, doc: &Document, index: Option<usize>) -> Vec<Family<'a>> {
    let mut all = Vec::new();
    for r in &sheet.rules {
        for s in &r.selectors {
            let (base, locale) = if let Some((b, v)) = s.raw.rsplit_once(":lang(")
                && let Some(tag) = v.strip_suffix(')')
            {
                let Some(tag) = locale(tag.trim().trim_matches(['\'', '"'])) else {
                    continue;
                };
                (b, tag)
            } else {
                (s.raw.as_str(), "default".to_owned())
            };
            if let Some(i) = index {
                if !Selector::parse(base).is_some_and(|p| p.matches(doc, i, None, None)) {
                    continue;
                }
            } else if base != ":root" {
                continue;
            }
            for d in &r.declarations {
                if d.name == "font-family" {
                    all.push(Family {
                        rule: r,
                        selector: s,
                        declaration: d,
                        base,
                        locale: locale.clone(),
                    })
                }
            }
        }
    }
    all
}
fn declarations(items: &[Family], root: &str) -> Value {
    let mut list = items.iter().filter(|f| f.base == root).collect::<Vec<_>>();
    list.sort_by_key(|f| (f.locale != "default", &f.locale, f.declaration.order));
    Value::Array(list.iter().map(|f| f.json()).collect())
}
impl Project {
    pub fn typography(&mut self, args: &Args) -> Result<Value> {
        let card = self.target(args)?;
        let html_path = card.path(self)?;
        let html = self.source(&html_path)?;
        let doc = Document::parse(&html, &html_path);
        let path = html_path.with_extension("css");
        if path == self.library {
            return Err("言語別の書体と共有 CSS が重複しています。".into());
        }
        let css = String::from_utf8(self.read(&path)?.unwrap_or_default())
            .map_err(|_| "CSS は UTF-8 が必要です。")?;
        let sheet = Sheet::parse(&css, &[]);
        let parent = doc
            .elements
            .iter()
            .position(|el| el.tag == "body")
            .or_else(|| doc.elements.iter().position(|el| el.tag == "html"));
        let mut candidates = doc.elements.iter().enumerate().filter(|(_, e)| {
            e.parent == parent && !vocabulary::NON_OPERATIONAL.contains(&e.tag.as_str())
        });
        let index = match (candidates.next(), candidates.next()) {
            (Some((i, _)), None) => Some(i),
            _ => doc.elements.iter().position(|e| e.tag == "html"),
        };
        let items = families(&sheet, &doc, index);
        let root = items
            .iter()
            .max_by_key(|f| (f.locale == "default", f.rule.at.is_empty(), f.rank()))
            .map(|f| f.base.to_owned())
            .or_else(|| {
                index.and_then(|i| {
                    let el = &doc.elements[i];
                    if html::identifier(el.val("id")) {
                        Some(format!("#{}", el.val("id")))
                    } else if !el.key().is_empty() && !el.key().contains(['\n', '\r', '\\']) {
                        Some(format!(
                            "[data-og-internal-id=\"{}\"]",
                            el.key().replace('"', "\\\"")
                        ))
                    } else if html::custom(&el.tag) {
                        Some(el.tag.clone())
                    } else {
                        None
                    }
                })
            })
            .unwrap_or_else(|| ":root".into());
        let mut out = json!({"schemaVersion":SCHEMA,"resourceID":card.data(self)["internalID"],"segment":card.keys().1,
            "path":display(&path),"declarations":declarations(&items,&root),"diagnostics":[]});
        if args.command == "locale-typography list" {
            out["rootSelector"] = json!(root);
            return Ok(out);
        }
        let value = match args.command.as_str() {
            "locale-typography set" => args.need("value")?.trim(),
            "locale-typography remove" => "",
            _ => {
                return Err(Failure::usage(
                    "locale-typography は list / set / remove を指定してください。",
                ));
            }
        };
        let raw = args.get("locale").unwrap_or("default");
        let Some(tag) = locale(raw) else {
            out["locale"] = json!(raw);
            out["selector"] = json!(root);
            out["updated"] = json!(false);
            out["property"] = json!("font-family");
            out["value"] = json!(value);
            out["diagnostics"] = json!([error(
                "invalid-locale-typography-locale",
                format!("{raw} は selector-safe な BCP 47 locale tag ではありません。"),
                &path,
                None
            )]);
            return Err(Failure::response(out));
        };
        if !value.is_empty() && !css::values::valid("font-family", value) {
            return Err("書体には CSS の font-family を指定してください。".into());
        }
        let existing = items
            .iter()
            .filter(|f| f.base == root && f.locale == tag)
            .max_by_key(|f| f.rank());
        let selector = existing.map(|f| f.selector.raw.clone()).unwrap_or_else(|| {
            if tag == "default" {
                root.clone()
            } else {
                format!("{root}:lang(\"{tag}\")")
            }
        });
        let anchor = items.iter().filter(|f| f.base == root).max_by_key(|f| {
            (
                f.locale == "default",
                f.locale == "default" && f.rule.at.is_empty(),
                f.rank(),
            )
        });
        let next = if let Some(f) = existing {
            patched(&css, vec![replace(&css, f.rule, f.declaration, value)])?
        } else if value.is_empty() {
            css.clone()
        } else if let Some(f) = anchor
            && !sheet
                .rules
                .iter()
                .any(|r| r.selectors.iter().any(|s| s.raw == selector))
        {
            let pos = f.rule.full.end;
            let indentation = css[..f.rule.full.start]
                .rsplit('\n')
                .next()
                .unwrap_or_default();
            let indent = if indentation.trim().is_empty() {
                indentation
            } else {
                ""
            };
            patched(
                &css,
                vec![(
                    pos..pos,
                    format!("\n{indent}{selector} {{\n{indent}  font-family: {value};\n{indent}}}"),
                )],
            )?
        } else {
            append(&css, &selector, &[], "font-family", value, false)?
        };
        out["locale"] = json!(tag);
        out["selector"] = json!(selector);
        out["updated"] = json!(next != css);
        out["property"] = json!("font-family");
        out["value"] = json!(value);
        out["declarations"] =
            declarations(&families(&Sheet::parse(&next, &[]), &doc, index), &root);
        if next != css {
            self.stage(&path, Some(next.into_bytes()))?
        }
        Ok(out)
    }
}
