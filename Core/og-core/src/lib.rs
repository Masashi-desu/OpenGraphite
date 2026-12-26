//! Single implementation shared by the command line and both native shells.
//! File offsets are UTF-8 byte positions. DOM positions cross the wire in UTF-16.
use og_storage::{Change, Workspace};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use url::Url;
mod adopt;
mod args;
mod build;
mod canvas;
mod components;
mod css;
mod duplicate;
mod editor;
pub mod fonts;
mod graph;
mod html;
mod i18n;
mod icon;
mod ink;
mod json_source;
mod links;
mod locale;
pub mod preview;
mod product;
mod project;
pub mod session;
mod vocabulary;

pub use args::Args;
pub use project::{Card, Project, current_path, render_page};
pub const SCHEMA: &str = "0.1";
pub const CONTRACT_SOURCE: &str = include_str!("../../../OpenGraphite.contract.json");
pub const CSS_LIBRARY: &str = include_str!("../../../CSS/OpenGraphite.css");
pub static CONTRACT: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(CONTRACT_SOURCE).unwrap());

#[derive(Debug)]
pub struct Failure {
    pub message: String,
    pub code: i32,
    pub result: Option<Value>,
}
impl Failure {
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 2,
            result: None,
        }
    }
    pub fn diagnostic(d: Value) -> Self {
        Self {
            message: d["message"].as_str().unwrap_or_default().to_owned(),
            code: 1,
            result: Some(json!({"schemaVersion":SCHEMA,"diagnostics":[d]})),
        }
    }
    pub fn response(result: Value) -> Self {
        Self {
            message: text(&result["diagnostics"][0], "message").into(),
            code: 1,
            result: Some(result),
        }
    }
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}
impl std::error::Error for Failure {}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            code: 1,
            result: None,
        }
    }
}
impl From<&str> for Failure {
    fn from(s: &str) -> Self {
        s.to_owned().into()
    }
}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        e.to_string().into()
    }
}
impl From<serde_json::Error> for Failure {
    fn from(e: serde_json::Error) -> Self {
        e.to_string().into()
    }
}
pub type Result<T> = std::result::Result<T, Failure>;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
pub fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn diagnostic(
    severity: &str,
    code: &str,
    msg: impl Into<String>,
    path: impl AsRef<Path>,
    node: Option<&str>,
) -> Value {
    let mut d =
        json!({"severity":severity,"code":code,"message":msg.into(),"path":display(path.as_ref())});
    if let Some(id) = node {
        d["nodeID"] = json!(id);
    }
    d
}
fn error(code: &str, msg: impl Into<String>, path: impl AsRef<Path>, node: Option<&str>) -> Value {
    diagnostic("error", code, msg, path, node)
}
fn warning(
    code: &str,
    msg: impl Into<String>,
    path: impl AsRef<Path>,
    node: Option<&str>,
) -> Value {
    diagnostic("warning", code, msg, path, node)
}
fn failed(d: &[Value]) -> bool {
    d.iter().any(|v| v["severity"] == "error")
}
pub fn display(path: &Path) -> String {
    let s = path.to_string_lossy();
    #[cfg(windows)]
    if let Some(p) = s.strip_prefix(r"\\?\") {
        return if let Some(share) = p.strip_prefix(r"UNC\") {
            format!(r"\\{share}")
        } else {
            p.into()
        };
    }
    s.into_owned()
}
pub fn as_uri(path: &Path) -> String {
    Url::from_file_path(display(path)).map_or_else(|_| display(path), String::from)
}
/// URL paths and canonical project roots must use the same prefix when
/// comparing assets or computing relative links. The URL crate produces
/// ordinary drive/UNC paths. Windows canonicalizes to extended paths.
fn file_path(url: &Url) -> std::result::Result<PathBuf, ()> {
    if url.scheme() != "file" {
        return Err(());
    }
    let path = url.to_file_path()?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(());
        };
        let path = path.to_str().ok_or(())?;
        match prefix.kind() {
            Prefix::Disk(_) => Ok(PathBuf::from(format!(r"\\?\{path}"))),
            Prefix::UNC(_, _) => Ok(PathBuf::from(format!(r"\\?\UNC\{}", &path[2..]))),
            _ => Err(()),
        }
    }
    #[cfg(not(windows))]
    Ok(path)
}
/// Serialize links from file paths using the same URL representation as the
/// preview server. A literal #, ? or % in the name belongs to the path. Only
/// the original reference can contribute a query or fragment.
fn relative_url(dir: &Path, target: &Path, original: &str) -> Result<String> {
    let (name, suffix) = original.split_at(original.find(['?', '#']).unwrap_or(original.len()));
    let base = Url::from_directory_path(display(dir)).map_err(|_| "URL の基準位置が不正です。")?;
    let file = if name.ends_with('/') {
        Url::from_directory_path(display(target))
    } else {
        Url::from_file_path(display(target))
    }
    .map_err(|_| "URL の参照先が不正です。")?;
    let mut link = base
        .make_relative(&file)
        .ok_or("相対 URL を作成できません。")?;
    if link.is_empty() || link.split('/').next().is_some_and(|s| s.contains(':')) {
        link.insert_str(0, "./");
    }
    link.push_str(suffix);
    Ok(link)
}

/// Project metadata and reports store paths, with no URL escaping.
pub fn relative(base_dir: &Path, path: &Path) -> String {
    let (base, target) = (
        base_dir.components().collect::<Vec<_>>(),
        path.components().collect::<Vec<_>>(),
    );
    let joined = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    if joined == 0 && path.is_absolute() {
        return display(path);
    }
    let mut parts = vec!["..".to_string(); base.len() - joined];
    parts.extend(
        target[joined..]
            .iter()
            .map(|p| p.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

fn stable(input: &str) -> String {
    let mut n = input.bytes().fold(14695981039346656037u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1099511628211)
    });
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.into_iter().rev().collect()
}
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn attr(s: &str) -> String {
    escape(s).replace('"', "&quot;")
}
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

pub struct Output {
    pub data: Value,
    pub changes: Vec<Change>,
}

/// Execute a single CLI request. The interactive application pins a Project and
/// uses Project::execute to retain its expected file versions between calls.
pub fn run(args: &Args) -> Result<Output> {
    let data = match args.command.as_str() {
        "contract get" => CONTRACT.clone(),
        "project create" => Project::create(args)?.inspect()?,
        "project current" => Project::open(&project::current_path()?)?.inspect()?,
        _ => {
            let path = args
                .project
                .as_deref()
                .ok_or_else(|| Failure::usage(".ogp path or current が必要です。"))?;
            let path = if path == "current" {
                project::current_path()?
            } else {
                PathBuf::from(path)
            };
            let mut project = Project::open(&path)?;
            return project.execute(args);
        }
    };
    Ok(Output {
        data,
        changes: Vec::new(),
    })
}

impl Project {
    pub fn execute(&mut self, args: &Args) -> Result<Output> {
        let mut next = self.clone();
        next.reads.get_mut().clear();
        let data = next.stage_request(args)?;
        let changes = next.save()?;
        *self = next;
        Ok(Output { data, changes })
    }
    pub(crate) fn stage_request(&mut self, args: &Args) -> Result<Value> {
        let data = match args.command.as_str() {
            "project inspect" => self.inspect()?,
            "annotation list" | "annotation get" => self.annotations(args)?,
            "validate" => self.validate()?,
            "build" => self.build(Path::new(args.need("output")?), args.flag("product-ui"))?,
            "page graph" | "node get" | "node query" => self.query(args)?,
            c if c.starts_with("project ") => self.resource(args)?,
            c if c.starts_with("node ") => self.edit(args)?,
            c if c.starts_with("i18n ")
                || c.starts_with("design-token ")
                || c.starts_with("locale-typography ")
                || c == "text variant set" =>
            {
                self.language(args)?
            }
            _ => return Err(Failure::usage(format!("Unknown command: {}", args.command))),
        };
        if failed(array(&data["diagnostics"])) {
            return Err(Failure::response(data));
        }
        Ok(data)
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    /// 論理名（日本語）: ローカル URL とファイル参照の一致
    /// 概要: URL から復元したパスも正規化した作業領域内で照合できる。
    #[test]
    fn file_urls_and_canonical_paths_have_same_root() {
        // コンディション：URL で符号化される文字と未作成のパスを含む（Given）
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let path = root.join("public/題名 🖋 100% #1.html");
        let url = Url::parse(&as_uri(&path)).unwrap();
        // 検証内容：ファイルを作らずに HTML のリンク先を解決する（When）
        let file = file_path(&url).unwrap();
        let other = html::resolve_url(&root, &url, "../CSS/base.css?v=1#link").unwrap();
        // 期待値：冗長な接頭辞差でローカル参照を失わず、別の共有先には進まない（Then）
        assert_eq!(path, file);
        assert_eq!(file_path(&other).unwrap(), root.join("CSS/base.css"));
        assert_eq!(
            relative(file.parent().unwrap(), &root.join("CSS/base.css")),
            "../CSS/base.css"
        );
        assert!(html::resolve_url(&root, &url, "file://other-host/share/x.html").is_none());
    }
}
