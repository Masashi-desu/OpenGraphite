//! Inspect implementation scripts as text. Bindings and dynamic load paths are
//! never executed or interpolated into file system commands.
use super::*;
use crate::{
    graph::Graph,
    html::{Document, patched},
    project::Card,
};
use og_storage::digest;
use regex::Regex;

const DEFAULT_PATH: &str = "/locales/{{lng}}.json";
const RUNTIME: &str = include_str!("../../../public/i18n.js");
static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\b(?:import|export)\s*(?:(?:[^;'"\n]+?)\s+from\s*|\(\s*)?["']([^"']+)["']"#)
        .unwrap()
});

fn config(source: &str) -> Option<Value> {
    static INIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bi18n\.init\s*\(\s*\{").unwrap());
    static KEY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)(?:^|[,{])\s*["']?(lng|fallbackLng|loadPath)["']?\s*:\s*"#).unwrap()
    });
    let start = INIT.find(source)?.end();
    let end = css::syntax::delimiter(source, start, source.len(), b"}")?;
    let obj = source.get(start..end)?;
    let mut values = json!({});
    for m in KEY.captures_iter(obj) {
        let key = &m[1];
        let i = m.get(0)?.end();
        let end = css::syntax::delimiter(obj, i, obj.len(), b",}")?;
        let raw = obj.get(i..end)?.trim();
        if raw.is_empty() {
            continue;
        }
        let q = raw.as_bytes()[0];
        values[key] = if raw.len() >= 2
            && matches!(q, b'\'' | b'"')
            && raw.as_bytes().last() == Some(&q)
            && !raw[1..raw.len() - 1].contains(q as char)
        {
            let literal = serde_json::from_str::<String>(raw)
                .unwrap_or_else(|_| raw[1..raw.len() - 1].to_owned());
            json!({"source":"literal","editable":true,"value":literal})
        } else {
            json!({"source":"external","editable":false,"expression":raw})
        };
    }
    Some(values)
}

fn translation_revision(path: &Path, key: &str, value: Option<&Value>) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(path, key, value))?))
}

fn valid_locale(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn requested(args: &Args) -> Result<Vec<String>> {
    let mut locales = Vec::new();
    for part in args
        .get("locales")
        .unwrap_or("ja,eng")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !valid_locale(part) {
            return Err("locale の指定が不正です。".into());
        }
        if !locales.iter().any(|v| v == part) {
            locales.push(part.to_owned())
        }
    }
    Ok(locales)
}

impl Project {
    fn script_config(
        &self,
        base: &Url,
        specifier: &str,
        visited: &mut HashSet<PathBuf>,
        depth: u8,
    ) -> Option<(String, Value)> {
        let src = specifier.split(['?', '#']).next()?;
        if depth > 12
            || visited.len() >= 1024
            || src.is_empty()
            || src.starts_with("//")
            || src.contains([':', '\\'])
        {
            return None;
        }
        let file = file_path(&html::resolve_url(&self.public, base, src)?).ok()?;
        let file = self.resolve(&file).ok()?;
        if !file.starts_with(&self.public) || !visited.insert(file.clone()) {
            return None;
        }
        let code = self.source(&file).ok()?;
        if let Some(value) = config(&code) {
            return Some((display(&file), value));
        }
        let url = Url::parse(&as_uri(&file)).ok()?;
        for captures in IMPORT.captures_iter(&code) {
            if let Some(found) = self.script_config(&url, &captures[1], visited, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    fn config_source(&self, path: &Path, doc: &Document) -> Option<(String, Value)> {
        let base = doc.base(&self.public).ok()?;
        let mut visited = HashSet::new();
        for e in &doc.elements {
            if e.tag != "script" {
                continue;
            }
            if e.has("src") {
                if let Some(found) = self.script_config(&base, e.val("src"), &mut visited, 0) {
                    return Some(found);
                }
            } else if let Some(value) = config(&doc.raw[e.inner()]) {
                return Some((format!("{}#inline-script", display(path)), value));
            }
        }
        None
    }

    fn resource_file(&self, source: &Path, pattern: &str, locale: &str) -> Result<PathBuf> {
        if !valid_locale(locale) || pattern.starts_with("//") || pattern.contains(['\\', ':', '\0'])
        {
            return Err("locale または loadPath が不正です。".into());
        }
        let path = pattern
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .replace("{{locale}}", locale)
            .replace("{{lng}}", locale);
        let file = if let Some(rel) = path.strip_prefix('/') {
            self.public.join(rel)
        } else {
            source.parent().ok_or("設定元が不正です。")?.join(path)
        };
        let actual = self.resolve(&file)?;
        if !actual.starts_with(&self.public)
            || !actual
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            return Err("ローカルの htmlRoot 内の JSON ファイルだけを編集できます。".into());
        }
        Ok(actual)
    }

    /// Only the requested locale and the declared fallback are dependencies of
    /// this preview. Never turn a dynamic expression into a directory grant.
    pub(crate) fn preview_locales(
        &self,
        path: &Path,
        doc: &Document,
        options: &Value,
    ) -> Vec<PathBuf> {
        let Some((origin, cfg)) = self.config_source(path, doc) else {
            return vec![];
        };
        let Some(pattern) = cfg["loadPath"]["value"].as_str() else {
            return vec![];
        };
        let source = Path::new(origin.trim_end_matches("#inline-script"));
        let fields = &options["context"]["fieldMocks"];
        let root = doc.elements.iter().find(|e| e.tag == "html");
        let lang = root.map_or("", |e| e.val("lang"));
        let bound = root
            .filter(|e| e.val("data-og-lang-source") == "binding")
            .map_or("", |e| text(fields, e.val("data-og-lang-field")));
        let fallback = cfg["fallbackLng"]["value"].as_str().unwrap_or("ja");
        let selected = [
            text(&cfg["lng"], "value"),
            text(options, "language"),
            text(fields, "selectedLanguage"),
            bound,
            lang,
        ]
        .into_iter()
        .find(|value| valid_locale(value))
        .unwrap_or(fallback);
        let mut paths = vec![];
        for locale in [selected, fallback] {
            if let Ok(file) = self.resource_file(source, pattern, locale)
                && !paths.contains(&file)
            {
                paths.push(file)
            }
        }
        paths
    }

    fn stage_json(&mut self, path: &Path, content: &Value) -> Result<()> {
        let original = self.read(path)?.unwrap_or_default();
        self.stage(path, Some(json_source::update(&original, content)?))
    }
    fn json_file(&self, path: &Path) -> Result<Value> {
        let Some(bytes) = self.read(path)? else {
            return Ok(json!({}));
        };
        if bytes.is_empty() {
            return Ok(json!({}));
        }
        let v: Value = serde_json::from_slice(&bytes)?;
        if !v.is_object() {
            return Err(format!(
                "locale JSON は object である必要があります: {}",
                display(path)
            )
            .into());
        }
        Ok(v)
    }

    fn variant(&mut self, args: &Args, card: Card, doc: &Document, path: &Path) -> Result<Value> {
        let key = args.need("key")?.trim();
        let lang = args.need("locale")?.trim().to_ascii_lowercase();
        let name = format!("data-og-text-variant-{lang}");
        let mut out =
            json!({"schemaVersion":SCHEMA,"path":display(path),"updated":false,"diagnostics":[]});
        let mut reject = |code: &str, msg: String| {
            out["diagnostics"] = json!([error(code, msg, path, Some(key))]);
            Failure::response(out.clone())
        };
        if key.is_empty() {
            return Err(reject(
                "empty-i18n-key",
                "text variant の data-i18n-key は空にできません。".into(),
            ));
        }
        if !valid_locale(&lang) || lang.contains('_') {
            return Err(reject(
                "invalid-text-variant-locale",
                "text variant locale は a-z / 0-9 / - の非空文字列で指定してください。".into(),
            ));
        }
        if !array(&CONTRACT["editableAttributes"])
            .iter()
            .any(|k| k == &name)
        {
            return Err(reject(
                "unknown-text-variant-locale",
                format!("{name} は OpenGraphite.contract.json に定義されていません。"),
            ));
        }
        let value = args.content("value", "text-file")?;
        let patches = doc
            .elements
            .iter()
            .filter(|e| e.val("data-i18n-key") == key)
            .map(|e| e.patch_attr(doc.raw, &name, Some(&value)))
            .collect::<Result<Vec<_>>>()?;
        if patches.is_empty() {
            return Err(reject(
                "missing-i18n-key",
                format!("data-i18n-key \"{key}\" を持つ text binding が見つかりません。"),
            ));
        }
        let next = patched(doc.raw, patches)?;
        let new_doc = Document::parse(&next, path);
        let graph = Graph::new(self, card, &new_doc, &[])?;
        out["updated"] = json!(next != doc.raw);
        out["diagnostics"] = json!(graph.diagnostics);
        if let Some(i) = new_doc.elements.iter().position(|e| e.key().is_empty()) {
            out["node"] = graph.node(i)
        }
        if next != doc.raw {
            self.stage(path, Some(next.into_bytes()))?
        }
        Ok(out)
    }

    pub fn i18n(&mut self, args: &Args) -> Result<Value> {
        let card = self.target(args)?;
        let path = card.path(self)?;
        let html = self.source(&path)?;
        let doc = Document::parse(&html, &path);
        if args.command == "text variant set" {
            return self.variant(args, card, &doc, &path);
        }
        let detected = self.config_source(&path, &doc);
        let source = detected
            .as_ref()
            .map(|(p, _)| PathBuf::from(p.trim_end_matches("#inline-script")))
            .unwrap_or_else(|| path.clone());
        let mut cfg = detected
            .as_ref()
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| json!({}));
        for key in ["lng", "fallbackLng", "loadPath"] {
            if cfg[key].is_null() {
                cfg[key] = json!({"source":"missing","editable":false})
            }
        }
        let pattern = cfg["loadPath"]["value"].as_str().unwrap_or(DEFAULT_PATH);
        let readonly = cfg["loadPath"]["source"] == "external"
            || pattern.contains(':')
            || pattern.starts_with("//");
        if args.command == "i18n resource set" {
            let locale = args.need("locale")?.trim();
            let key = args.need("key")?.trim();
            if key.is_empty() {
                return Err("i18n resource key は空にできません。".into());
            }
            let value = args.content("value", "text-file")?;
            if readonly {
                return Err(Failure::response(
                    json!({"schemaVersion":SCHEMA,"locale":locale,"key":key,"value":value,"updated":false,
                    "diagnostics":[error("external-i18n-load-path","backend.loadPath は external / readonly のため、対象 resource path を自動更新できません。",&source,None)]}),
                ));
            }
            let file = self.resource_file(&source, pattern, locale)?;
            let mut content = self.json_file(&file)?;
            if content.get(key).is_some_and(|v| !v.is_string()) {
                return Err("文字列以外の翻訳データは上書きできません。".into());
            }
            if let Some(expected) = args.get("expected")
                && translation_revision(&file, key, content.get(key))? != expected
            {
                return Err(
                    "翻訳の参照先または本文が変わりました。再読み込みしてください。".into(),
                );
            }
            let updated = content[key] != value;
            if updated {
                content[key] = json!(value);
                self.stage_json(&file, &content)?;
            }
            return Ok(
                json!({"schemaVersion":SCHEMA,"path":display(&file),"locale":locale,"key":key,"value":value,"updated":updated,"diagnostics":[]}),
            );
        }
        let mut locales = requested(args)?;
        let mut statuses = Vec::new();
        let mut out = json!({"schemaVersion":SCHEMA,"pageURL":display(&path),"diagnostics":[]});
        let mut updated = false;
        let recommend = args.command == "i18n recommend";
        if recommend {
            if readonly {
                return Err("外部の loadPath は変更できません。".into());
            }
            let file = if detected.is_some() {
                source.clone()
            } else {
                let file = self.public.join("i18n.js");
                if self.read(&file)?.is_none() {
                    self.stage(&file, Some(RUNTIME.as_bytes().to_vec()))?;
                    updated = true;
                }
                if !doc.elements.iter().any(|e| {
                    e.tag == "script"
                        && doc.local(&self.public, e.val("src")).as_deref() == Some(file.as_path())
                }) {
                    let mut href = doc.local_href(&self.public, &file)?;
                    if !href.starts_with('.') {
                        href.insert_str(0, "./")
                    }
                    let script = format!("<script src=\"{}\" defer></script>", attr(&href));
                    let patch = if let Some(head) = doc.elements.iter().find(|e| e.tag == "head") {
                        html::placed(&doc, head, "append", head.close.start, &script)
                    } else if let Some(body) = doc.elements.iter().find(|e| e.tag == "body") {
                        html::placed(&doc, body, "before", body.open.start, &script)
                    } else {
                        let pos = doc.elements.first().map_or(0, |e| {
                            if e.tag == "html" {
                                e.open.end
                            } else {
                                e.open.start
                            }
                        });
                        let end = if html.contains("\r\n") { "\r\n" } else { "\n" };
                        (pos..pos, format!("{script}{end}"))
                    };
                    self.stage(&path, Some(patched(&html, vec![patch])?.into_bytes()))?;
                }
                file
            };
            out["configPath"] = json!(display(&file));
            out["loadPath"] = json!(pattern);
        } else if args.command == "i18n inspect" {
            out["adapter"] = json!(if detected.is_some() {
                "i18next"
            } else {
                "unknown"
            });
            for k in ["lng", "fallbackLng", "loadPath"] {
                out[k] = cfg[k].clone()
            }
            if let Some((config, _)) = detected {
                out["configSource"] = json!(config)
            }
            let words = text(&cfg["lng"], "expression")
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .collect::<Vec<_>>();
            let field = ["selectedLanguage", "locale", "language"]
                .into_iter()
                .find(|name| words.contains(name))
                .or_else(|| {
                    doc.elements
                        .iter()
                        .find(|e| e.tag == "html" && !e.val("data-og-lang-field").is_empty())
                        .map(|e| e.val("data-og-lang-field"))
                })
                .or_else(|| {
                    card.data(self)["canvas"]["previewContext"]["fieldMocks"]
                        .get("selectedLanguage")
                        .map(|_| "selectedLanguage")
                });
            if let Some(name) = field {
                out["localeField"] = json!(name)
            }
            if out["adapter"] == "unknown" {
                out["diagnostics"] = json!([diagnostic(
                    "info",
                    "missing-i18n-runtime",
                    "i18n.init({...}) を検出できませんでした。推奨設定を作成できます。",
                    &path,
                    None
                )])
            } else if readonly {
                out["diagnostics"] = json!([diagnostic(
                    "info",
                    "external-i18n-load-path",
                    "backend.loadPath は external / readonly です。OpenGraphite は動的式を自動で書き換えません。",
                    &source,
                    None
                )])
            }
            if !readonly && let Ok(mask) = self.resource_file(&source, pattern, "__OG_LANG__") {
                let mut discovered = Vec::new();
                for part in mask.ancestors() {
                    let Some(name) = part.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if let Some((prefix, suffix)) = name.split_once("__OG_LANG__")
                        && let Ok(entries) = fs::read_dir(part.parent().unwrap())
                    {
                        for entry in entries.flatten() {
                            let name = entry.file_name();
                            if let Some(lang) = name
                                .to_str()
                                .and_then(|s| s.strip_prefix(prefix))
                                .and_then(|s| s.strip_suffix(suffix))
                                && valid_locale(lang)
                                && self
                                    .resource_file(&source, pattern, lang)
                                    .is_ok_and(|file| file.is_file())
                            {
                                discovered.push(lang.to_string());
                            }
                        }
                    }
                }
                discovered.sort();
                for lang in discovered {
                    if !locales.contains(&lang) {
                        locales.push(lang)
                    }
                }
            }
        } else {
            return Err(Failure::usage("i18n の操作が不正です。"));
        }
        let fallback = cfg["fallbackLng"]["value"].as_str().unwrap_or("ja");
        for locale in locales {
            let file = self.resource_file(
                &source,
                if readonly { DEFAULT_PATH } else { pattern },
                &locale,
            )?;
            if recommend {
                let mut content = self.json_file(&file)?;
                let before = content.clone();
                for e in &doc.elements {
                    let key = e.val("data-i18n-key").trim();
                    if key.is_empty() || content.get(key).is_some() {
                        continue;
                    }
                    let variant = if locale.starts_with("en") {
                        "eng"
                    } else {
                        &locale
                    };
                    let value = e
                        .data(&format!("data-og-text-variant-{variant}"))
                        .filter(|_| locale != fallback)
                        .map_or(&html[e.inner()], |a| &a.value);
                    content[key] = json!(value)
                }
                if content != before {
                    self.stage_json(&file, &content)?;
                    updated = true;
                }
            }
            let mut resource = json!({"locale":locale,"path":display(&file),"exists":self.read(&file)?.is_some(),"editable":!readonly});
            if !recommend
                && !readonly
                && let Some(key) = args.get("key").map(str::trim).filter(|key| !key.is_empty())
            {
                let content = self.json_file(&file)?;
                let value = content.get(key);
                resource["expected"] = json!(translation_revision(&file, key, value)?);
                match value {
                    Some(Value::String(s)) => resource["value"] = json!(s),
                    Some(_) => resource["editable"] = json!(false),
                    None => {}
                }
            }
            statuses.push(resource);
        }
        out["resources"] = json!(statuses);
        if recommend {
            out["updated"] = json!(updated)
        }
        Ok(out)
    }
}
