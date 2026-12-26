use super::*;
use crate::project::Card;
use crate::{
    css::mutation::Edit,
    graph::Graph,
    html::{Document, Element, Patch, line, patched, placed},
};
impl Project {
    pub fn edit(&mut self, args: &Args) -> Result<Value> {
        let card = self.target(args)?;
        if args.command == "node component insert" {
            return self.insert_component(card, args);
        }
        let path = card.path(self)?;
        let html = self.source(&path)?;
        let doc = Document::parse(&html, &path);
        let media = args.all("active-media");
        let graph = Graph::new(self, card, &doc, media)?;
        if matches!(
            args.command.as_str(),
            "node style set" | "node style remove"
        ) {
            let value = if args.command.ends_with("remove") {
                ""
            } else {
                args.need("value")?
            };
            return self.change_styles(
                card,
                &graph,
                media,
                &[Edit::new(args.need("id")?, args.need("var")?, value)],
            );
        }
        if args.command == "node adopt" {
            return self.adopt(card, &graph, args);
        }
        if args.command.starts_with("node icon ") {
            return self.icon(card, &graph, args);
        }
        self.structure(card, &graph, args)
    }

    pub(crate) fn structure(&mut self, card: Card, g: &Graph, args: &Args) -> Result<Value> {
        let id = args.need("id")?;
        let i = g.lookup(id, false)?;
        let doc = g.doc;
        let raw = doc.raw;
        let e = &doc.elements[i];
        let caps = g.capabilities(i).0;
        let mut inserted = false;
        let mut key = e.key();
        let mut patches = Vec::<Patch>::new();
        let mut selected_path = None;
        let reject = |code: &str, message: String| g.failure(id, code, message);
        match args.command.as_str() {
            "node text set" => {
                if !caps.contains(&"edit-text") {
                    return Err(reject(
                        "unsupported-node-capability",
                        format!(
                            "{id} は標準DOM text semanticsからedit-text capabilityを確認できません。"
                        ),
                    ));
                }
                if e.void {
                    return Err(reject(
                        "self-closing-text-target",
                        format!("{id} は自己終了タグのため text content を設定できません。"),
                    ));
                }
                let text = args.content("value", "text-file")?;
                patches.push((e.inner(), escape(&text)));
                selected_path = Some(&e.path);
            }
            "node attr set" | "node attr remove" => {
                let name = args.need("name")?;
                let attr = name.to_ascii_lowercase();
                if !array(&CONTRACT["editableAttributes"])
                    .iter()
                    .any(|k| k == &attr)
                {
                    return Err(reject(
                        "disallowed-attribute",
                        format!("{name} は node attr set で編集できる属性ではありません。"),
                    ));
                }
                if !allowed(e, &caps, &attr) {
                    return Err(reject(
                        "unsupported-node-capability",
                        format!(
                            "{attr} は対象nodeの標準DOM semanticsとoperation capabilityでは編集できません。"
                        ),
                    ));
                }
                let value = if args.command.ends_with("remove") {
                    None
                } else {
                    Some(args.need("value")?)
                };
                patches.push(e.patch_attr(raw, &attr, value)?);
                selected_path = Some(&e.path);
            }
            "node rename" => {
                let next = args.need("value")?.trim();
                if next.is_empty() {
                    return Err(reject(
                        "invalid-data-og-id",
                        "data-og-id には空でない値が必要です。".into(),
                    ));
                }
                if next != e.id() && doc.elements.iter().any(|el| el.id() == next) {
                    return Err(reject(
                        "duplicate-data-og-id",
                        format!("data-og-id \"{next}\" は既に存在します。"),
                    ));
                }
                patches.push(e.patch_attr(raw, "data-og-id", Some(next))?);
                selected_path = Some(&e.path);
            }
            "node html insert" | "node html replace" => {
                let fragment = args.content("html", "html-file")?;
                let fragment = fragment.trim_matches(['\r', '\n']);
                let replace = args.command.ends_with("replace");
                if fragment.trim().is_empty() {
                    return Err(reject(
                        "empty-html-fragment",
                        format!(
                            "{}する HTML が空です。",
                            if replace { "置換" } else { "挿入" }
                        ),
                    ));
                }
                if replace {
                    patches.push((e.range(), fragment.into()))
                } else {
                    let position = args.need("position")?;
                    let (p, receiver) = insertion(e, i, position)?;
                    if !receiver.is_some_and(|j| doc.elements[j].can_receive()) {
                        return Err(reject(
                            "unsupported-node-capability",
                            format!(
                                "{id} の挿入先は標準DOM semanticsからreceive-children capabilityを確認できません。"
                            ),
                        ));
                    }
                    let fragment = self.insert_styles(&g.path, fragment)?;
                    patches.push(placed(doc, e, position, p, &fragment));
                }
                inserted = true;
            }
            "node delete" => patches.push((e.range(), String::new())),
            "node move" | "node copy" => {
                let move_node = args.command == "node move";
                let other = args.need("target")?;
                let j = g.lookup(other, false)?;
                let t = &doc.elements[j];
                let position = args.need("position")?;
                let (p, receiver) = insertion(t, j, position)?;
                if move_node && i == j {
                    return Err(reject(
                        "same-source-and-target",
                        "移動元と移動先に同じ data-og-internal-id は指定できません。".into(),
                    ));
                }
                if move_node && !caps.contains(&"drag-position") && !caps.contains(&"reorder-flow")
                {
                    return Err(g.edit_error(i,error("unsupported-node-capability","node moveにはdrag-positionまたはreorder-flow capabilityのいずれかが必要です。legacy data-og-type hintは権限根拠になりません。",&g.path,Some(id))));
                }
                if !move_node && !caps.contains(&"group") {
                    return Err(g.unsupported(i, "node copy", "group"));
                }
                if !receiver.is_some_and(|k| doc.elements[k].can_receive()) {
                    return Err(g.failure(
                        other,
                        "unsupported-node-capability",
                        format!(
                            "{other} の{}先はreceive-children capabilityを持ちません。",
                            if move_node { "移動" } else { "複製" }
                        ),
                    ));
                }
                if move_node {
                    if (i..e.subtree_end).contains(&j) {
                        return Err(g.failure(
                            id,
                            "move-target-inside-source",
                            format!("{other} は {id} の subtree 内にあるため移動先にできません。"),
                        ));
                    }
                    let start = if raw[e.close.end..].starts_with(['\r', '\n']) {
                        line(raw, e.open.start).0
                    } else {
                        e.open.start
                    };
                    patches.push((start..e.close.end, String::new()));
                    patches.push(placed(doc, t, position, p, &raw[e.range()]));
                } else {
                    let prefix = args.need("id-prefix")?;
                    if prefix.trim().is_empty() {
                        return Err(reject(
                            "empty-id-prefix",
                            "複製には空でない data-og-id prefix が必要です。".into(),
                        ));
                    }
                    let fragment = self.copy_fragment(g, &raw[e.range()], prefix)?;
                    patches.push(placed(doc, t, position, p, &fragment));
                    inserted = true;
                    key = "";
                }
            }
            "node group" => {
                let mut indices = vec![i];
                for id in args.all("member") {
                    indices.push(g.lookup(id, false)?)
                }
                indices.sort_unstable();
                indices.dedup();
                if indices.iter().any(|&j| {
                    doc.elements[j].parent != e.parent || !g.capabilities(j).0.contains(&"group")
                }) {
                    return Err(reject(
                        "unsupported-node-capability",
                        "同じ親のグループ化可能な要素を選んでください。".into(),
                    ));
                }
                let mut ids = doc.elements.iter().map(|e| e.id().to_owned()).collect();
                let name = adopt::unused(&mut ids, args.get("name").unwrap_or("group"));
                let wrapper = uuid::Uuid::new_v4().simple().to_string();
                let mut inner = Vec::new();
                for (n, &j) in indices.iter().enumerate() {
                    let el = &doc.elements[j];
                    inner.push(&raw[el.range()]);
                    if n != 0 {
                        patches.push((el.range(), String::new()))
                    }
                }
                patches.push((
                    doc.elements[indices[0]].range(),
                    format!(
                        "<div data-og-id=\"{}\" data-og-internal-id=\"{wrapper}\">\n{}\n</div>",
                        attr(&name),
                        inner.join("\n")
                    ),
                ));
                key = "";
                inserted = true;
            }
            "node ungroup" => {
                if !caps.contains(&"ungroup") {
                    return Err(g.unsupported(i, "ungroup", "ungroup"));
                }
                patches.push((e.range(), raw[e.inner()].to_string()));
            }
            _ => return Err(Failure::usage(format!("Unknown command: {}", args.command))),
        }
        let candidate = patched(raw, patches)?;
        let after = Document::parse(&candidate, &g.path);
        let updated = candidate != raw;
        let next = Graph::new(self, card, &after, args.all("active-media"))?;
        let mut result = json!({"schemaVersion":SCHEMA,"path":display(&g.path),"updated":updated,"diagnostics":next.diagnostics});
        if failed(&next.diagnostics) {
            result["updated"] = json!(false);
            return Err(Failure::response(result));
        }
        let matched = after.elements.iter().position(|el| {
            if key.is_empty() {
                selected_path == Some(&el.path)
            } else {
                el.key() == key
            }
        });
        if let Some(index) = matched {
            result["node"] = next.node(index)
        }
        if inserted {
            let before = doc.elements.iter().map(Element::id).collect::<HashSet<_>>();
            let nodes = after
                .elements
                .iter()
                .enumerate()
                .filter(|(_, e)| !before.contains(e.id()))
                .map(|(j, _)| next.node(j))
                .collect::<Vec<_>>();
            if matched.is_none()
                && let Some(n) = nodes.first()
            {
                result["node"] = n.clone()
            }
            result["insertedNodes"] = Value::Array(nodes);
        }
        if updated {
            self.stage(&g.path, Some(candidate.into_bytes()))?
        }
        Ok(result)
    }
}

fn insertion(e: &Element, index: usize, position: &str) -> Result<(usize, Option<usize>)> {
    Ok(match position {
        "before" => (e.open.start, e.parent),
        "after" => (e.close.end, e.parent),
        "prepend" => (e.open.end, Some(index)),
        "append" => (e.close.start, Some(index)),
        _ => {
            return Err(Failure::usage(
                "position は before / after / prepend / append のいずれかです。",
            ));
        }
    })
}
fn allowed(e: &Element, caps: &[&str], name: &str) -> bool {
    match name {
        "hidden" => caps.contains(&"edit-layout"),
        "href" => caps.contains(&"edit-link") && e.has("href"),
        "target" => {
            caps.contains(&"edit-link")
                && (matches!(e.tag.as_str(), "a" | "area") || e.has("target"))
        }
        "aria-label" => caps.contains(&"edit-control"),
        "value" => vocabulary::VALUE_ATTRIBUTE.contains(&e.tag.as_str()),
        "src" => {
            caps.contains(&"edit-media")
                && vocabulary::SOURCE_ATTRIBUTE_MEDIA.contains(&e.tag.as_str())
        }
        "alt" => caps.contains(&"edit-media") && e.tag == "img",
        "data-og-icon-library" | "data-og-icon-name" | "data-og-icon-source" => {
            caps.contains(&"edit-icon")
                && e.attrs.iter().any(|a| a.name.starts_with("data-og-icon-"))
        }
        _ => true,
    }
}

/// Move supported declarations from newly inserted, addressable elements to
/// the companion stylesheet. Unrelated elements and unannotated HTML are kept.
impl Project {
    fn insert_styles(&mut self, path: &Path, fragment: &str) -> Result<String> {
        if !fragment.to_ascii_lowercase().contains("style") {
            return Ok(fragment.into());
        }
        let doc = Document::parse(fragment, path);
        let css_path = path.with_extension("css");
        if css_path == self.library {
            return Err("同名 CSS が共有 CSS と衝突しています。".into());
        }
        let original = String::from_utf8(self.read(&css_path)?.unwrap_or_default())
            .map_err(|_| "CSS を UTF-8 で保存してください。")?;
        let mut css = original.clone();
        let mut edits = Vec::new();
        for e in &doc.elements {
            let Some(style) = e.data("style") else {
                continue;
            };
            if style.unresolved || e.key().is_empty() || e.key().contains(['"', '\\', '\n', '\r']) {
                continue;
            }
            let Some(items) = css::syntax::declarations(&style.value, 0..style.value.len(), &mut 0)
            else {
                continue;
            };
            let selector = format!("[data-og-internal-id=\"{}\"]", e.key());
            let sheet = css::syntax::Sheet::parse(&css, &[]);
            let mut remove = Vec::new();
            let mut values = BTreeMap::new();
            for d in items {
                if !css::values::KNOWN.contains(&d.name) || !css::values::valid(&d.name, &d.value) {
                    continue;
                }
                if sheet.rules.iter().any(|r| {
                    r.selectors.iter().any(|s| s.raw == selector)
                        && r.declarations.iter().any(|item| item.name == d.name)
                }) {
                    continue;
                }
                values.insert(d.name, (d.value, d.important));
                remove.push((d.full, String::new()));
            }
            if remove.is_empty() {
                continue;
            }
            for (name, (value, important)) in values {
                css = css::mutation::append(&css, &selector, &[], &name, &value, important)?
            }
            let rest = patched(&style.value, remove)?;
            edits.push(e.patch_attr(
                fragment,
                "style",
                (!rest.trim().is_empty()).then(|| rest.trim()),
            )?);
        }
        if css != original {
            self.stage(&css_path, Some(css.into_bytes()))?
        }
        patched(fragment, edits)
    }
}
