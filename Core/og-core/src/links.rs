//! Local resource references in author source. Renames inspect
//! tokens, never strings which merely contain a URL-looking comment or label.
use super::*;
use crate::{
    css::syntax::{delimiter, unescape},
    html::{Document, Patch, patched},
    project::Card,
};
use std::ops::Range;

pub struct Reference {
    pub range: Range<usize>,
    pub location: String,
    pub import: bool,
}
fn trivia(s: &str, mut i: usize) -> Option<usize> {
    while i < s.len() {
        if s[i..].starts_with("/*") {
            i += s[i + 2..].find("*/")? + 4
        } else if s.as_bytes()[i].is_ascii_whitespace() {
            i += 1
        } else {
            break;
        }
    }
    Some(i)
}
fn quoted(s: &str, i: usize) -> Option<Range<usize>> {
    let quote = s.as_bytes()[i];
    let mut j = i + 1;
    while j < s.len() {
        if s.as_bytes()[j] == quote {
            return Some(i + 1..j);
        }
        if s.as_bytes()[j] == b'\\' {
            j += 1
        }
        j += 1;
    }
    None
}
pub fn css_references(s: &str) -> Option<Vec<Reference>> {
    let mut refs = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < s.len() {
        i = trivia(s, i)?;
        if i == s.len() {
            break;
        }
        if matches!(b[i], b'"' | b'\'') {
            i = quoted(s, i)?.end + 1;
            continue;
        }
        let import = b[i] == b'@'
            && s.get(i..i + 7)
                .is_some_and(|v| v.eq_ignore_ascii_case("@import"))
            && !b
                .get(i + 7)
                .is_some_and(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_' | 128..=255));
        if import {
            i = trivia(s, i + 7)?;
            if i >= s.len() {
                return None;
            }
            if matches!(b[i], b'\'' | b'"') {
                let span = quoted(s, i)?;
                i = span.end + 1;
                refs.push(Reference {
                    location: unescape(&s[span.clone()]),
                    range: span,
                    import: true,
                });
                continue;
            }
        }
        if s.get(i..i + 4)
            .is_some_and(|v| v.eq_ignore_ascii_case("url("))
            && (i == 0
                || !(b[i - 1].is_ascii_alphanumeric()
                    || matches!(b[i - 1], b'_' | b'-' | 128..=255)))
        {
            let end = delimiter(s, i + 4, s.len(), b")")?;
            if end == s.len() {
                return None;
            }
            let from = trivia(s, i + 4)?;
            if from >= end {
                i = end + 1;
                continue;
            }
            let range = if matches!(b[from], b'\'' | b'"') {
                let r = quoted(s, from)?;
                if trivia(s, r.end + 1)? != end {
                    return None;
                }
                r
            } else {
                let text = s[from..end].trim_end();
                if text.contains(['"', '\'', '(']) || text.contains("/*") {
                    return None;
                }
                from..from + text.len()
            };
            refs.push(Reference {
                location: unescape(&s[range.clone()]),
                range,
                import,
            });
            i = end + 1;
        } else if import {
            return None;
        } else if b[i] == b'\\' {
            i += 1;
            if i < s.len() {
                i += s[i..].chars().next()?.len_utf8()
            }
        } else {
            i += s[i..].chars().next()?.len_utf8()
        }
    }
    Some(refs)
}

/// A srcset candidate's URL can contain a comma, in particular in a data URI.
/// Only a trailing comma, or one after a descriptor, ends a candidate.
pub(crate) fn srcset_urls(srcset: &str) -> Vec<Range<usize>> {
    let mut urls = vec![];
    let mut pos = 0;
    while pos < srcset.len() {
        let start = pos
            + srcset[pos..]
                .bytes()
                .take_while(|c| c.is_ascii_whitespace() || *c == b',')
                .count();
        let url = srcset[start..]
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default();
        if url.is_empty() {
            break;
        }
        let value = url.trim_end_matches(',');
        urls.push(start..start + value.len());
        pos = start + url.len();
        if !url.ends_with(',') {
            pos += srcset[pos..].find(',').unwrap_or(srcset.len() - pos)
        }
    }
    urls
}

struct Move<'a> {
    project: &'a Project,
    from: &'a Path,
    to: &'a Path,
    css: PathBuf,
    next_css: PathBuf,
}
impl Move<'_> {
    fn destination<'a>(&'a self, path: &'a Path) -> &'a Path {
        if path == self.from {
            self.to
        } else if path == self.css {
            &self.next_css
        } else {
            path
        }
    }
    fn reference(&self, base: &Url, new_base: &Url, value: &str) -> Result<Option<String>> {
        if value.is_empty()
            || value.starts_with(['#', '?'])
            || value.starts_with("//")
            || Url::parse(value).is_ok()
        {
            return Ok(None);
        }
        let Some(path) =
            html::resolve_url(&self.project.public, base, value).and_then(|u| file_path(&u).ok())
        else {
            return Ok(None);
        };
        let old = self.project.resolve(&path)?;
        let dest = self.destination(&old);
        if html::resolve_url(&self.project.public, new_base, value)
            .and_then(|u| file_path(&u).ok())
            .and_then(|p| self.project.resolve(&p).ok())
            .as_deref()
            == Some(dest)
        {
            return Ok(None);
        }
        let local = file_path(new_base).map_err(|_| "ローカル URL を解決できません。")?;
        let dir = if new_base.path().ends_with('/') {
            local.as_path()
        } else {
            local.parent().ok_or("相対 URL の基準がありません。")?
        };
        let changed = if value.starts_with('/') && dest.starts_with(&self.project.public) {
            format!("/{}", relative_url(&self.project.public, dest, value)?)
        } else {
            relative_url(dir, dest, value)?
        };
        Ok(Some(changed))
    }
    fn styles(&self, base: &Url, new_base: &Url, css: &str) -> Result<String> {
        patched(css, self.style_patches(base, new_base, css)?)
    }
    fn style_patches(&self, base: &Url, new_base: &Url, css: &str) -> Result<Vec<Patch>> {
        let mut patches = Vec::new();
        for r in css_references(css).ok_or("CSS の URL 参照を読み取れません。")? {
            if let Some(url) = self.reference(base, new_base, &r.location)? {
                patches.push((
                    r.range,
                    url.replace('(', "%28")
                        .replace(')', "%29")
                        .replace('\'', "%27")
                        .replace('"', "%22"),
                ))
            }
        }
        Ok(patches)
    }
    fn markup(&self, path: &Path, raw: &str) -> Result<String> {
        let doc = Document::parse(raw, path);
        let origin = Url::parse(&doc.url).map_err(|_| "不正な URL です。")?;
        let next = Url::parse(&as_uri(self.destination(path))).map_err(|_| "不正な URL です。")?;
        let base = doc.base(&self.project.public)?;
        let mut new_base = next.clone();
        let mut changes = Vec::<Patch>::new();
        if let Some(e) = doc.base_element() {
            let href = e.val("href");
            let value = self.reference(&origin, &next, href)?;
            if let Some(v) = &value {
                changes.push(e.patch_attr(raw, "href", Some(v))?)
            }
            new_base = html::resolve_url(
                &self.project.public,
                &next,
                value.as_deref().unwrap_or(href),
            )
            .ok_or("base href が不正です。")?;
        }
        for el in &doc.elements {
            if el.tag == "base" {
                continue;
            }
            for key in [
                "href",
                "src",
                "data",
                "action",
                "formaction",
                "poster",
                "xlink:href",
            ] {
                if let Some(url) = self.reference(&base, &new_base, el.val(key))? {
                    changes.push(el.patch_attr(raw, key, Some(&url))?)
                }
            }
            if el.tag == "style" {
                let css = &raw[el.inner()];
                let updated = self.styles(&base, &new_base, css)?;
                if updated != css {
                    changes.push((el.inner(), updated))
                }
            }
            if let Some(a) = el.data("style") {
                let updates = self.style_patches(&base, &new_base, &a.value)?;
                if !updates.is_empty() {
                    changes.push(a.patch_value(raw, updates)?)
                }
            }
            for key in ["srcset", "imagesrcset"] {
                let srcset = el.val(key);
                if srcset.is_empty() {
                    continue;
                }
                let mut edits = Vec::new();
                for range in srcset_urls(srcset) {
                    if let Some(changed) =
                        self.reference(&base, &new_base, &srcset[range.clone()])?
                    {
                        edits.push((range, changed))
                    }
                }
                if !edits.is_empty()
                    && let Some(attr) = el.data(key)
                {
                    changes.push(attr.patch_value(raw, edits)?)
                }
            }
        }
        patched(raw, changes)
    }
}
impl Project {
    pub fn rename(&mut self, card: Card, next: &str) -> Result<()> {
        let from = card.path(self)?;
        let to = self.html_path(next)?;
        if from == to {
            return Ok(());
        }
        let css = from.with_extension("css");
        let next_css = to.with_extension("css");
        if css == self.library
            || next_css == self.library
            || self.read(&to)?.is_some()
            || css != next_css && self.read(&next_css)?.is_some()
        {
            return Err("移動先の HTML または同名 CSS がすでに存在します。".into());
        }
        let mapping = Move {
            project: self,
            from: &from,
            to: &to,
            css: css.clone(),
            next_css,
        };
        let mut seen = HashSet::new();
        let mut operations = Vec::new();
        let mut moved = Vec::new();
        for c in self.cards() {
            let path = c.path(self)?;
            if path == from {
                moved.push(c)
            }
            if !seen.insert(path.clone()) {
                continue;
            }
            let html = self.source(&path)?;
            let candidate = mapping.markup(&path, &html)?;
            if html != candidate || path == from {
                operations.push((
                    mapping.destination(&path).to_path_buf(),
                    Some(candidate.into_bytes()),
                ));
                if path == from {
                    operations.push((path.clone(), None))
                }
            }
            let file = path.with_extension("css");
            if file == self.library || !seen.insert(file.clone()) || self.read(&file)?.is_none() {
                continue;
            }
            let new = mapping.destination(&file);
            let before = self.source(&file)?;
            let url = |p: &Path| Url::parse(&as_uri(p)).map_err(|_| "CSS URL が不正です。");
            let after = mapping.styles(&url(&file)?, &url(new)?, &before)?;
            if after != before || file != new {
                operations.push((new.to_path_buf(), Some(after.into_bytes())));
                if file != new {
                    operations.push((file, None))
                }
            }
        }
        for (p, v) in operations {
            self.stage(&p, v)?
        }
        for c in moved {
            c.data_mut(self)["path"] = json!(next)
        }
        self.write_manifest()
    }
}
