use super::*;
use crate::{
    graph::Graph,
    html::{Patch, patched},
    project::Card,
};
use selector::Selector;

/// Edits are resolved together against a single version. Two selected nodes
/// sharing one declaration must agree on its new value.
#[derive(Debug)]
pub struct Edit {
    pub id: String,
    pub property: String,
    pub value: String,
    pub on_node: bool,
    pub expected: Option<String>,
}
impl Edit {
    pub fn new(id: &str, key: &str, value: &str) -> Self {
        Self {
            id: id.into(),
            property: key.trim().to_ascii_lowercase(),
            value: value.trim().into(),
            on_node: false,
            expected: None,
        }
    }
    fn kind(&self) -> &str {
        if self.on_node {
            return "self";
        }
        match self.property.as_str() {
            "object-fit" => "media",
            "stroke-width" => "svg",
            "mask-image" | "-webkit-mask-image" => "mask",
            _ => "self",
        }
    }
}

pub(crate) fn replace(source: &str, rule: &Rule, d: &Declaration, value: &str) -> Patch {
    if !value.is_empty() {
        return (d.raw.clone(), value.into());
    }
    let whole = rule.declarations.len() == 1
        && source[rule.body.start..d.full.start].trim().is_empty()
        && source[d.full.end..rule.body.end].trim().is_empty();
    (
        if whole {
            rule.full.clone()
        } else {
            d.full.clone()
        },
        String::new(),
    )
}

pub(crate) fn append(
    source: &str,
    selector: &str,
    at: &[String],
    key: &str,
    value: &str,
    important: bool,
) -> Result<String> {
    let eol = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let line = format!(
        "  {key}: {value}{};{eol}",
        if important { " !important" } else { "" }
    );
    let sheet = Sheet::parse(source, &[]);
    if let Some(rule) = sheet
        .rules
        .iter()
        .rev()
        .find(|r| r.at == at && r.selectors.len() == 1 && r.selectors[0].raw == selector)
    {
        let pos = rule.body.end;
        let body = &source[rule.body.clone()];
        let prefix = if rule
            .declarations
            .last()
            .is_some_and(|d| !source[d.full.clone()].ends_with(';'))
        {
            if eol == "\n" { ";\n" } else { ";\r\n" }
        } else if body.ends_with('\n') && !body.trim().is_empty() {
            ""
        } else {
            eol
        };
        return patched(source, vec![(pos..pos, format!("{prefix}{line}"))]);
    }
    let mut rule = format!("{selector} {{{eol}{line}}}");
    for header in at.iter().rev() {
        let indented = rule
            .lines()
            .map(|s| format!("  {s}"))
            .collect::<Vec<_>>()
            .join(eol);
        rule = format!("{} {{{eol}{indented}{eol}}}", header.trim())
    }
    let gap = if source.is_empty() || source.ends_with(&eol.repeat(2)) {
        0
    } else if source.ends_with('\n') {
        1
    } else {
        2
    };
    Ok(format!("{source}{}{rule}{eol}", eol.repeat(gap)))
}

fn override_selector(base: &str, winner: Option<&Candidate>) -> Option<String> {
    let mut selector = base.to_string();
    let mut score = Selector::parse(base)?.specificity;
    let Some(w) = winner else {
        return Some(selector);
    };
    for i in 0..32 {
        if score > w.specificity {
            return Some(selector);
        }
        selector.push_str(&selector::specificity_guard(base, i));
        score += Specificity(1, 0, 0).max(Selector::parse(base)?.specificity);
    }
    (score > w.specificity).then_some(selector)
}

impl Graph<'_, '_> {
    pub(crate) fn unsupported(&self, index: usize, operation: &str, cap: &str) -> Failure {
        let e = &self.doc.elements[index];
        let id = if e.key().is_empty() { e.id() } else { e.key() };
        self.edit_error(index,error("unsupported-node-capability",
            format!("{operation}には{cap} capabilityが必要です。legacy data-og-type hintは権限根拠になりません。"),&self.path,Some(id)))
    }
    pub(crate) fn edit_error(&self, index: usize, diagnostic: Value) -> Failure {
        Failure::response(
            json!({"schemaVersion":SCHEMA,"updated":false,"path":display(&self.path),"node":self.node(index),"diagnostics":[diagnostic]}),
        )
    }
    fn incomplete(&self, index: usize, edit: &Edit) -> Failure {
        let mut diagnostics = self.diagnostics.clone();
        diagnostics.push(warning("incomplete-css-node-provenance",
            format!("{} の対象nodeは未評価conditional、animation、または未確定CSS-wide値を含み、headless winnerを断定できません。",edit.property),
            &self.path,Some(&edit.id)));
        diagnostics.push(error(
            "incomplete-css-provenance-write-blocked",
            "stylesheet winner provenanceを完全に解決できないためCSS mutationを適用しません。",
            &self.path,
            Some(&edit.id),
        ));
        Failure::response(
            json!({"schemaVersion":SCHEMA,"updated":false,"path":display(&self.path),"node":self.node(index),"diagnostics":diagnostics}),
        )
    }
    fn resolve_style(&self, index: usize, edit: &Edit) -> Result<(usize, String)> {
        let (caps, _) = self.capabilities(index);
        let related = edit.kind() != "self";
        if !caps.contains(&"edit-layout") {
            return Err(self.unsupported(
                index,
                if related {
                    "rendering style edit"
                } else {
                    "node style edit"
                },
                "edit-layout",
            ));
        }
        let missing = || {
            self.edit_error(
                index,
                error(
                    if related {
                        "missing-rendering-target"
                    } else {
                        "missing-node-style-target"
                    },
                    format!("{} の保存先を安全に解決できません。", edit.property),
                    &self.path,
                    Some(&edit.id),
                ),
            )
        };
        let target = if related {
            let capability = if edit.kind() == "media" {
                "edit-media"
            } else {
                "edit-icon"
            };
            if !caps.contains(&capability) {
                return Err(self.unsupported(
                    index,
                    &format!("{} rendering style edit", edit.property),
                    capability,
                ));
            }
            self.rendering_indices(index)
                .into_iter()
                .find_map(|(k, i)| (edit.kind() == k).then_some(i))
                .ok_or_else(missing)?
        } else {
            index
        };
        if !self.css.diagnostics.is_empty()
            || !self.css.styles[index].writable(&edit.property)
            || !self.css.styles[target].writable(&edit.property)
        {
            return Err(self.incomplete(index, edit));
        }
        let (_, mut selector) = self.relation(index, target);
        if selector.is_empty()
            && !related
            && let Some(s) = &self.doc.elements[target].selector
        {
            selector = s.clone()
        }
        if selector.is_empty() {
            return Err(missing());
        }
        Ok((target, selector))
    }
}

impl Project {
    pub(crate) fn change_styles(
        &mut self,
        card: Card,
        graph: &Graph,
        media: &[String],
        edits: &[Edit],
    ) -> Result<Value> {
        let first = edits.first().ok_or("CSS の変更がありません。")?;
        let path = &graph.path;
        let companion = path.with_extension("css");
        if companion == self.library {
            return Err("同名 CSS がプロジェクト CSS と衝突しています。".into());
        }
        let original = String::from_utf8(self.read(&companion)?.unwrap_or_default())
            .map_err(|_| "CSS の文字コードが不正です。")?;
        let mut direct = BTreeMap::new();
        let mut inline = BTreeMap::<usize, Vec<Patch>>::new();
        let mut additions = Vec::new();
        let mut checks = Vec::new();
        let mut touched = BTreeMap::new();
        let mut requests = BTreeMap::new();
        for edit in edits {
            let (id, key, value) = (
                edit.id.as_str(),
                edit.property.as_str(),
                edit.value.as_str(),
            );
            if !KNOWN.contains(key) {
                return Err(graph.failure(
                    id,
                    "unknown-css-variable",
                    format!("{key} は OpenGraphite.contract.json に定義されていません。"),
                ));
            }
            if !value.is_empty() && !values::valid(key, value) {
                return Err(graph.failure(
                    id,
                    "invalid-css-property-value",
                    format!("{key}: {value} はbrowserが受理する標準CSS値ではありません。"),
                ));
            }
            let index = graph.lookup(id, false)?;
            let (target, selector) = graph.resolve_style(index, edit)?;
            let style = &graph.css.styles[target];
            let reject = |code: &str, message: String| {
                graph.edit_error(index, error(code, message, path, Some(id)))
            };
            if edit
                .expected
                .as_ref()
                .is_some_and(|v| style.authored.get(key).map_or("", String::as_str) != v)
            {
                return Err(reject(
                    "style-edit-conflict",
                    "編集中に正本が更新されました。".into(),
                ));
            }
            let conflict = || {
                reject(
                    "conflicting-css-declaration",
                    "同じCSS宣言に複数の値が指定されました。".into(),
                )
            };
            if let Some(previous) = requests.insert((target, key), value) {
                if previous != value {
                    return Err(conflict());
                }
                continue;
            }
            let winner = style
                .winners
                .get(key)
                .map(AsRef::as_ref)
                .filter(|v| !v.inherited);
            let unchanged = if value.is_empty() {
                winner.is_none()
            } else {
                style.get(key) == value
            };
            checks.push((edit, index, target, unchanged));
            if unchanged {
                continue;
            }
            let mut at = Vec::new();
            let mut important = false;
            if let Some(w) = winner {
                let decl = &w.declaration;
                let source = graph.css.sources.get(w.source);
                let same = decl.name == key;
                important = decl.important;
                if let Some(s) = source {
                    at = s.sheet.rules[w.rule].at.clone()
                }
                if same && source.is_none_or(|s| s.kind == "companion") {
                    let field = if source.is_none() { Some(target) } else { None };
                    if let Some(old) = touched.insert((field, decl.full.start), value) {
                        if old != value {
                            return Err(conflict());
                        }
                        continue;
                    }
                    if let Some(s) = source {
                        if s.text != original {
                            return Err(reject(
                                "style-edit-conflict",
                                "編集中に正本が更新されました。".into(),
                            ));
                        }
                        direct.insert(
                            decl.full.start,
                            replace(&original, &s.sheet.rules[w.rule], decl, value),
                        );
                    } else {
                        inline.entry(target).or_default().push((
                            if value.is_empty() {
                                decl.full.clone()
                            } else {
                                decl.raw.clone()
                            },
                            value.into(),
                        ));
                    }
                    continue;
                }
                if value.is_empty() {
                    return Err(if same {
                        reject(
                            "read-only-css-winner",
                            format!(
                                "{key} のwinnerはread-only {}にあるため、project/linked sourceを変更せず削除できません。",
                                source.map_or("source", |s| s.kind)
                            ),
                        )
                    } else {
                        reject(
                            "shorthand-css-removal-unsupported",
                            format!(
                                "{key} は{}から解決されており、他subpropertyを保持した安全な削除を断定できません。",
                                decl.name
                            ),
                        )
                    });
                }
            }
            let selector = override_selector(&selector, winner).ok_or_else(|| {
                reject(
                    "css-specificity-override-unsafe",
                    format!("{key} の既存winnerを安全なnode-scoped selectorで上書きできません。"),
                )
            })?;
            additions.push((selector, at, key, value, important));
        }

        let mut html_changes = Vec::new();
        for (target, patches) in inline {
            let el = &graph.doc.elements[target];
            let style = el.data("style").ok_or("style 属性がありません。")?;
            if style.unresolved {
                return Err(graph.incomplete(target, first));
            }
            html_changes.push(style.patch_value(graph.doc.raw, patches)?);
        }
        let mut css = patched(&original, direct.into_values().collect())?;
        for (selector, at, key, value, important) in additions {
            css = append(&css, &selector, &at, key, value, important)?;
        }
        let html = patched(graph.doc.raw, html_changes)?;
        let updated = html != graph.doc.raw || css != original;
        let result = |g: &Graph, i: usize| json!({"schemaVersion":SCHEMA,"updated":updated,"path":display(path),"diagnostics":g.diagnostics,"node":g.node(i)});
        let first_index = checks[0].1;
        if !updated {
            return Ok(result(graph, first_index));
        }
        if html != graph.doc.raw {
            self.stage(path, Some(html.as_bytes().to_vec()))?
        }
        if css != original {
            self.stage(&companion, Some(css.into_bytes()))?
        }
        let doc = Document::parse(&html, path);
        // A style operation cannot change the element tree. Use indices here:
        // writing an inline attribute changes session-scoped references.
        if doc.elements.len() != graph.doc.elements.len() {
            return Err("CSS の変更で要素の構造が変わりました。".into());
        }
        let affected = checks
            .iter()
            .map(|&(_, index, _, _)| index)
            .collect::<HashSet<_>>();
        let next = Graph::scoped(self, card, &doc, media, |i, _, _| affected.contains(&i))?;
        for (edit, index, target, unchanged) in checks {
            let key = &edit.property;
            let style = next
                .css
                .styles
                .get(target)
                .ok_or("編集対象が変わりました。")?;
            if !style.writable(key) || !next.css.diagnostics.is_empty() {
                return Err(next.incomplete(index, edit));
            }
            let winner = style.winners.get(key).filter(|v| !v.inherited);
            if unchanged {
                if if edit.value.is_empty() {
                    winner.is_some()
                } else {
                    style.get(key) != edit.value
                } {
                    return Err(graph.edit_error(
                        index,
                        error(
                            "conflicting-css-declaration",
                            "同じCSS宣言に複数の値が指定されました。",
                            path,
                            Some(&edit.id),
                        ),
                    ));
                }
            } else if !edit.value.is_empty()
                && !winner.is_some_and(|w| {
                    w.declaration.name == *key
                        && w.declaration.value.trim() == edit.value
                        && next
                            .css
                            .sources
                            .get(w.source)
                            .is_none_or(|s| s.kind == "companion")
                })
            {
                return Err(graph.edit_error(index,error("css-mutation-postcondition-failed",format!("{key} のcandidate winnerが要求値にならなかったためsourceを書き込みません。"),path,Some(&edit.id))));
            }
        }
        Ok(result(&next, first_index))
    }
}
