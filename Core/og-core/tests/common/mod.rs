#![allow(dead_code)]
use og_core::{Args, Project, display, session::Session};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub file: PathBuf,
}
impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let file = root.join("日本語🎨.ogp");
        let mut args = Args::new("project create");
        args.set("root", display(&root));
        args.set("output", display(&file));
        Project::create(&args).unwrap();
        Self {
            _dir: dir,
            root,
            file,
        }
    }
    pub fn project(&self) -> Project {
        Project::open(&self.file).unwrap()
    }
    pub fn write(&self, path: &str, src: impl AsRef<[u8]>) {
        let dest = self.root.join(path);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(dest, src).unwrap()
    }
    pub fn text(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }
    pub fn setup(&self, body: &str, css: &str) {
        self.write("public/index.html",format!("<!doctype html>\n<html lang=\"ja\"><head><link rel=\"stylesheet\" href=\"index.css\"></head><body>{body}</body></html>"));
        self.write("public/index.css", css)
    }
    pub fn event(&self, session: &mut Session, kind: &str, value: Value) -> og_core::Result<Value> {
        let state = session.state();
        let mut request = json!({"op":kind,"window":state["window"],"revision":session.revision});
        if let Some(map) = value.as_object() {
            for (k, v) in map {
                request[k] = v.clone();
            }
        }
        session.dispatch(&request)
    }
    pub fn design() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let file = root.join("OpenGraphiteUI.ogp");
        let base = std::env::var_os("OG_SOURCE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
        copy(&base.join("AppUI"), &root);
        Fixture {
            _dir: dir,
            root,
            file,
        }
    }
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target)
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn command(name: &str, pairs: &[(&str, &str)]) -> Args {
    let mut args = Args::new(name);
    args.set("page-id", "home");
    for (k, v) in pairs {
        args.set(k, v.to_string())
    }
    args
}
pub const BODY: &str = r#"<main data-og-id="content" data-og-internal-id="root"><h1 id="title" data-og-id="headline" data-og-internal-id="heading">こんにちは😀</h1><p data-og-id="caption" data-og-internal-id="sub">説明</p></main>"#;
