//! A source index, not a DOM serializer. Each edit is a checked slice replacement;
//! comments, whitespace, quoting, spelling, line endings and untouched tags survive.
use super::*;
use crate::vocabulary::*;
use std::{collections::HashMap, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub range: Range<usize>,
    pub value_range: Option<Range<usize>>,
    pub quote: Option<u8>,
    pub unresolved: bool,
}
#[derive(Clone, Debug)]
pub struct Element {
    pub tag: String,
    pub attrs: Vec<Attribute>,
    pub open: Range<usize>,
    pub close: Range<usize>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub depth: usize,
    pub ordinal: usize,
    pub type_index: usize,
    pub subtree_end: usize,
    pub void: bool,
    pub foreign: bool,
    pub direct: bool,
    pub content: String,
    pub path: String,
    pub selector: Option<String>,
}
#[derive(Debug)]
pub struct Document<'a> {
    pub raw: &'a str,
    pub url: String,
    pub elements: Vec<Element>,
    pub diagnostics: Vec<Value>,
    pub roots: Vec<usize>,
    pub bounds: Vec<usize>,
    pub counts: HashMap<String, usize>,
    pub media: Vec<String>,
}

pub type Patch = (Range<usize>, String);
pub fn patched(raw: &str, mut patches: Vec<Patch>) -> Result<String> {
    patches.sort_by_key(|(range, _)| (range.start, range.end));
    let mut output = String::with_capacity(raw.len());
    let mut from = 0;
    for (range, next) in patches {
        let previous = raw
            .get(from..range.start)
            .ok_or("編集範囲が競合しています。")?;
        if raw.get(range.clone()).is_none() {
            return Err("編集範囲が不正です。".into());
        }
        output.push_str(previous);
        output.push_str(&next);
        from = range.end;
    }
    output.push_str(raw.get(from..).ok_or("編集位置が不正です。")?);
    Ok(output)
}
pub fn identifier(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn custom(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|b| b.is_ascii_lowercase())
        && s.contains('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
pub fn decode(raw: &str) -> (String, bool) {
    decode_tracking(raw, |_, _| {})
}
fn decode_tracking(raw: &str, mut entity: impl FnMut(usize, usize)) -> (String, bool) {
    let mut output = String::with_capacity(raw.len());
    let (mut tail, mut unknown) = (raw, false);
    while let Some((left, right)) = tail.split_once('&') {
        output.push_str(left);
        tail = right;
        if let Some(decimal) = tail.strip_prefix('#') {
            let (digits, base) = if let Some(hex) = decimal.strip_prefix(['x', 'X']) {
                (hex, 16)
            } else {
                (decimal, 10)
            };
            let count = digits
                .bytes()
                .take_while(|b| {
                    if base == 16 {
                        b.is_ascii_hexdigit()
                    } else {
                        b.is_ascii_digit()
                    }
                })
                .count();
            if count > 0 {
                output.push(numeric(
                    u32::from_str_radix(&digits[..count], base).unwrap_or(0xfffd),
                ));
                tail = &digits[count..];
                tail = tail.strip_prefix(';').unwrap_or(tail);
                entity(output.len(), raw.len() - tail.len());
                continue;
            }
        }
        let n = tail.bytes().take_while(u8::is_ascii_alphanumeric).count();
        if n > 0
            && tail.as_bytes().get(n) == Some(&b';')
            && let Some(value) = named(&tail[..n])
        {
            output.push_str(value);
            tail = &tail[n + 1..];
            entity(output.len(), raw.len() - tail.len());
            continue;
        }
        // A display value can still be shown as authored, but an ambiguous
        // character reference must not be used to locate an editing target.
        unknown |= n > 0 || tail.starts_with('#');
        output.push('&');
    }
    output.push_str(tail);
    (output, unknown)
}
fn whitespace(b: u8) -> bool {
    b.is_ascii_whitespace()
}
pub fn head_content(next: &str) -> bool {
    matches!(
        next,
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "noframes"
            | "noscript"
            | "script"
            | "style"
            | "template"
            | "title"
    )
}
/// Close an optional end tag only inside its current list, table or
/// template. Intervening inline descendants end at the same source byte.
fn implied_boundary(elements: &[Element], stack: &[usize], next: &str) -> Option<usize> {
    let current = &elements[*stack.last()?];
    if current.foreign && current.tag != "foreignobject" {
        return None;
    }
    match current.tag.as_str() {
        "head" if !head_content(next) => return Some(stack.len() - 1),
        "colgroup" if !matches!(next, "col" | "template") => return Some(stack.len() - 1),
        _ => {}
    }
    let (names, limit): (&[&str], &[&str]) = match next {
        "li" => (&["li"], &["ul", "ol", "menu"]),
        "dd" | "dt" => (&["dt", "dd"], &["dl"]),
        "address" | "article" | "aside" | "blockquote" | "details" | "dialog" | "div" | "dl"
        | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "h1" | "h2" | "h3" | "h4"
        | "h5" | "h6" | "header" | "hgroup" | "hr" | "main" | "menu" | "nav" | "ol" | "p"
        | "pre" | "search" | "section" | "table" | "ul" => {
            (&["p"], &["table", "td", "th", "button", "object"])
        }
        "caption" | "colgroup" => (&["caption"], &["table"]),
        "thead" | "tbody" | "tfoot" => (
            &["caption", "thead", "tbody", "tfoot", "tr", "td", "th"],
            &["table"],
        ),
        "tr" => (
            &["caption", "tr", "td", "th"],
            &["table", "thead", "tbody", "tfoot"],
        ),
        "td" | "th" => (&["td", "th"], &["table", "tr"]),
        "option" => (&["option"], &["select", "optgroup", "datalist"]),
        "optgroup" => (&["option", "optgroup"], &["select"]),
        "rb" | "rtc" => (&["rb", "rtc"], &["ruby"]),
        "rt" => (&["rb", "rt", "rp"], &["ruby"]),
        "rp" => (&["rb", "rt", "rtc", "rp"], &["ruby"]),
        _ => return None,
    };
    for (pos, &i) in stack.iter().enumerate().rev() {
        let tag = elements[i].tag.as_str();
        if tag == "template" || limit.contains(&tag) {
            break;
        }
        if names.contains(&tag) {
            return Some(pos);
        }
    }
    None
}

fn attributes(s: &str, mut i: usize) -> Option<(Vec<Attribute>, usize, bool)> {
    let b = s.as_bytes();
    let mut attrs = Vec::new();
    while i < b.len() {
        let start = i;
        while i < b.len() && whitespace(b[i]) {
            i += 1
        }
        if i >= b.len() {
            break;
        }
        if b[i] == b'>' {
            return Some((attrs, i + 1, false));
        }
        if b[i] == b'/' && b.get(i + 1) == Some(&b'>') {
            return Some((attrs, i + 2, true));
        }
        let n = i;
        while i < b.len() && !whitespace(b[i]) && !b"=/>".contains(&b[i]) {
            i += 1
        }
        if n == i {
            i += 1;
            continue;
        }
        let name = s[n..i].to_ascii_lowercase();
        let saved = i;
        while i < b.len() && whitespace(b[i]) {
            i += 1
        }
        let (mut quote, mut value_range) = (None, None);
        if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && whitespace(b[i]) {
                i += 1
            }
            match b.get(i) {
                Some(c @ (b'"' | b'\'')) => {
                    quote = Some(*c);
                    i += 1;
                    let v = i;
                    while i < b.len() && b[i] != *c {
                        i += 1
                    }
                    value_range = Some(v..i);
                    i += 1;
                }
                _ => {
                    let v = i;
                    while i < b.len() && !whitespace(b[i]) && b[i] != b'>' {
                        i += 1
                    }
                    value_range = Some(v..i);
                }
            }
        } else {
            i = saved
        }
        let (value, unresolved) = value_range
            .as_ref()
            .map_or_else(|| (String::new(), false), |r| decode(&s[r.clone()]));
        attrs.push(Attribute {
            name,
            value,
            range: start..i,
            value_range,
            quote,
            unresolved,
        });
    }
    None
}

impl Attribute {
    fn escape_value(&self, v: &str) -> String {
        match self.quote {
            Some(b'\'') => escape(v).replace('\'', "&#39;"),
            _ => attr(v),
        }
    }
    fn encode(&self, v: &str) -> String {
        if self.quote.is_none()
            && (v.is_empty() || v.bytes().any(|b| whitespace(b) || b"='\"<>`".contains(&b)))
        {
            format!("\"{}\"", attr(v))
        } else {
            self.escape_value(v)
        }
    }

    /// CSS and srcset lexers index decoded UTF-8. Map each boundary back to
    /// its original spelling instead of re-encoding untouched attribute text.
    pub fn patch_value(&self, source: &str, edits: Vec<Patch>) -> Result<Patch> {
        let range = self.value_range.clone().ok_or("属性に値がありません。")?;
        let raw = &source[range.clone()];
        let next = patched(&self.value, edits.clone())?;
        if self.quote.is_none() && self.encode(&next).starts_with('"') {
            return Ok((range, self.encode(&next)));
        }
        let mut offsets = vec![(0, 0)];
        decode_tracking(raw, |decoded, authored| offsets.push((decoded, authored)));
        let boundary = |index| {
            let (decoded, authored) =
                offsets[offsets.partition_point(|&(end, _)| end <= index) - 1];
            authored + (index - decoded)
        };
        let updates = edits
            .into_iter()
            .map(|(pos, v)| {
                (
                    boundary(pos.start)..boundary(pos.end),
                    self.escape_value(&v),
                )
            })
            .collect();
        let replaced = patched(raw, updates)?;
        if decode(&replaced).0 != next {
            return Err("文字参照を保持したまま属性を変更できません。".into());
        }
        Ok((range, replaced))
    }
}

impl Element {
    pub fn data(&self, name: &str) -> Option<&Attribute> {
        self.attrs.iter().find(|a| a.name == name)
    }
    pub fn val(&self, name: &str) -> &str {
        self.data(name).map_or("", |a| a.value.as_str())
    }
    pub fn has(&self, name: &str) -> bool {
        self.data(name).is_some()
    }
    pub fn id(&self) -> &str {
        self.val("data-og-id").trim()
    }
    pub fn key(&self) -> &str {
        self.val("data-og-internal-id").trim()
    }
    pub fn range(&self) -> Range<usize> {
        self.open.start..self.close.end
    }
    pub fn inner(&self) -> Range<usize> {
        self.open.end..self.close.start
    }
    pub fn class(&self, class: &str) -> bool {
        self.val("class")
            .split_ascii_whitespace()
            .any(|k| k == class)
    }
    pub fn can_receive(&self) -> bool {
        let t = self.tag.as_str();
        !self.void
            && !self.foreign
            && !NON_OPERATIONAL.contains(&t)
            && !RAW_TEXT.contains(&t)
            && !SVG.contains(&t)
            && (GENERIC_FLOW_CONTAINER.contains(&t)
                || t.contains('-')
                || !STANDARD_HTML.contains(&t))
    }
    pub fn insertion(&self, s: &str) -> usize {
        let pos = self.open.end - 1;
        if s.as_bytes()[pos - 1] == b'/' && !self.attrs.last().is_some_and(|a| a.range.end == pos) {
            pos - 1
        } else {
            pos
        }
    }
    pub fn patch_attr(&self, s: &str, name: &str, value: Option<&str>) -> Result<Patch> {
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_:".contains(&b))
            || name.is_empty()
        {
            return Err("属性名が不正です。".into());
        }
        if let Some(a) = self.data(name) {
            if let Some(v) = value {
                if let Some(range) = a.value_range.clone() {
                    return Ok((range, a.encode(v)));
                }
                let pos = a.range.end;
                return Ok((pos..pos, format!("=\"{}\"", attr(v))));
            }
            // Removal must not make a previously shadowed duplicate effective.
            let mut span = a.range.clone();
            let mut kept = String::new();
            for item in self.attrs.iter().filter(|x| x.name == name).skip(1) {
                kept.push_str(&s[span.end..item.range.start]);
                span.end = item.range.end;
            }
            return Ok((span, kept));
        }
        let pos = self.insertion(s);
        Ok((
            pos..pos,
            value
                .map(|v| format!(" {name}=\"{}\"", attr(v)))
                .unwrap_or_default(),
        ))
    }
}

// A line belongs to an element only when its opening tag is preceded by
// indentation alone. Never split the CR and LF of a Windows line ending.
pub(crate) fn line(raw: &str, start: usize) -> (usize, &str) {
    if let Some(n) = raw[..start].rfind('\n') {
        let indent = &raw[n + 1..start];
        if indent.trim_matches([' ', '\t']).is_empty() {
            return (n - usize::from(raw[..n].ends_with('\r')), indent);
        }
    }
    (start, "")
}

/// Preserve the existing indentation including the line containing the closing
/// tag. Do not reformat the fragment body (it can contain significant whitespace).
pub(crate) fn placed(
    doc: &Document,
    anchor: &Element,
    position: &str,
    at: usize,
    fragment: &str,
) -> Patch {
    let raw = doc.raw;
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut index, mut indent) = line(raw, anchor.open.start);
    if matches!(position, "prepend" | "append") {
        let (closing, outer) = line(raw, anchor.close.start);
        if closing != anchor.close.start {
            let sibling = anchor.children.iter().find_map(|&i| {
                let start = doc.elements[i].open.start;
                let (p, spaces) = line(raw, start);
                (p != start).then_some(spaces)
            });
            let nested = if let Some(indent) = sibling {
                indent.to_string()
            } else {
                let unit = if outer.contains('\t') { "\t" } else { "  " };
                format!("{outer}{unit}")
            };
            let p = if position == "append" { closing } else { at };
            return (p..p, format!("{newline}{nested}{fragment}"));
        }
        if position == "append" && index != anchor.open.start && raw[anchor.inner()].contains('\n')
        {
            let unit = if indent.contains('\t') { "\t" } else { "  " };
            return (
                at..at,
                format!("{newline}{indent}{unit}{fragment}{newline}{indent}"),
            );
        }
        indent = "";
    }
    if position != "before" {
        index = at
    }
    (index..index, format!("{newline}{indent}{fragment}"))
}

impl<'a> Document<'a> {
    pub fn parse(raw: &'a str, path: &Path) -> Self {
        let mut doc = Self {
            raw,
            url: as_uri(path),
            elements: Vec::new(),
            diagnostics: Vec::new(),
            roots: Vec::new(),
            bounds: raw
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .chain([raw.len()])
                .collect(),
            counts: HashMap::new(),
            media: Vec::new(),
        };
        let b = raw.as_bytes();
        let mut cursor = 0;
        let mut stack = Vec::<usize>::new();
        let lower = raw.to_ascii_lowercase();
        let mut types = HashMap::<(Option<usize>, String), usize>::new();
        let mut raw_mode = false;
        while cursor < raw.len() {
            let start = if raw_mode {
                let t = &doc.elements[*stack.last().unwrap()].tag;
                let close = format!("</{t}");
                if t == "plaintext" {
                    raw.len()
                } else {
                    lower[cursor..]
                        .match_indices(&close)
                        .map(|(p, _)| cursor + p)
                        .find(|p| {
                            b.get(p + close.len())
                                .is_some_and(|c| whitespace(*c) || b">/".contains(c))
                        })
                        .unwrap_or(raw.len())
                }
            } else {
                raw[cursor..].find('<').map_or(raw.len(), |i| cursor + i)
            };
            let parent = stack.last().copied();
            if start > cursor {
                doc.add_text(parent, &raw[cursor..start], raw_mode)
            }
            if start == raw.len() {
                break;
            }
            raw_mode = false;
            cursor = start + 1;
            if raw[start..].starts_with("<!--") {
                cursor = raw[cursor..]
                    .find("-->")
                    .map_or(raw.len(), |i| cursor + i + 3);
                continue;
            }
            if raw[start..].starts_with("<![CDATA[") {
                let end = raw[start + 9..]
                    .find("]]>")
                    .map_or(raw.len(), |i| start + 9 + i);
                doc.add_text(parent, &raw[start + 9..end], true);
                cursor = (end + 3).min(raw.len());
                continue;
            }
            if b.get(cursor).is_some_and(|c| b"!?".contains(c)) {
                cursor = raw[cursor..]
                    .find('>')
                    .map_or(raw.len(), |i| cursor + i + 1);
                continue;
            }
            let closing = b.get(cursor) == Some(&b'/');
            if closing {
                cursor += 1
            }
            if !b.get(cursor).is_some_and(u8::is_ascii_alphabetic) {
                doc.add_text(parent, &raw[start..cursor], false);
                continue;
            }
            let tag_start = cursor;
            while cursor < raw.len() && !whitespace(b[cursor]) && !b"/>".contains(&b[cursor]) {
                cursor += 1
            }
            let tag = lower[tag_start..cursor].to_owned();
            let Some((attrs, end, slash)) = attributes(raw, cursor) else {
                doc.diagnostics.push(error(
                    "invalid-html",
                    "閉じられていない開始タグです。",
                    path,
                    None,
                ));
                break;
            };
            cursor = end;
            if closing {
                if let Some(offset) = stack.iter().rposition(|&i| doc.elements[i].tag == tag) {
                    while stack.len() > offset {
                        let i = stack.pop().unwrap();
                        doc.end(i, start..if stack.len() == offset { end } else { start });
                    }
                }
                continue;
            }
            while let Some(boundary) = implied_boundary(&doc.elements, &stack, &tag) {
                while stack.len() > boundary {
                    doc.end(stack.pop().unwrap(), start..start)
                }
            }
            if stack.len() > 1024 {
                doc.diagnostics.push(error(
                    "html-depth",
                    "HTML の入れ子が深すぎます。",
                    path,
                    None,
                ));
                break;
            }
            let idx = doc.elements.len();
            let parent = stack.last().copied();
            let ordinal = if let Some(i) = parent {
                doc.elements[i].children.push(idx);
                doc.elements[i].children.len()
            } else {
                doc.roots.push(idx);
                doc.roots.len()
            };
            let type_index = types.entry((parent, tag.clone())).or_default();
            *type_index += 1;
            let prefix = parent
                .map(|i| format!("{} > ", doc.elements[i].path))
                .unwrap_or_default();
            let dom_path = format!("{prefix}{tag}:nth-of-type({type_index})");
            let void = slash || VOID.contains(&tag.as_str());
            let foreign = matches!(tag.as_str(), "svg" | "math")
                || parent.is_some_and(|i| {
                    doc.elements[i].foreign && doc.elements[i].tag != "foreignobject"
                });
            raw_mode = !void && RAW_TEXT.contains(&tag.as_str());
            let el = Element {
                tag,
                attrs,
                open: start..end,
                close: end..end,
                parent,
                children: Vec::new(),
                depth: stack.len(),
                ordinal,
                type_index: *type_index,
                subtree_end: idx + 1,
                void,
                foreign,
                direct: false,
                content: String::new(),
                path: dom_path,
                selector: None,
            };
            for (key, value) in [
                ("id", el.val("id")),
                ("data-og-id", el.id()),
                ("data-og-internal-id", el.key()),
            ] {
                if !value.is_empty() {
                    *doc.counts.entry(format!("{key}={value}")).or_default() += 1;
                }
            }
            *doc.counts.entry(el.tag.clone()).or_default() += 1;
            for class in el.val("class").split_ascii_whitespace() {
                *doc.counts.entry(format!(".{class}")).or_default() += 1;
                *doc.counts.entry(format!("{}.{class}", el.tag)).or_default() += 1;
            }
            doc.elements.push(el);
            if !void {
                stack.push(idx)
            }
        }
        for &i in stack.iter().rev() {
            doc.end(i, raw.len()..raw.len())
        }
        for el in &mut doc.elements {
            el.content = el
                .content
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            el.selector = selector(el, &doc.counts);
        }
        doc
    }
    fn add_text(&mut self, index: Option<usize>, s: &str, raw_mode: bool) {
        if let Some(i) = index {
            let el = &mut self.elements[i];
            let value = if raw_mode && !RCDATA.contains(&el.tag.as_str()) {
                s.into()
            } else {
                decode(s).0
            };
            if !value.trim().is_empty() {
                el.direct = true
            }
            el.content.push_str(&value)
        }
    }
    fn end(&mut self, i: usize, range: Range<usize>) {
        self.elements[i].close = range;
        self.elements[i].subtree_end = self.elements.len();
        if let Some(p) = self.elements[i].parent {
            let (left, right) = self.elements.split_at_mut(i);
            let el = &right[0];
            left[p].content.push_str(&el.content);
        }
    }
    pub fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.elements[i].parent, |&p| self.elements[p].parent)
    }
    pub fn siblings(&self, i: usize) -> &[usize] {
        self.elements[i]
            .parent
            .map_or(&self.roots, |p| &self.elements[p].children)
    }
    pub fn position(&self, byte: usize) -> usize {
        self.bounds.partition_point(|&p| p < byte)
    }
    pub fn unique(&self, key: &str, value: &str) -> bool {
        !value.is_empty() && self.counts.get(&format!("{key}={value}")) == Some(&1)
    }
    pub fn stable_key(&self, i: usize) -> bool {
        let el = &self.elements[i];
        self.unique("data-og-internal-id", el.key())
            && el
                .data("data-og-internal-id")
                .is_some_and(|a| !a.unresolved)
    }
    pub fn locator(&self, i: usize) -> Value {
        let el = &self.elements[i];
        let mut data = json!({"documentURL":self.url,"domPath":el.path,
            "sourceRange":{"start":self.position(el.open.start),"end":self.position(el.close.end)},
            "contentHash":stable(&self.raw[el.range()])});
        if let Some(s) = &el.selector {
            data["selector"] = json!(s)
        }
        data
    }
    pub fn session_ref(&self, i: usize) -> String {
        let el = &self.elements[i];
        format!(
            "ogref-session:node:{}:{}:{}-{}:{}",
            stable(&self.url),
            stable(&el.path),
            self.position(el.open.start),
            self.position(el.close.end),
            stable(&self.raw[el.range()])
        )
    }
    /// Only the first base in the document tree sets the base URL.
    pub fn base_element(&self) -> Option<&Element> {
        self.elements.iter().enumerate().find_map(|(i, el)| {
            (el.tag == "base"
                && el.has("href")
                && !el.foreign
                && !self
                    .ancestors(i)
                    .any(|n| self.elements[n].tag == "template"))
            .then_some(el)
        })
    }
    pub fn base(&self, public: &Path) -> Result<Url> {
        let url = Url::parse(&self.url).map_err(|_| "ファイル URL が不正です。")?;
        Ok(self
            .base_element()
            .and_then(|el| resolve_url(public, &url, el.val("href")))
            .unwrap_or(url))
    }
    /// Resolve an inserted relative link against the same base as the browser.
    pub fn local_href(&self, public: &Path, target: &Path) -> Result<String> {
        let base = self.base(public)?;
        let file =
            file_path(&base).map_err(|_| "外部の base URL にローカル資源を追加できません。")?;
        let dir = if base.path().ends_with('/') {
            file.as_path()
        } else {
            file.parent().ok_or("リンクの基準位置が不正です。")?
        };
        relative_url(dir, target, "")
    }
    pub fn local(&self, public: &Path, href: &str) -> Option<PathBuf> {
        file_path(&resolve_url(public, &self.base(public).ok()?, href)?).ok()
    }
}

/// In an authored document / refers to htmlRoot. A protocol-relative URL
/// refers to a remote host, never to a Windows share.
pub fn resolve_url(public: &Path, base: &Url, href: &str) -> Option<Url> {
    let href = href.trim();
    if href.starts_with("//") || href.contains('\\') {
        return None;
    }
    if base.scheme() == "file" && href.starts_with('/') {
        let root = Url::from_directory_path(display(public)).ok()?;
        // Normalize dot segments before joining, so /../ stays in htmlRoot.
        let absolute = Url::parse("https://root.invalid/").ok()?.join(href).ok()?;
        return root
            .join(&format!(".{}", &absolute[url::Position::BeforePath..]))
            .ok();
    }
    let resolved = base.join(href).ok()?;
    if resolved.scheme() == "file"
        && (base.scheme() != "file" || resolved.host_str() != base.host_str())
    {
        return None;
    }
    Some(resolved)
}

fn selector(el: &Element, counts: &HashMap<String, usize>) -> Option<String> {
    let unique = |k: &str| counts.get(k) == Some(&1);
    let attr_selector = |name: &str| {
        let a = el.data(name)?;
        let v = &a.value;
        let key = if name == "id" { v.as_str() } else { v.trim() };
        if key.is_empty()
            || v.contains(['\n', '\r', '\0'])
            || a.unresolved
            || !unique(&format!("{name}={key}"))
        {
            return None;
        }
        if name == "id" && identifier(v) {
            return Some(format!("#{v}"));
        }
        Some(format!(
            "[{name}=\"{}\"]",
            v.replace('\\', "\\\\").replace('"', "\\\"")
        ))
    };
    if let Some(s) = attr_selector("id") {
        return Some(s);
    }
    if el.data("class").is_some_and(|a| !a.unresolved) {
        for word in el
            .val("class")
            .split_ascii_whitespace()
            .filter(|s| identifier(s))
        {
            let class = format!(".{word}");
            if unique(&class) {
                return Some(class);
            }
            let typed = format!("{}{class}", el.tag);
            if identifier(&el.tag) && unique(&typed) {
                return Some(typed);
            }
        }
    }
    if identifier(&el.tag) && custom(&el.tag) && unique(&el.tag) {
        return Some(el.tag.clone());
    }
    attr_selector("data-og-internal-id").or_else(|| attr_selector("data-og-id"))
}
