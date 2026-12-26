//! Build the signed client from the same three pages the editor opens. Bindings
//! live with the privileged code. No script supplied by the project is copied.
use super::*;
use crate::html::Document;
use og_storage::digest;
use std::sync::Arc;

type Files = BTreeMap<PathBuf, Arc<Vec<u8>>>;
const BINDINGS: &str = include_str!("../../../Client/bindings.json");

fn asset(path: &Path) -> bool {
    path.extension().is_some_and(|s| {
        matches!(
            s.to_str(),
            Some(
                "css"
                    | "svg"
                    | "jpg"
                    | "jpeg"
                    | "png"
                    | "webp"
                    | "avif"
                    | "gif"
                    | "woff"
                    | "woff2"
                    | "json"
            )
        )
    })
}

fn require_resource(
    root: &Path,
    files: &Files,
    base: &Url,
    value: &str,
    stylesheet: bool,
) -> Result<()> {
    if !stylesheet
        && (value.starts_with('#')
            || value.starts_with("data:image/")
            || value.starts_with("data:font/"))
    {
        return Ok(());
    }
    if value.starts_with('/') || Url::parse(value).is_ok() {
        return Err(format!("製品 UI に外部参照があります。 {value}").into());
    }
    let path = html::resolve_url(root, base, value)
        .and_then(|url| file_path(&url).ok())
        .ok_or_else(|| format!("製品 UI の参照先が不正です。 {value}"))?;
    if !asset(&path)
        || !path.strip_prefix(root).is_ok_and(|p| files.contains_key(p))
        || (stylesheet && !path.extension().is_some_and(|s| s == "css"))
    {
        return Err(format!("製品 UI の依存資源が見つかりません。 {value}").into());
    }
    Ok(())
}

fn check_css(root: &Path, files: &Files, base: &Url, source: &str) -> Result<()> {
    for url in links::css_references(source).ok_or("製品 UI の CSS 参照先を確認できません。")?
    {
        require_resource(root, files, base, &url.location, url.import)?
    }
    Ok(())
}

fn check_page(doc: &Document, bindings: &Value, root: &Path, files: &Files) -> Result<()> {
    let base = doc.base(root)?;
    let mut ids = BTreeMap::new();
    let mut mains = doc.elements.iter().filter(|e| e.tag == "main");
    let main = mains.next().ok_or("main 要素がありません。")?;
    if mains.next().is_some() {
        return Err("各画面に main 要素が複数あります。".into());
    }
    for el in &doc.elements {
        if matches!(
            el.tag.as_str(),
            "script"
                | "base"
                | "object"
                | "embed"
                | "iframe"
                | "og-instance"
                | "audio"
                | "video"
                | "style"
        ) || el.has("http-equiv")
            || el.attrs.iter().any(|a| {
                a.name.starts_with("on")
                    || matches!(
                        a.name.as_str(),
                        "formaction" | "action" | "srcset" | "srcdoc" | "xlink:href"
                    )
            })
        {
            return Err(format!("製品 UI で使用できない要素または属性です。 <{}>", el.tag).into());
        }
        if el.has("id") && (el.val("id").is_empty() || ids.insert(el.val("id"), el).is_some()) {
            return Err(format!("UI の id が空か重複しています。 #{}", el.val("id")).into());
        }
        for key in ["src", "href"] {
            if !el.has(key) {
                continue;
            }
            require_resource(
                root,
                files,
                &base,
                el.val(key),
                el.tag == "link" && el.val("rel") == "stylesheet",
            )?;
        }
        if el.has("style") {
            check_css(root, files, &base, el.val("style"))?
        }
        if (matches!(el.tag.as_str(), "input" | "button" | "select") || el.val("role") == "button")
            && el.val("aria-label").trim().is_empty()
            && el.val("aria-labelledby").trim().is_empty()
            && (el.tag != "button"
                || doc.raw[el.inner()].trim().is_empty()
                || el.children.iter().all(|&i| doc.elements[i].tag == "svg")
                    && !el.children.is_empty())
        {
            return Err(format!(
                "アクセシブルな名前が必要です。 <{} id=\"{}\">",
                el.tag,
                el.val("id")
            )
            .into());
        }
    }
    for el in &doc.elements {
        for label in el.val("aria-labelledby").split_ascii_whitespace() {
            if !ids.contains_key(label) {
                return Err(format!("ラベルの参照先が見つかりません。 #{label}").into());
            }
        }
    }
    for (id, tag) in bindings
        .as_object()
        .ok_or("bindings.json の形式が不正です。")?
    {
        if !ids.get(id.as_str()).is_some_and(|e| {
            main.range().contains(&e.open.start)
                && tag == &e.tag
                && (id != "engine-picker"
                    || (e.val("role") == "button" && e.val("tabindex") == "0"))
        }) {
            return Err(format!(
                "製品 UI の必須要素と一致しません。 <{} id=\"{id}\">",
                tag.as_str().unwrap_or_default()
            )
            .into());
        }
    }
    Ok(())
}

/// Resolve the choices exposed by the design itself. A partially translated
/// build must never replace an already running language switcher.
fn locale_catalog(doc: &Document, files: &Files) -> Result<String> {
    let mut catalogs = BTreeMap::new();
    for (i, option) in doc.elements.iter().enumerate() {
        if option.tag != "option"
            || !doc
                .ancestors(i)
                .any(|ix| doc.elements[ix].val("id") == "language")
        {
            continue;
        }
        let lang = option.val("value");
        if lang.is_empty()
            || !lang.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || catalogs.contains_key(lang)
        {
            return Err(format!("言語コードが不正または重複しています。{lang}").into());
        }
        let name = format!("locales/{lang}.json");
        let bytes = files
            .get(Path::new(&name))
            .ok_or_else(|| format!("画面の辞書がありません。{name}"))?;
        let values: BTreeMap<String, String> = serde_json::from_slice(bytes)
            .map_err(|_| format!("画面の辞書には文字列を指定してください。{name}"))?;
        catalogs.insert(lang, values);
    }
    let base = catalogs
        .get("ja")
        .filter(|values| !values.is_empty())
        .ok_or("日本語の画面辞書がありません。")?;
    for (lang, values) in &catalogs {
        if let Some(key) = base
            .keys()
            .find(|k| !values.contains_key(*k))
            .or_else(|| values.keys().find(|k| !base.contains_key(*k)))
        {
            return Err(format!("画面の辞書の項目が一致しません。{lang} / {key}").into());
        }
    }
    // A plain JSON data block cannot execute. Escape every '<' to keep a
    // translation containing a literal closing script tag inside the block.
    Ok(serde_json::to_string(&catalogs)?.replace('<', r"\u003c"))
}

impl Project {
    pub(super) fn product(&self, files: &mut Files) -> Result<()> {
        let bindings: Value = serde_json::from_str(BINDINGS)?;
        let mut ids = HashSet::new();
        let mut css = Vec::new();
        let mut body = String::new();
        let mut labels = String::new();
        for page in ["welcome.html", "editor.html", "settings.html"] {
            let src = files
                .get(Path::new(page))
                .ok_or_else(|| format!("必須ページがありません。 {page}"))?;
            let src = std::str::from_utf8(src).map_err(|_| "HTML は UTF-8 で保存してください。")?;
            let doc = Document::parse(src, &self.public.join(page));
            check_page(&doc, &bindings[page], &self.public, files)
                .map_err(|e| format!("{page} {}", e.message))?;
            if page == "settings.html" {
                labels = locale_catalog(&doc, files)?;
            }
            let main = doc
                .elements
                .iter()
                .find(|e| e.tag == "main")
                .ok_or("main 要素がありません。")?;
            for el in &doc.elements {
                if el.has("id") && !ids.insert(el.val("id").to_owned()) {
                    return Err(format!("画面間で id が重複しています。 #{}", el.val("id")).into());
                }
                if el.tag == "link"
                    && el.val("rel") == "stylesheet"
                    && el.open.start < main.open.start
                {
                    let stylesheet = (el.val("href").to_owned(), el.val("media").trim().to_owned());
                    if !css.contains(&stylesheet) {
                        css.push(stylesheet);
                    }
                }
            }
            body.push_str(&src[main.open.start..main.open.end - 1]);
            if page != "welcome.html" {
                body.push_str(" hidden")
            }
            body.push_str(&src[main.open.end - 1..main.close.end]);
            body.push('\n');
        }
        let mut shell = String::from(
            r#"<!doctype html>
<html lang="ja"><head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>OpenGraphite</title>
"#,
        );
        for (href, media) in css {
            shell.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{}\"",
                attr(&href)
            ));
            if !media.is_empty() {
                shell.push_str(&format!(" media=\"{}\"", attr(&media)));
            }
            shell.push_str(">\n");
        }
        shell.push_str(&format!(
            "<script type=\"application/json\">{labels}</script>\n"
        ));
        shell.push_str("<script defer src=\"shell.js\"></script>\n</head><body>\n");
        shell.push_str(&body);
        shell.push_str("</body></html>\n");
        files.retain(|p, _| asset(p));
        for (path, bytes) in files
            .iter()
            .filter(|(p, _)| p.extension().is_some_and(|e| e == "css"))
        {
            let url = Url::parse(&as_uri(&self.public.join(path)))
                .map_err(|_| "CSS の場所を解決できません。")?;
            let source =
                std::str::from_utf8(bytes).map_err(|_| "CSS は UTF-8 で保存してください。")?;
            css::check_stylesheet(source)?;
            check_css(&self.public, files, &url, source)
                .map_err(|e| format!("{} {}", display(path), e.message))?;
        }
        files.insert("index.html".into(), Arc::new(shell.into_bytes()));
        let mut inputs = BTreeMap::new();
        for path in self
            .cards()
            .into_iter()
            .map(|c| c.path(self))
            .chain([Ok(self.file.clone()), Ok(self.library.clone())])
        {
            let path = path?;
            inputs.insert(
                relative(&self.root, &path),
                digest(&self.read(&path)?.ok_or("UI の参照資源が不足しています。")?),
            );
        }
        let mut outputs = BTreeMap::new();
        for (path, bytes) in files.iter() {
            if path != Path::new("index.html")
                && path != Path::new(self.library.file_name().unwrap())
            {
                inputs.insert(relative(&self.root, &self.public.join(path)), digest(bytes));
            }
            outputs.insert(display(path).replace('\\', "/"), digest(bytes));
        }
        let manifest = json!({"schemaVersion":1,"bindings":digest(BINDINGS.as_bytes()),"sources":inputs,"files":outputs});
        files.insert(
            "ui-manifest.json".into(),
            Arc::new(serde_json::to_vec_pretty(&manifest)?),
        );
        Ok(())
    }
}
