use super::*;
use crate::links::{css_references, srcset_urls};
use regex::Regex;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Inputs {
    pub files: BTreeMap<String, Asset>,
    pub paths: HashSet<PathBuf>,
    pub stamp: BTreeMap<String, String>,
    pub media: BTreeSet<String>,
    pub diagnostics: BTreeSet<String>,
    pub assets: BTreeMap<PathBuf, Option<(u64, std::time::SystemTime)>>,
    queue: VecDeque<PathBuf>,
    web_fonts: bool,
}

pub(super) fn mime(path: &Path) -> Option<&'static str> {
    Some(
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "html" | "htm" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" | "mjs" => "text/javascript; charset=utf-8",
            "json" => "application/json; charset=utf-8",
            "png" => "image/png",
            "ico" => "image/x-icon",
            "jpg" | "jpeg" => "image/jpeg",
            "jfif" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "avif" => "image/avif",
            "svg" => "image/svg+xml",
            "mp4" | "m4v" => "video/mp4",
            "mp3" => "audio/mpeg",
            "webm" => "video/webm",
            "ogg" => "audio/ogg",
            "wav" => "audio/wav",
            "m4a" => "audio/mp4",
            "vtt" => "text/vtt",
            "woff2" => "font/woff2",
            "woff" => "font/woff",
            "ttf" => "font/ttf",
            "otf" => "font/otf",
            "wasm" => "application/wasm",
            _ => return None,
        },
    )
}

pub(super) fn url_path(p: &Project, file: &Path) -> Result<String> {
    let base =
        Url::from_directory_path(display(&p.root)).map_err(|_| "project URL が不正です。")?;
    let url = Url::from_file_path(display(file)).map_err(|_| "URL が不正です。")?;
    url.as_str()
        .strip_prefix(base.as_str())
        .map(str::to_string)
        .ok_or_else(|| "許可されたフォルダの外です。".into())
}
impl Inputs {
    fn enqueue(&mut self, p: &Project, base: &Url, href: &str) {
        let href = href.trim();
        if href.is_empty()
            || href.starts_with(['#', '?'])
            || href.starts_with("data:")
            || href.starts_with("blob:")
        {
            return;
        }
        if fonts::remote_font(href) {
            if !self.web_fonts {
                self.diagnostics
                    .insert("外部フォントの読み込みはオフです。代替書体で表示します。".into());
            }
            return;
        }
        let file = html::resolve_url(&p.public, base, href);
        if let Some(url) = file
            && url.scheme() == "file"
            && let Ok(file) = file_path(&url)
        {
            self.queue.push_back(file);
        } else {
            self.diagnostics.insert(format!(
                "外部資源を読み込めません。 {}",
                href.chars().take(160).collect::<String>()
            ));
        }
    }
    fn styles(&mut self, p: &Project, base: &Url, source: &str) {
        if let Some(references) = css_references(source) {
            for r in references {
                if r.import && r.location.is_empty() {
                    self.diagnostics.insert("CSS の @import が空です。".into());
                    continue;
                }
                self.enqueue(p, base, &r.location);
            }
        }
        if source.contains("@media") {
            for rule in css::syntax::Sheet::parse(source, &[]).rules {
                for query in rule.at {
                    if let Some(condition) = query.strip_prefix("@media") {
                        self.media.insert(condition.trim().to_string());
                    }
                }
            }
        }
    }
    fn dependencies(&mut self, p: &Project, path: &Path, source: &str, mime: &str) -> Result<()> {
        let url = Url::parse(&as_uri(path)).map_err(|_| "リソースの URL が不正です。")?;
        if mime.starts_with("text/html") {
            let doc = Document::parse(source, path);
            let base = doc.base(&p.public)?;
            for el in &doc.elements {
                if el.tag == "link"
                    && matches!(
                        el.val("rel"),
                        "stylesheet"
                            | "opengraphite-components"
                            | "icon"
                            | "preload"
                            | "modulepreload"
                    )
                {
                    self.enqueue(p, &base, el.val("href"));
                    if el.has("media") {
                        self.media.insert(el.val("media").to_owned());
                    }
                }
                if el.tag == "style" {
                    self.styles(p, &base, &source[el.inner()])
                }
                if el.has("style") {
                    self.styles(p, &base, el.val("style"))
                }
                for key in ["src", "poster", "xlink:href"] {
                    self.enqueue(p, &base, el.val(key))
                }
                if el.tag == "image" {
                    self.enqueue(p, &base, el.val("href"))
                }
                for key in ["srcset", "imagesrcset"] {
                    let sources = el.val(key);
                    for range in srcset_urls(sources) {
                        self.enqueue(p, &base, &sources[range])
                    }
                }
            }
        } else if mime.starts_with("text/css") {
            self.styles(p, &url, source)
        } else if mime.starts_with("text/javascript") {
            static PATH: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r#"(?:\bfrom\s*|\bimport\s*\(?\s*|\bfetch\s*\(\s*)["']([^"']+)["']"#)
                    .unwrap()
            });
            for caps in PATH.captures_iter(source) {
                self.enqueue(p, &url, &caps[1])
            }
        }
        Ok(())
    }
}

pub(super) fn collect(p: &Project, page: &Path, doc: &Document, options: &Value) -> Result<Inputs> {
    let mut input = Inputs {
        web_fonts: options["webFonts"] == true,
        ..Inputs::default()
    };
    input.queue.extend([page.to_owned(), p.library.clone()]);
    let companion = page.with_extension("css");
    if p.read(&companion)?.is_some() {
        input.queue.push_back(companion)
    } else {
        input.paths.insert(companion);
    }
    for locale in p.preview_locales(page, doc, options) {
        if p.read(&locale)?.is_some() {
            input.queue.push_back(locale);
        } else {
            input.paths.insert(locale);
        }
    }
    let mut total = 0;
    while let Some(path) = input.queue.pop_front() {
        if input.paths.len() > 4096 || total > 64 * 1024 * 1024 {
            return Err("プレビューの依存ファイルが多すぎます。".into());
        }
        let Ok(file) = p.resolve(&path) else {
            input
                .diagnostics
                .insert("プロジェクト外の参照があります。".into());
            continue;
        };
        // Only the library and explicitly referenced public assets are readable.
        if file != p.library && !file.starts_with(&p.public) {
            input
                .diagnostics
                .insert("公開範囲外の資源があります。".into());
            continue;
        }
        let name = relative(&p.root, &file);
        if name.split('/').any(|s| s.starts_with('.')) || !input.paths.insert(file.clone()) {
            continue;
        }
        let Some(mime) = mime(&file) else {
            input
                .diagnostics
                .insert(format!("未対応の資源です。 {name}"));
            continue;
        };
        if mime.starts_with("text/") || mime.starts_with("application/json") {
            let Some(bytes) = p.read(&file)? else {
                input.diagnostics.insert(format!("見つかりません。 {name}"));
                continue;
            };
            total += bytes.len();
            if let Ok(source) = std::str::from_utf8(&bytes) {
                input.dependencies(p, &file, source, mime)?
            }
            input.stamp.insert(name.clone(), digest(&bytes));
            input.files.insert(name, Asset::Text(Arc::from(bytes)));
        } else if let Ok(meta) = fs::metadata(&file)
            && meta.is_file()
        {
            let size = meta.len();
            let modified = meta.modified()?;
            input.assets.insert(file.clone(), Some((size, modified)));
            input
                .stamp
                .insert(name.clone(), format!("{size} {modified:?}"));
            input.files.insert(
                name,
                Asset::Media {
                    path: file,
                    size,
                    modified,
                },
            );
        } else {
            input.assets.insert(file, None);
            input.diagnostics.insert(format!("見つかりません。 {name}"));
        }
    }
    Ok(input)
}
