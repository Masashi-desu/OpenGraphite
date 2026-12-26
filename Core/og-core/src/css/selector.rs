use super::syntax::{delimiter, list, unescape};
use crate::html::{Document, Element};

#[derive(Default, Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq)]
pub struct Specificity(pub usize, pub usize, pub usize);
impl std::ops::AddAssign for Specificity {
    fn add_assign(&mut self, b: Self) {
        self.0 += b.0;
        self.1 += b.1;
        self.2 += b.2
    }
}

#[derive(Debug, Clone)]
enum Simple {
    Tag(String),
    Id(String),
    Class(String),
    Attr(String, String, String, bool),
    Any(Vec<Selector>, bool),
    Pseudo(String, String),
    Host(Option<Box<Selector>>),
}
#[derive(Debug, Clone)]
pub enum Target {
    Element,
    Host,
    Part(Vec<String>),
    Slotted(Box<Selector>),
    Generated,
}

#[derive(Debug, Clone)]
pub struct Selector {
    pub raw: String,
    pub specificity: Specificity,
    pub target: Target,
    parts: Vec<(u8, Vec<Simple>)>,
}

fn ident(s: &str, mut at: usize) -> Option<(String, usize)> {
    let start = at;
    let b = s.as_bytes();
    while at < s.len() {
        match b[at] {
            b'\\' => {
                at += 1;
                if at == b.len() {
                    return None;
                }
                if b[at].is_ascii_hexdigit() {
                    let n = b[at..]
                        .iter()
                        .take(6)
                        .take_while(|ch| ch.is_ascii_hexdigit())
                        .count();
                    at += n;
                    if b.get(at).is_some_and(u8::is_ascii_whitespace) {
                        at += 1
                    }
                } else {
                    at += s[at..].chars().next()?.len_utf8()
                }
            }
            b'_' | b'-' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | 128..=255 => at += 1,
            _ => break,
        }
    }
    if at == start || b[start].is_ascii_digit() {
        return None;
    }
    Some((unescape(&s[start..at]), at))
}

fn attribute(s: &str) -> Option<Simple> {
    let (name, i) = ident(s, 0)?;
    let name = name.to_ascii_lowercase();
    let rest = s[i..].trim();
    if rest.is_empty() {
        return Some(Simple::Attr(name, String::new(), String::new(), false));
    }
    let op = ["~=", "|=", "^=", "$=", "*=", "="]
        .into_iter()
        .find(|op| rest.starts_with(op))?;
    let value = rest[op.len()..].trim();
    let (expected, i) = if value.starts_with(['\'', '"']) {
        let mut pos = 1;
        let b = value.as_bytes();
        while pos < b.len() && b[pos] != b[0] {
            if b[pos] == b'\\' {
                pos += 1
            }
            pos += 1;
        }
        if pos >= b.len() {
            return None;
        }
        (unescape(&value[1..pos]), pos + 1)
    } else {
        ident(value, 0)?
    };
    let case = value[i..].trim().to_ascii_lowercase();
    if !matches!(case.as_str(), "i" | "s" | "") {
        return None;
    }
    Some(Simple::Attr(name, op.into(), expected, case == "i"))
}

pub(crate) fn escape_identifier(value: &str) -> String {
    let mut text = String::new();
    for (index, c) in value.chars().enumerate() {
        if c.is_ascii_alphabetic()
            || c == '_'
            || index > 0 && (c.is_ascii_digit() || c == '-')
            || !c.is_ascii()
        {
            text.push(c);
        } else {
            text.push_str(&format!("\\{:x} ", c as u32))
        }
    }
    text
}

/// Raise specificity without matching any element outside the base selector.
pub(super) fn specificity_guard(base: &str, level: usize) -> String {
    format!(":is(#og-specificity-guard-{level}, {base})")
}

impl Selector {
    /// Recreate only an exact per-element selector. Never rewrite attribute
    /// contents, code in custom properties, or selectors of unrelated nodes.
    pub(crate) fn duplicate(
        &self,
        keys: &std::collections::HashMap<String, String>,
        names: &std::collections::HashMap<String, String>,
        ids: &std::collections::HashMap<String, String>,
    ) -> Option<String> {
        let [(_, items)] = self.parts.as_slice() else {
            return None;
        };
        let (part, suffix) = items.split_first()?;
        let (base, end) = match part {
            Simple::Id(key) if self.raw.starts_with('#') => (
                format!("#{}", escape_identifier(ids.get(key)?)),
                ident(&self.raw, 1)?.1,
            ),
            Simple::Attr(name, op, key, false) if op == "=" && self.raw.starts_with('[') => {
                let value = match name.as_str() {
                    "data-og-internal-id" => keys,
                    "data-og-id" => names,
                    "id" => ids,
                    _ => return None,
                }
                .get(key)?;
                let end = delimiter(&self.raw, 1, self.raw.len(), b"]")?;
                if end == self.raw.len() {
                    return None;
                }
                (
                    format!("[{name}=\"{}\"]", escape_identifier(value)),
                    end + 1,
                )
            }
            _ => return None,
        };
        // State pseudo-classes keep their literal spelling. Functional selector
        // lists are only safe when they match a guard emitted by the editor.
        if suffix
            .iter()
            .all(|test| matches!(test, Simple::Pseudo(_, _)))
        {
            return Some(base + &self.raw[end..]);
        }
        let mut next = base.clone();
        let mut tail = &self.raw[end..];
        for level in 0..suffix.len() {
            tail = tail.strip_prefix(&specificity_guard(&self.raw[..end], level))?;
            next.push_str(&specificity_guard(&base, level));
        }
        tail.is_empty().then_some(next)
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::parse_at(s, 0)
    }
    fn parse_at(s: &str, depth: usize) -> Option<Self> {
        if depth > 32 || s.is_empty() {
            return None;
        }
        let mut result = Self {
            raw: s.to_owned(),
            specificity: Specificity::default(),
            target: Target::Element,
            parts: Vec::new(),
        };
        let (mut i, mut link) = (0, b' ');
        let b = s.as_bytes();
        while i < b.len() {
            let mut items = Vec::new();
            let start = i;
            match b[i] {
                b'*' => i += 1,
                b'#' | b'.' | b'[' | b':' => {}
                _ => {
                    let (name, next) = ident(s, i)?;
                    items.push(Simple::Tag(name.to_ascii_lowercase()));
                    i = next;
                    result.specificity.2 += 1;
                }
            }
            while i < s.len() {
                match b[i] {
                    b'#' | b'.' => {
                        let (value, next) = ident(s, i + 1)?;
                        if b[i] == b'#' {
                            items.push(Simple::Id(value));
                            result.specificity.0 += 1;
                        } else {
                            items.push(Simple::Class(value));
                            result.specificity.1 += 1;
                        }
                        i = next;
                    }
                    b'[' => {
                        let end = delimiter(s, i + 1, s.len(), b"]")?;
                        if end >= s.len() {
                            return None;
                        }
                        items.push(attribute(s[i + 1..end].trim())?);
                        result.specificity.1 += 1;
                        i = end + 1;
                    }
                    b':' => {
                        let generated = b.get(i + 1) == Some(&b':');
                        let (name, next) = ident(s, i + 1 + usize::from(generated))?;
                        let name = name.to_ascii_lowercase();
                        i = next;
                        let arg = if b.get(i) == Some(&b'(') {
                            let end = delimiter(s, i + 1, s.len(), b")")?;
                            if end >= s.len() {
                                return None;
                            }
                            let arg = s[i + 1..end].trim();
                            if arg.is_empty() {
                                return None;
                            }
                            i = end + 1;
                            Some(arg)
                        } else {
                            None
                        };
                        if generated {
                            if i != s.len() {
                                return None;
                            }
                            result.specificity.2 += 1;
                            result.target = match name.as_str() {
                                "before" | "after" if arg.is_none() => Target::Generated,
                                "part" => Target::Part(
                                    arg?.split_ascii_whitespace().map(str::to_owned).collect(),
                                ),
                                "slotted" => {
                                    let selector = Self::parse_at(arg?, depth + 1)?;
                                    result.specificity += selector.specificity;
                                    Target::Slotted(Box::new(selector))
                                }
                                _ => return None,
                            };
                            break;
                        }
                        match name.as_str() {
                            "host" => {
                                if !items.is_empty() || !result.parts.is_empty() {
                                    return None;
                                }
                                let test = if let Some(a) = arg {
                                    let child = Self::parse_at(a, depth + 1)?;
                                    result.specificity += child.specificity;
                                    Some(Box::new(child))
                                } else {
                                    None
                                };
                                result.specificity.1 += 1;
                                result.target = Target::Host;
                                items.push(Simple::Host(test));
                            }
                            "is" | "not" | "where" => {
                                let nested = list(arg?, b",")
                                    .iter()
                                    .map(|s| Self::parse_at(s, depth + 1))
                                    .collect::<Option<Vec<_>>>()?;
                                if nested.is_empty() {
                                    return None;
                                }
                                if name != "where" {
                                    result.specificity +=
                                        nested.iter().map(|s| s.specificity).max()?
                                }
                                items.push(Simple::Any(nested, name == "not"));
                            }
                            "lang" | "nth-child" | "nth-last-child" | "nth-of-type"
                            | "nth-last-of-type" => {
                                let a = arg?;
                                if name.starts_with("nth-") && a.contains(" of ") {
                                    return None;
                                }
                                result.specificity.1 += 1;
                                items.push(Simple::Pseudo(name, a.into()));
                            }
                            "root" | "scope" | "empty" | "first-child" | "last-child"
                            | "only-child" | "first-of-type" | "last-of-type" | "only-of-type"
                            | "disabled" | "enabled" | "hover" | "focus" | "focus-visible"
                            | "focus-within" | "active" | "visited" | "link" | "checked"
                            | "indeterminate" | "placeholder-shown" | "required" | "optional"
                            | "valid" | "invalid" | "in-range" | "out-of-range" | "read-only"
                            | "read-write" | "target" | "fullscreen" | "open" | "modal"
                            | "popover-open" | "defined"
                                if arg.is_none() =>
                            {
                                result.specificity.1 += 1;
                                items.push(Simple::Pseudo(name, String::new()));
                            }
                            _ => return None,
                        }
                    }
                    _ => break,
                }
            }
            if i == start || result.parts.len() > 128 {
                return None;
            }
            result.parts.push((link, items));
            let prev = i;
            while b.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1
            }
            if i == b.len() {
                break;
            }
            if b">+~".contains(&b[i]) {
                link = b[i];
                i += 1;
                while b.get(i).is_some_and(u8::is_ascii_whitespace) {
                    i += 1
                }
                if i == b.len() {
                    return None;
                }
            } else if i == prev {
                return None;
            } else {
                link = b' '
            }
        }
        Some(result)
    }

    fn chain(&self, doc: &Document, i: usize, part: usize, host: Option<usize>) -> bool {
        let (op, tests) = &self.parts[part];
        if !tests.iter().all(|test| test.matches(doc, i, host)) {
            return false;
        }
        if part == 0 {
            return true;
        }
        let prev = |n| self.chain(doc, n, part - 1, host);
        let el = &doc.elements[i];
        match op {
            b'>' => el.parent.is_some_and(|p| {
                if let Some(h) = host
                    && doc.elements[p].tag == "template"
                    && doc.elements[p].parent == Some(h)
                {
                    return self.parts[part - 1]
                        .1
                        .iter()
                        .any(|test| matches!(test, Simple::Host(_)))
                        && prev(h);
                }
                prev(p)
            }),
            b'+' => el.ordinal > 1 && prev(doc.siblings(i)[el.ordinal - 2]),
            b'~' => doc.siblings(i)[..el.ordinal - 1].iter().any(|&p| prev(p)),
            _ => doc.ancestors(i).any(prev),
        }
    }
    pub fn matches(
        &self,
        doc: &Document,
        i: usize,
        scope: Option<usize>,
        shadow: Option<usize>,
    ) -> bool {
        match &self.target {
            Target::Generated => false,
            Target::Element => scope == shadow && self.chain(doc, i, self.parts.len() - 1, scope),
            Target::Host => {
                scope.is_some()
                    && (scope == Some(i) || scope == shadow)
                    && self.chain(doc, i, self.parts.len() - 1, scope)
            }
            Target::Part(names) => shadow.is_some_and(|h| {
                scope.is_none()
                    && names.iter().all(|name| {
                        doc.elements[i]
                            .val("part")
                            .split_ascii_whitespace()
                            .any(|s| s == name)
                    })
                    && self.chain(doc, h, self.parts.len() - 1, None)
            }),
            Target::Slotted(selector) => {
                let node = &doc.elements[i];
                if scope.is_none()
                    || scope != node.parent
                    || !selector.chain(doc, i, selector.parts.len() - 1, scope)
                {
                    return false;
                }
                let host = scope.unwrap();
                (host + 1..doc.elements[host].subtree_end).any(|k| {
                    let slot = &doc.elements[k];
                    slot.tag == "slot"
                        && slot.val("name") == node.val("slot")
                        && self.chain(doc, k, self.parts.len() - 1, scope)
                })
            }
        }
    }
}
fn nth(expr: &str, position: usize) -> bool {
    let value = expr
        .to_ascii_lowercase()
        .replace([' ', '\t', '\n', '\r'], "");
    let n = position as i64;
    match value.as_str() {
        "odd" => n % 2 == 1,
        "even" => n % 2 == 0,
        s => {
            let Some((a, b)) = s.split_once('n') else {
                return s.parse::<i64>() == Ok(n);
            };
            let a = match a {
                "" | "+" => 1,
                "-" => -1,
                s => {
                    if let Ok(i) = s.parse::<i32>() {
                        i as i64
                    } else {
                        return false;
                    }
                }
            };
            let b = if b.is_empty() {
                0
            } else if let Ok(i) = b.parse::<i32>() {
                i as i64
            } else {
                return false;
            };
            if a == 0 {
                b == n
            } else {
                (n - b) % a == 0 && (n - b) / a >= 0
            }
        }
    }
}

impl Simple {
    fn matches(&self, doc: &Document, i: usize, host: Option<usize>) -> bool {
        let e = &doc.elements[i];
        match self {
            Self::Tag(tag) => e.tag == *tag,
            Self::Class(class) => e.class(class),
            Self::Id(id) => e.val("id") == id,
            Self::Attr(name, op, expected, insensitive) => {
                if !e.has(name) {
                    return false;
                }
                if op.is_empty() {
                    return true;
                }
                let current = e.val(name);
                if *insensitive {
                    attribute_match(
                        &current.to_ascii_lowercase(),
                        op,
                        &expected.to_ascii_lowercase(),
                    )
                } else {
                    attribute_match(current, op, expected)
                }
            }
            Self::Any(selectors, negate) => {
                selectors
                    .iter()
                    .any(|s| s.chain(doc, i, s.parts.len() - 1, host))
                    != *negate
            }
            Self::Pseudo(name, arg) => pseudo(doc, e, i, name, arg),
            Self::Host(test) => {
                host == Some(i)
                    && test
                        .as_ref()
                        .is_none_or(|s| s.chain(doc, i, s.parts.len() - 1, host))
            }
        }
    }
}
fn attribute_match(actual: &str, op: &str, expected: &str) -> bool {
    match op {
        "=" => actual == expected,
        "|=" => {
            actual == expected
                || actual
                    .strip_prefix(expected)
                    .is_some_and(|s| s.starts_with('-'))
        }
        "~=" => actual.split_ascii_whitespace().any(|p| p == expected),
        "*=" => !expected.is_empty() && actual.contains(expected),
        "^=" => !expected.is_empty() && actual.starts_with(expected),
        "$=" => !expected.is_empty() && actual.ends_with(expected),
        _ => false,
    }
}
fn pseudo(doc: &Document, e: &Element, i: usize, name: &str, arg: &str) -> bool {
    let siblings = doc.siblings(i);
    let count = || {
        siblings
            .iter()
            .filter(|&&s| doc.elements[s].tag == e.tag)
            .count()
    };
    match name {
        "root" => e.tag == "html" && e.parent.is_none(),
        "scope" => true,
        "empty" => {
            e.children.is_empty() && {
                let mut rest = &doc.raw[e.inner()];
                while let Some(comment) = rest.strip_prefix("<!--") {
                    let Some((_, remaining)) = comment.split_once("-->") else {
                        return false;
                    };
                    rest = remaining;
                }
                rest.is_empty()
            }
        }
        "first-child" => e.ordinal == 1,
        "last-child" => e.ordinal == siblings.len(),
        "only-child" => siblings.len() == 1,
        "first-of-type" => e.type_index == 1,
        "last-of-type" => e.type_index == count(),
        "only-of-type" => count() == 1,
        "nth-child" => nth(arg, e.ordinal),
        "nth-last-child" => nth(arg, siblings.len() + 1 - e.ordinal),
        "nth-of-type" => nth(arg, e.type_index),
        "nth-last-of-type" => nth(arg, count() + 1 - e.type_index),
        "lang" => {
            let expected = arg
                .trim_matches(['"', '\''])
                .replace('_', "-")
                .to_lowercase();
            let lang = std::iter::once(i)
                .chain(doc.ancestors(i))
                .map(|i| &doc.elements[i])
                .find(|e| e.has("lang"))
                .map_or("", |e| e.val("lang"))
                .to_lowercase()
                .replace('_', "-");
            lang == expected
                || lang
                    .strip_prefix(&expected)
                    .is_some_and(|s| s.starts_with('-'))
        }
        "disabled" => e.has("disabled") || e.val("aria-disabled") == "true",
        "enabled" => !e.has("disabled") && e.val("aria-disabled") != "true",
        "checked" => e.has("checked") || e.has("selected") || e.val("aria-checked") == "true",
        "link" => matches!(e.tag.as_str(), "a" | "area") && e.has("href"),
        "required" => e.has("required"),
        "open" => e.has("open"),
        "read-only" => e.has("readonly"),
        _ => false,
    }
}
