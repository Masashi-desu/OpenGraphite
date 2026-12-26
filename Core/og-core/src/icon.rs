use super::*;
use crate::{
    graph::Graph,
    html::{Document, patched},
    project::Card,
};

// The inline Lucide subset historically supported by OpenGraphite.
fn glyph(name: &str) -> Option<&'static str> {
    Some(match name {
        "arrow-right" => r#"<path d="M5 12h14"></path><path d="m12 5 7 7-7 7"></path>"#,
        "check" => r#"<path d="M20 6 9 17l-5-5"></path>"#,
        "circle" => r#"<circle cx="12" cy="12" r="10"></circle>"#,
        "heart" => {
            r#"<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-7 7-7-7c-1.5-1.5-3-3.2-3-5.5"></path>"#
        }
        "minus" => r#"<path d="M5 12h14"></path>"#,
        "plus" => r#"<path d="M5 12h14"></path><path d="M12 5v14"></path>"#,
        "star" => {
            r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.751a.53.53 0 0 1 .294.904l-3.736 3.642a2.123 2.123 0 0 0-.611 1.878l.882 5.145a.53.53 0 0 1-.77.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.145a2.123 2.123 0 0 0-.611-1.879L2.16 9.79a.53.53 0 0 1 .294-.906l5.165-.75a2.123 2.123 0 0 0 1.596-1.16z"></path>"#
        }
        "x" => r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#,
        _ => return None,
    })
}

impl Project {
    pub(crate) fn icon(&mut self, card: Card, graph: &Graph, args: &Args) -> Result<Value> {
        let insert = args.command == "node icon insert";
        let id = args.need("id")?;
        let i = graph.lookup(id, false)?;
        let e = &graph.doc.elements[i];
        let path = &graph.path;
        let raw = graph.doc.raw;
        let normalized = |k: &str, default: &str| {
            args.get(k)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or(default)
                .to_ascii_lowercase()
        };
        let library = normalized("library", "lucide");
        let name = normalized("name", "circle");
        let source = normalized("source", "inline");
        if !insert {
            if !graph.capabilities(i).0.contains(&"edit-icon") {
                return Err(graph.unsupported(i, "icon metadata/content edit", "edit-icon"));
            }
            if !["library", "name", "source"]
                .iter()
                .any(|k| !e.val(&format!("data-og-icon-{k}")).is_empty())
            {
                return Err(graph.failure(id,"unsupported-node-capability",format!("{id} はedit-icon capabilityと既存OpenGraphite icon metadataの両方を確認できません。")));
            }
            if e.void {
                return Err(graph.failure(
                    id,
                    "self-closing-icon-node",
                    format!("{id} は自己終了タグのため icon content を設定できません。"),
                ));
            }
        }
        if library != "lucide" {
            return Err(graph.failure(
                id,
                "unsupported-icon-library",
                format!("{library} は対応していない icon library です。"),
            ));
        }
        if !name
            .bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
        {
            return Err(graph.failure(
                id,
                "invalid-icon-name",
                "icon name は a-z / 0-9 / - の非空文字列で指定してください。",
            ));
        }
        let content=match source.as_str(){
            "inline"=>format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" aria-hidden="true">{}</svg>"#,
                glyph(&name).ok_or_else(||graph.failure(id,"unsupported-inline-icon",format!("{name} は inline 保存に未対応です。cdn または library source を選択してください。")))?),
            "cdn"=>r#"<span aria-hidden="true"></span>"#.to_owned(),
            "library"=>format!(r#"<i data-lucide="{name}" aria-hidden="true"></i>"#),
            _=>return Err(graph.failure(id,"unsupported-icon-source",format!("{source} は対応していない icon source です。")))
        };
        let css_path = path.with_extension("css");
        if css_path == self.library {
            return Err("アイコンの CSS が共有 CSS と衝突します。".into());
        }
        let before = String::from_utf8(self.read(&css_path)?.unwrap_or_default())
            .map_err(|_| "CSS の文字コードが不正です。")?;
        let mut styles = before.clone();
        let key = if insert {
            let mut ids = graph
                .doc
                .elements
                .iter()
                .map(|el| el.id().to_owned())
                .collect();
            let display = args
                .get("icon-id")
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| adopt::unused(&mut ids, &format!("icon-{name}")));
            let key = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
            let mut insertion = args.clone();
            insertion.command = "node html insert".into();
            insertion.set("html",format!(r#"<Icon data-og-id="{}" data-og-internal-id="{key}" data-og-icon-library="{library}" data-og-icon-name="{name}" data-og-icon-source="{source}">{content}</Icon>"#,attr(&display)));
            self.structure(card, graph, &insertion)?;
            for dimension in ["height", "width"] {
                let value = args.get(dimension).unwrap_or("24px");
                if !css::values::valid(dimension, value) {
                    return Err(graph.failure(
                        id,
                        "invalid-css-property-value",
                        format!(
                            "{dimension}: {value} はbrowserが受理する標準CSS値ではありません。"
                        ),
                    ));
                }
                styles = css::mutation::append(
                    &styles,
                    &format!("[data-og-internal-id=\"{key}\"]"),
                    &[],
                    dimension,
                    value,
                    false,
                )?;
            }
            key
        } else {
            let mut patches = vec![(e.inner(), content)];
            for (k, v) in [("name", &name), ("library", &library), ("source", &source)] {
                patches.push(e.patch_attr(raw, &format!("data-og-icon-{k}"), Some(v))?);
            }
            if e.key().is_empty() || e.key().contains(['"', '\\', '\n', '\r']) {
                return Err(graph.failure(
                    id,
                    "missing-node-style-target",
                    "アイコンを先に採用してください。",
                ));
            }
            self.stage(path, Some(patched(raw, patches)?.into_bytes()))?;
            e.key().to_owned()
        };
        let mask_target = format!("[data-og-internal-id=\"{key}\"] > span");
        let mut remove = Vec::new();
        for rule in css::syntax::Sheet::parse(&styles, &[]).rules {
            if rule.selectors.len() != 1 || rule.selectors[0].raw != mask_target {
                continue;
            }
            let matching = rule
                .declarations
                .iter()
                .filter(|d| matches!(d.name.as_str(), "mask-image" | "-webkit-mask-image"))
                .collect::<Vec<_>>();
            if matching.len() == rule.declarations.len() && !styles[rule.body].contains("/*") {
                remove.push((rule.full, String::new()))
            } else {
                remove.extend(
                    matching
                        .into_iter()
                        .map(|d| (d.full.clone(), String::new())),
                );
            }
        }
        styles = patched(&styles, remove)?;
        if source == "cdn" {
            let url = format!(
                "url('https://cdn.jsdelivr.net/npm/lucide-static@latest/icons/{name}.svg')"
            );
            for property in ["-webkit-mask-image", "mask-image"] {
                styles = css::mutation::append(&styles, &mask_target, &[], property, &url, false)?;
            }
        }
        if styles != before {
            self.stage(&css_path, Some(styles.as_bytes().to_vec()))?
        }
        let html = self.source(path)?;
        let doc = Document::parse(&html, path);
        let next = Graph::new(self, card, &doc, &[])?;
        let node = next.node(next.lookup(&key, false)?);
        let mut out = json!({"schemaVersion":SCHEMA,"path":display(path),"node":node,"updated":html!=raw||styles!=before,"diagnostics":next.diagnostics});
        if insert {
            out["insertedNodes"] = json!([node])
        }
        Ok(out)
    }
}
