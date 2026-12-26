//! Retain authored byte ranges while reducing the supported cascade.
use super::selector::Selector;
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct Declaration {
    pub name: String,
    pub value: String,
    pub important: bool,
    pub valid: bool,
    pub order: usize,
    pub full: Range<usize>,
    pub raw: Range<usize>,
}
#[derive(Debug, Clone)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    pub at: Vec<String>,
    pub full: Range<usize>,
    pub body: Range<usize>,
    pub declarations: Vec<Declaration>,
}
#[derive(Default, Debug)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub errors: Vec<String>,
    pub keyframes: bool,
}

/// A delimiter counts only at the current nesting depth. Strings, comments
/// and escaped code points are opaque, including data: URLs and custom values.
pub fn delimiter(s: &str, from: usize, end: usize, delims: &[u8]) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut levels = Vec::<u8>::new();
    let mut quote = None;
    let mut i = from;
    while i < end {
        let c = bytes[i];
        if c == b'\\' {
            if i + 1 >= end {
                return None;
            }
            i += 2;
            continue;
        }
        if let Some(q) = quote {
            if q == c {
                quote = None
            }
            i += 1;
            continue;
        }
        if c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            if i + 2 > end {
                return None;
            }
            i += s[i + 2..end].find("*/")? + 4;
            continue;
        }
        if levels.is_empty() && delims.contains(&c) {
            return Some(i);
        }
        match c {
            b'\'' | b'"' => quote = Some(c),
            b'(' => levels.push(b')'),
            b'[' => levels.push(b']'),
            b'{' => levels.push(b'}'),
            b')' | b']' | b'}' if levels.pop() != Some(c) => return None,
            _ => {}
        }
        i += 1;
    }
    (levels.is_empty() && quote.is_none()).then_some(end)
}
pub fn list<'a>(s: &'a str, by: &[u8]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let Some(e) = delimiter(s, i, s.len(), by) else {
            return vec![];
        };
        let word = s[i..e].trim();
        if !word.is_empty() {
            parts.push(word)
        }
        i = e + 1;
    }
    parts
}
pub fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut n = 0;
        let mut count = 0;
        while count < 6 && chars.peek().is_some_and(char::is_ascii_hexdigit) {
            n = n * 16 + chars.next().unwrap().to_digit(16).unwrap();
            count += 1;
        }
        if count > 0 {
            if chars.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                chars.next();
            }
            out.push(char::from_u32(n).unwrap_or('\u{fffd}'))
        } else if let Some(next) = chars.next() {
            out.push(next)
        }
    }
    out
}
pub fn strip_comments(s: &str) -> String {
    if !s.contains("/*") {
        return s.to_owned();
    }
    let mut output = String::new();
    let b = s.as_bytes();
    let (mut i, mut from, mut q) = (0, 0, None);
    while i < b.len() {
        if b[i] == b'\\' {
            i += 2;
            continue;
        }
        if let Some(c) = q {
            if c == b[i] {
                q = None
            }
        } else if b[i] == b'\'' || b[i] == b'"' {
            q = Some(b[i])
        } else if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            output.push_str(&s[from..i]);
            i = s[i + 2..].find("*/").map_or(s.len(), |n| i + n + 4);
            from = i;
            continue;
        }
        i += 1;
    }
    output.push_str(&s[from..]);
    output
}

fn skip(s: &str, mut from: usize, end: usize) -> Option<usize> {
    while from < end {
        if s.as_bytes()[from].is_ascii_whitespace() {
            from += 1
        } else if s[from..end].starts_with("/*") {
            from += s[from + 2..end].find("*/")? + 4
        } else {
            break;
        }
    }
    Some(from)
}
fn trim_end(s: &str, from: usize, mut end: usize) -> usize {
    while end > from {
        if s.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1
        } else if s[from..end].ends_with("*/") {
            if let Some(start) = s[from..end].rfind("/*") {
                end = from + start
            } else {
                break;
            }
        } else {
            break;
        }
    }
    end
}
pub fn declarations(s: &str, range: Range<usize>, order: &mut usize) -> Option<Vec<Declaration>> {
    let mut out = Vec::new();
    let mut start = range.start;
    loop {
        let i = skip(s, start, range.end)?;
        if i >= range.end {
            break;
        }
        if s.as_bytes()[i] == b';' {
            start = i + 1;
            continue;
        }
        let end = delimiter(s, i, range.end, b";")?;
        let colon = delimiter(s, i, end, b":")?;
        if colon == end {
            return None;
        }
        let mut name = unescape(strip_comments(&s[i..colon]).trim());
        if !name.starts_with("--") {
            name.make_ascii_lowercase()
        }
        if name.is_empty() || name.contains(['{', '}', ';', ':', '\n']) {
            return None;
        }
        let first = skip(s, colon + 1, end)?;
        let bang = delimiter(s, first, end, b"!")?;
        let important = bang < end
            && unescape(strip_comments(&s[bang + 1..end]).trim()).eq_ignore_ascii_case("important");
        let last = trim_end(s, first, if important { bang } else { end });
        let value = s[first..last].to_owned();
        let after = (end + 1).min(range.end);
        let valid = name.starts_with("--") || super::values::valid(&name, &value);
        out.push(Declaration {
            name,
            value,
            valid,
            important,
            order: *order,
            full: i..after,
            raw: first..last,
        });
        *order += 1;
        start = after;
    }
    Some(out)
}

impl Sheet {
    pub fn parse(s: &str, scope: &[String]) -> Self {
        let mut result = Self::default();
        if result.rules_in(s, 0..s.len(), scope, &mut 0).is_none() {
            result.errors.push("malformed-css-source".into());
        }
        result
    }

    fn rules_in(
        &mut self,
        s: &str,
        range: Range<usize>,
        scope: &[String],
        order: &mut usize,
    ) -> Option<()> {
        if scope.len() > 48 {
            return None;
        }
        let mut i = range.start;
        loop {
            i = skip(s, i, range.end)?;
            if i >= range.end {
                break;
            }
            let pos = delimiter(s, i, range.end, b"{;")?;
            if pos == range.end {
                return None;
            }
            let prelude = strip_comments(s[i..pos].trim());
            let prelude = prelude.trim();
            if s.as_bytes()[pos] == b';' {
                if prelude.starts_with('@') && !prelude.starts_with("@charset") {
                    let name = prelude.split_ascii_whitespace().next().unwrap_or("");
                    self.errors.push(format!("unsupported-at-rule:{name}"));
                }
                i = pos + 1;
                continue;
            }
            let end = delimiter(s, pos + 1, range.end, b"}")?;
            if end == range.end || prelude.is_empty() {
                return None;
            }
            if prelude.starts_with('@') {
                let name = prelude
                    .split([' ', '\n', '\t', '('])
                    .next()?
                    .to_ascii_lowercase();
                match name.as_str() {
                    "@font-face" | "@page" | "@counter-style" => {}
                    "@keyframes" | "@-webkit-keyframes" => self.keyframes = true,
                    "@media" | "@supports" | "@container" | "@scope" | "@layer" => {
                        // Keep layer provenance visible. Writes remain blocked
                        // until the complete layer order is known.
                        if name == "@layer" {
                            self.errors.insert(0, format!("unsupported-at-rule:{name}"))
                        }
                        let mut at = scope.to_vec();
                        at.push(prelude.to_owned());
                        self.rules_in(s, pos + 1..end, &at, order)?;
                    }
                    _ => self.errors.push(format!("unsupported-at-rule:{name}")),
                }
            } else {
                let mut selectors = Vec::new();
                for expression in list(prelude, b",") {
                    if let Some(selector) = Selector::parse(expression) {
                        selectors.push(selector)
                    } else {
                        self.errors
                            .push(format!("unsupported-selector:{expression}"))
                    }
                }
                let declarations = declarations(s, pos + 1..end, order)?;
                self.rules.push(Rule {
                    selectors,
                    at: scope.to_vec(),
                    full: i..end + 1,
                    body: pos + 1..end,
                    declarations,
                });
            }
            i = end + 1;
        }
        Some(())
    }
}
