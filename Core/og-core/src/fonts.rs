//! The picker requests a family, never an arbitrary URL. Remote CSS is reduced
//! to a validated set of @font-face declarations before joining the edit.
use super::*;
use crate::html::{Document, patched};
use regex::Regex;

pub fn google_font_url(family: &str) -> Result<String> {
    if family.trim() != family
        || family.is_empty()
        || family.len() > 90
        || family
            .bytes()
            .any(|b| !b.is_ascii_alphanumeric() && !matches!(b, b' ' | b'-'))
    {
        return Err("書体名には英数字、空白、ハイフンが使えます。".into());
    }
    Ok(format!(
        "https://fonts.googleapis.com/css2?family={}&display=swap",
        family.replace(' ', "+")
    ))
}
pub fn remote_font(url: &str) -> bool {
    static FONT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^https://fonts\.gstatic\.com/s/[a-zA-Z0-9_-]+/v[0-9]+/[a-zA-Z0-9_-]+\.woff2$")
            .unwrap()
    });
    FONT.is_match(url)
}
pub fn definitions(family: &str, source: &str) -> Result<String> {
    google_font_url(family)?;
    if source.len() > 2_097_152 {
        return Err("書体定義が大きすぎます。".into());
    }
    static COMMENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").unwrap());
    static FACE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^@font-face\s*\{([^{}]*)\}").unwrap());
    static FONT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^url\(([^()"'\s]+)\)\s*format\(['"]woff2['"]\)$"#).unwrap());
    let plain = COMMENTS.replace_all(source, "");
    let mut rest = plain.trim();
    let mut output = String::new();
    let invalid = "書体定義が未対応の形式です。ファイルは変更されていません。";
    if rest.is_empty() {
        return Err(invalid.into());
    }
    while !rest.is_empty() {
        let caps = FACE.captures(rest).ok_or(invalid)?;
        let mut seen = HashSet::new();
        let mut rules = Vec::new();
        for raw in caps[1].split(';') {
            if raw.trim().is_empty() {
                continue;
            }
            let (name, value) = raw.split_once(':').ok_or(invalid)?;
            let name = name.trim();
            let value = value.trim();
            if value.is_empty() || !seen.insert(name) {
                return Err(invalid.into());
            }
            let ok = match name {
                "font-family" => {
                    value == format!("'{family}'")
                        || value == format!("\"{family}\"")
                        || value == family
                }
                "font-style" => matches!(value, "normal" | "italic" | "oblique"),
                "font-weight" => value
                    .split_ascii_whitespace()
                    .all(|s| s.parse::<u16>().is_ok_and(|n| (1..=1000).contains(&n))),
                "font-stretch" => value
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'%' | b' ' | b'.')),
                "font-display" => {
                    matches!(value, "auto" | "block" | "swap" | "fallback" | "optional")
                }
                "unicode-range" => value.bytes().all(|b| {
                    b.is_ascii_hexdigit()
                        || matches!(b, b'U' | b'u' | b'+' | b'-' | b'?' | b',' | b' ')
                }),
                "src" => FONT.captures(value).is_some_and(|c| remote_font(&c[1])),
                _ => false,
            };
            if !ok {
                return Err(invalid.into());
            }
            rules.push(format!("{name}:{value}"));
        }
        if !seen.contains("font-family") || !seen.contains("src") {
            return Err(invalid.into());
        }
        output.push_str(&format!("@font-face{{{}}}\n", rules.join(";")));
        rest = rest[caps[0].len()..].trim_start();
    }
    Ok(output)
}

impl Project {
    fn font_source(&self, family: &str) -> Result<(PathBuf, bool)> {
        google_font_url(family)?;
        let fonts = self.public.join("assets/fonts");
        let name = format!("og-{}.css", family.to_ascii_lowercase().replace(' ', "-"));
        let dest = self.resolve(&fonts.join(name))?;
        let catalog = self.resolve(&fonts.join("google-fonts.css"))?;
        if !catalog.starts_with(&self.public) || !dest.starts_with(&self.public) {
            return Err("書体のパスが公開フォルダの外です。".into());
        }
        if let Some(bytes) = self.read(&dest)? {
            let existing =
                std::str::from_utf8(&bytes).map_err(|_| "書体定義は UTF-8 で保存してください。")?;
            definitions(family, existing)?;
            return Ok((dest, true));
        }
        if let Some(bytes) = self.read(&catalog)?
            && let Ok(css) = std::str::from_utf8(&bytes)
        {
            let matcher = Regex::new(&format!(
                r#"font-family\s*:\s*['"]{}['"]\s*;"#,
                regex::escape(family)
            ))
            .unwrap();
            if matcher.is_match(css) {
                return Ok((catalog, true));
            }
        }
        Ok((dest, false))
    }
    /// Resolve local definitions before an explicit user-requested download.
    pub fn has_font(&self, family: &str) -> Result<bool> {
        Ok(self.font_source(family)?.1)
    }
    pub(crate) fn link_font(&mut self, request: &Value) -> Result<Value> {
        let family = text(request, "family");
        let card = self.by_key(text(request, "card"))?;
        let path = card.path(self)?;
        let (dest, exists) = self.font_source(family)?;
        if !exists {
            let content = definitions(family, text(request, "source"))?;
            self.stage(&dest, Some(content.into_bytes()))?;
        }
        let src = self.source(&path)?;
        let doc = Document::parse(&src, &path);
        if !doc.elements.iter().any(|e| {
            e.tag == "link"
                && e.val("rel").eq_ignore_ascii_case("stylesheet")
                && doc
                    .local(&self.public, e.val("href"))
                    .and_then(|p| self.resolve(&p).ok())
                    .as_ref()
                    == Some(&dest)
        }) {
            let head = doc
                .elements
                .iter()
                .find(|e| e.tag == "head")
                .ok_or("書体の定義を置く head 要素がありません。")?;
            let href = attr(&doc.local_href(&self.public, &dest)?);
            let link = format!("<link rel=\"stylesheet\" href=\"{href}\">");
            let patch = html::placed(&doc, head, "append", head.close.start, &link);
            let markup = patched(&src, vec![patch])?;
            self.stage(&path, Some(markup.into_bytes()))?;
        }
        Ok(json!({"family":family,"path":relative(&self.root,&dest)}))
    }
}
