//! Duplicate one subtree, with fresh identities and independent local styles.
//! Shared rules stay shared. Only exact per-element selectors are copied.
use crate::{
    Project, Result,
    css::selector::escape_identifier,
    graph::Graph,
    html::{Document, Patch, patched},
    links::css_references,
    stable,
};
use std::collections::HashMap;

type Ids = HashMap<String, String>;

/// Rewrite URL tokens only. In particular, content strings, comments and
/// references to another file's SVG must survive duplication byte-for-byte.
fn local_urls(css: &str, ids: &Ids) -> Result<Vec<Patch>> {
    if ids.is_empty() || !css.contains('#') {
        return Ok(Vec::new());
    }
    Ok(css_references(css)
        .ok_or("複製するスタイルの URL を判定できません。")?
        .into_iter()
        .filter_map(|item| {
            let replacement = ids.get(item.location.strip_prefix('#')?)?;
            Some((item.range, format!("#{}", escape_identifier(replacement))))
        })
        .collect())
}

/// HTML ID references within a duplicated subtree must resolve to the copy.
/// External references (including labels from another subtree) remain intact.
fn references(doc: &Document, ids: &Ids, changes: &mut Vec<Patch>) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    for e in &doc.elements {
        for name in [
            "style",
            "fill",
            "stroke",
            "clip-path",
            "mask",
            "filter",
            "marker",
            "marker-start",
            "marker-mid",
            "marker-end",
            "cursor",
        ] {
            if let Some(a) = e.data(name) {
                let edits = local_urls(&a.value, ids)?;
                if !edits.is_empty() {
                    changes.push(a.patch_value(doc.raw, edits)?);
                }
            }
        }
        for name in [
            "for",
            "headers",
            "form",
            "list",
            "popovertarget",
            "commandfor",
            "itemref",
            "aria-labelledby",
            "aria-describedby",
            "aria-controls",
            "aria-owns",
            "aria-flowto",
            "aria-activedescendant",
            "aria-details",
            "aria-errormessage",
            "href",
            "xlink:href",
        ] {
            let Some(a) = e.data(name) else { continue };
            let mut replacements = Vec::new();
            if matches!(name, "href" | "xlink:href") {
                if let Some(next) = a.value.strip_prefix('#').and_then(|key| ids.get(key)) {
                    replacements.push((1..a.value.len(), next.clone()))
                }
            } else {
                let mut offset = 0;
                for part in a.value.split_inclusive(|c: char| c.is_ascii_whitespace()) {
                    let token = part.trim_ascii_end();
                    if let Some(next) = ids.get(token) {
                        replacements.push((offset..offset + token.len(), next.clone()));
                    }
                    offset += part.len();
                }
            }
            if !replacements.is_empty() {
                changes.push(a.patch_value(doc.raw, replacements)?)
            }
        }
    }
    Ok(())
}

impl Project {
    pub(crate) fn copy_fragment(&mut self, g: &Graph, raw: &str, prefix: &str) -> Result<String> {
        let doc = Document::parse(raw, &g.path);
        let mut changes = Vec::new();
        let mut ids = Ids::new();
        let mut keys = Ids::new();
        let mut names = Ids::new();
        for e in &doc.elements {
            let id = e.val("id");
            if !id.is_empty() {
                let next = format!("{prefix}{id}");
                if next
                    .chars()
                    .any(|c| c.is_ascii_whitespace() || c.is_control())
                    || g.doc.elements.iter().any(|el| el.val("id") == next)
                    || ids.insert(id.into(), next.clone()).is_some()
                {
                    return Err(format!("複製先の HTML id を一意にできません。{next}").into());
                }
                changes.push(e.patch_attr(raw, "id", Some(&next))?);
            }
            if !e.has("data-og-id") && !e.has("data-og-internal-id") {
                continue;
            }
            let identity = if e.has("data-og-id") { e.id() } else { e.key() };
            let key = stable(&format!(
                "{prefix}|{identity}|{}",
                doc.position(e.open.start)
            ));
            if !e.id().is_empty() {
                let name = format!("{prefix}{}", e.id());
                changes.push(e.patch_attr(raw, "data-og-id", Some(&name))?);
                names.insert(e.id().into(), name);
            }
            changes.push(e.patch_attr(raw, "data-og-internal-id", Some(&key))?);
            if !e.key().is_empty() {
                keys.insert(e.key().into(), key);
            }
        }
        references(&doc, &ids, &mut changes)?;
        let fragment = patched(raw, changes)?;
        if let Some(css) = g.css.sources.iter().find(|s| s.kind == "companion") {
            // Inserting immediately after each rule preserves the order and
            // the enclosing @media conditions, including inactive breakpoints.
            let mut additions = Vec::new();
            let newline = if css.text.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            for rule in &css.sheet.rules {
                let selectors = rule
                    .selectors
                    .iter()
                    .filter_map(|sel| sel.duplicate(&keys, &names, &ids))
                    .collect::<Vec<_>>();
                if selectors.is_empty() {
                    continue;
                }
                let indent = css.text[..rule.full.start]
                    .rsplit_once('\n')
                    .map(|(_, rest)| rest)
                    .filter(|s| s.trim().is_empty())
                    .unwrap_or_default();
                let pos = rule.full.end;
                let body = &css.text[rule.body.clone()];
                let body = patched(body, local_urls(body, &ids)?)?;
                additions.push((
                    pos..pos,
                    format!("{newline}{indent}{} {{{body}}}", selectors.join(", ")),
                ));
            }
            if !additions.is_empty() {
                let path = g.path.with_extension("css");
                if self.source(&path)? != css.text {
                    return Err("複製中に同名 CSS が変更されました。".into());
                }
                self.stage(&path, Some(patched(&css.text, additions)?.into_bytes()))?;
            }
        }
        Ok(fragment)
    }
}
