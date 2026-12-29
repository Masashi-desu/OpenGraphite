use super::*;
use og_storage::{absolute, read_optional};
use std::{cell::RefCell, sync::Arc};

/// Paths shown in an .ogp are always relative to their explicit resource root.
/// Trusted commands use the canonical resolved paths exclusively.
#[derive(Clone)]
pub struct Project {
    pub file: PathBuf,
    pub root: PathBuf,
    pub public: PathBuf,
    pub library: PathBuf,
    pub manifest: Value,
    pub(super) workspace: Workspace,
    manifest_bytes: Arc<Vec<u8>>,
    cache: RefCell<BTreeMap<PathBuf, Option<Arc<Vec<u8>>>>>,
    untracked: RefCell<HashSet<PathBuf>>,
    pub(super) reads: RefCell<HashSet<PathBuf>>,
    pending: BTreeMap<PathBuf, Option<Vec<u8>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub component: bool,
    pub group: usize,
    pub index: usize,
}

impl Card {
    pub fn keys(self) -> (&'static str, &'static str) {
        keys(self.component)
    }
    pub fn data(self, p: &Project) -> &Value {
        let (groups, items) = self.keys();
        &p.manifest[groups][self.group][items][self.index]
    }
    pub fn data_mut(self, p: &mut Project) -> &mut Value {
        let (groups, items) = self.keys();
        &mut p.manifest[groups][self.group][items][self.index]
    }
    pub fn group_data(self, p: &Project) -> &Value {
        &p.manifest[self.keys().0][self.group]
    }
    pub fn path(self, p: &Project) -> Result<PathBuf> {
        p.html_path(text(self.data(p), "path"))
    }
    pub fn reference(self, p: &Project, node: Option<&str>) -> String {
        let kind = match (self.component, node.is_some()) {
            (true, true) => "component-node",
            (true, false) => "component",
            (false, true) => "node",
            (false, false) => "page",
        };
        let base = format!(
            "ogref:{kind}:{}:{}",
            text(self.group_data(p), "internalID"),
            text(self.data(p), "internalID")
        );
        if let Some(id) = node {
            format!("{base}:{id}")
        } else {
            base
        }
    }
    fn summary(self, p: &Project) -> Result<Value> {
        let item = self.data(p);
        let group = self.group_data(p);
        let mut summary = json!({"id":item["id"],"internalID":item["internalID"],"segment":self.keys().1,
            "pageIndex":self.index,"path":item["path"],"htmlURL":display(&self.path(p)?),
            "referenceID": self.reference(p,None), "canvas":item["canvas"],
            "isCanvasHidden":item["isCanvasHidden"]==true});
        let prefix = if self.component {
            "collection"
        } else {
            "chapter"
        };
        summary[format!("{prefix}ID")] = group["id"].clone();
        summary[format!("{prefix}InternalID")] = group["internalID"].clone();
        summary[format!("{prefix}Index")] = json!(self.group);
        if item["title"].is_string() {
            summary["title"] = item["title"].clone()
        }
        Ok(summary)
    }
}
pub fn keys(component: bool) -> (&'static str, &'static str) {
    if component {
        ("collections", "components")
    } else {
        ("chapters", "pages")
    }
}

// IDs are allocated exactly once, when a placement is created. Reading a
// project must never invent a different identity or silently retarget an ogref.
fn main_group(component: bool) -> Value {
    let (_, items) = keys(component);
    let id = if component {
        "components".into()
    } else {
        stable("chapter|0|main|Main")
    };
    json!({"id":"main","internalID":id,"title":"Main",items:[]})
}
fn placement(
    component: bool,
    group: usize,
    index: usize,
    id: &str,
    path: &str,
    canvas: Value,
) -> Value {
    let kind = if component { "component" } else { "page" };
    let internal = stable(&format!("{kind}|{group}|{index}|{id}||{path}"));
    json!({"id":id,"internalID":internal,"path":path,"canvas":canvas})
}
fn check_manifest(manifest: &Value) -> Result<()> {
    for key in ["name", "version", "htmlRoot", "cssLibrary"] {
        if text(manifest, key).trim().is_empty() {
            return Err(format!("プロジェクトの {key} が空か不正です。").into());
        }
    }
    if manifest
        .get("repositoryRoot")
        .is_some_and(|v| !v.is_string())
    {
        return Err("repositoryRoot が不正です。".into());
    }
    if array(&manifest["chapters"]).is_empty() && array(&manifest["collections"]).is_empty() {
        return Err(".ogp に chapters または collections がありません。".into());
    }
    let mut seen = HashSet::new();
    let mut ids = HashSet::new();
    let mut identity = |item: &Value, location: &str| -> Result<()> {
        let key = text(item, "internalID");
        if key.is_empty()
            || key
                .bytes()
                .any(|b| !b.is_ascii_alphanumeric() && !matches!(b, b'-' | b'_'))
        {
            return Err(format!("{location} の internalID が空か不正です。").into());
        }
        if !seen.insert(key.to_owned()) {
            return Err(format!("{location} の internalID が重複しています。{key}").into());
        }
        Ok(())
    };
    for (groups, cards) in [keys(false), keys(true)] {
        let Some(values) = manifest.get(groups) else {
            continue;
        };
        let mut names = HashSet::new();
        for (i, group) in values
            .as_array()
            .ok_or("グループ一覧が不正です。")?
            .iter()
            .enumerate()
        {
            let location = format!("{groups}[{i}]");
            identity(group, &location)?;
            let name = text(group, "id");
            if name.trim().is_empty() || !names.insert(name) {
                return Err(format!("{location} の id が空か重複しています。").into());
            }
            for list in [cards, "guides", "annotations", "references"] {
                if list != cards && group.get(list).is_none() {
                    continue;
                }
                let entries = group[list]
                    .as_array()
                    .ok_or_else(|| format!("{location} の {list} が不正です。"))?;
                for (j, entry) in entries.iter().enumerate() {
                    let location = format!("{location}.{list}[{j}]");
                    identity(entry, &location)?;
                    if list == cards {
                        let id = text(entry, "id");
                        if id.trim().is_empty() || !ids.insert(id) || text(entry, "path").is_empty()
                        {
                            return Err(format!("{location} の id または path が不正です。").into());
                        }
                    }
                    canvas::check_item(list, entry)
                        .map_err(|e| format!("{location} {}", e.message))?;
                }
            }
        }
    }
    Ok(())
}

pub fn current_path() -> Result<PathBuf> {
    let v: Value = serde_json::from_slice(&fs::read(
        og_storage::app_support().join("current-project.json"),
    )?)?;
    Url::parse(text(&v, "projectURL"))
        .ok()
        .and_then(|u| file_path(&u).ok())
        .ok_or_else(|| "現在のプロジェクトがありません。".into())
}

pub fn render_page(
    title: &str,
    lang: &str,
    library: Option<&str>,
    companion: &str,
    body: &str,
) -> String {
    let library = library
        .map(|href| format!("<link rel=\"stylesheet\" href=\"{}\">\n    ", attr(href)))
        .unwrap_or_default();
    format!(
        r#"<!doctype html>
<html lang="{}">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{}</title>
    {}<link rel="stylesheet" href="{}">
  </head>
  <body>
{}
  </body>
</html>"#,
        attr(lang),
        escape(title),
        library,
        attr(companion),
        body.trim_matches([
            '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'
        ])
    )
}

fn workspace_for(root: &Path, file: &Path) -> Result<Workspace> {
    // A manifest may live beside its repository. Only that explicit path may
    // leave the root. Every project resource still uses Project::resolve.
    let scope = root
        .ancestors()
        .find(|d| file.starts_with(d))
        .ok_or("プロジェクトと保存先のドライブが異なります。")?;
    Ok(Workspace::open(scope)?)
}
impl Project {
    pub fn open(path: &Path) -> Result<Self> {
        let file = absolute(path)?;
        let mut bytes = fs::read(&file)?;
        let mut manifest: Value = serde_json::from_slice(&bytes)?;
        let root = fs::canonicalize(
            file.parent()
                .ok_or("保存場所が不正です。")?
                .join(text(&manifest, "repositoryRoot")),
        )?;
        let workspace = workspace_for(&root, &file)?;
        if workspace.recover()? {
            bytes = fs::read(&file)?;
            manifest = serde_json::from_slice(&bytes)?;
            let recovered = fs::canonicalize(
                file.parent()
                    .unwrap()
                    .join(text(&manifest, "repositoryRoot")),
            )?;
            if recovered != root {
                return Self::open(path);
            }
        }
        check_manifest(&manifest)?;
        let public = absolute(&root.join(text(&manifest, "htmlRoot")))?;
        let library = absolute(&root.join(text(&manifest, "cssLibrary")))?;
        if !public.starts_with(&root) || !library.starts_with(&root) {
            return Err("HTML または CSS がプロジェクト外を参照しています。".into());
        }
        let p = Self {
            file,
            root,
            public,
            library,
            workspace,
            manifest,
            manifest_bytes: Arc::new(bytes),
            cache: RefCell::default(),
            untracked: RefCell::default(),
            reads: RefCell::default(),
            pending: BTreeMap::new(),
        };
        for card in p.cards() {
            card.path(&p)?;
        }
        Ok(p)
    }
    pub fn create(args: &Args) -> Result<Self> {
        let root = PathBuf::from(args.need("root")?);
        let mut output = PathBuf::from(args.need("output")?);
        if !output
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ogp"))
        {
            let mut name = output.into_os_string();
            name.push(".ogp");
            output = PathBuf::from(name);
        }
        let file = absolute(&output)?;
        if file.exists() {
            return Err(format!("プロジェクトは既に存在します。 {}", display(&file)).into());
        }
        fs::create_dir_all(&root)?;
        let root = fs::canonicalize(root)?;
        let workspace = workspace_for(&root, &file)?;
        let name = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .trim();
        let name = if name.is_empty() { "Untitled" } else { name };
        let public = absolute(&root.join("public"))?;
        let library = absolute(&root.join("CSS/OpenGraphite.css"))?;
        if !public.starts_with(&root) || !library.starts_with(&root) {
            return Err("public または CSS がプロジェクト外を参照しています。".into());
        }
        let mut writes = Vec::new();
        let css = if library.is_file() {
            fs::read_to_string(&library)?
        } else {
            let source = if let Some(p) = std::env::var_os("OPENGRAPHITE_CSS_LIBRARY_SOURCE") {
                fs::read_to_string(p)?
            } else {
                CSS_LIBRARY.into()
            };
            writes.push(Change {
                path: library.clone(),
                before: None,
                after: Some(source.as_bytes().to_vec()),
            });
            source
        };
        css::check_stylesheet(&css)?;
        let mut group = main_group(false);
        if !public.exists() {
            let body = format!(
                "    <main id=\"home-root\" style=\"display: flex; flex-direction: column;\">\n      <h1 id=\"headline\">{}</h1>\n    </main>",
                escape(name)
            );
            let html = render_page(
                name,
                "ja",
                Some("../CSS/OpenGraphite.css"),
                "index.css",
                &body,
            );
            writes.push(Change {
                path: public.join("index.html"),
                before: None,
                after: Some(html.into_bytes()),
            });
            writes.push(Change {
                path: public.join("index.css"),
                before: None,
                after: Some(Vec::new()),
            });
            group["pages"] = json!([placement(
                false,
                0,
                0,
                "home",
                "index.html",
                json!({"name":"Desktop","x":0,"y":0,"width":1440,"height":1200})
            )]);
        } else if !public.is_dir() {
            return Err("public がディレクトリではありません。".into());
        }
        let mut manifest = json!({"version":"0.1.0","name":name,"htmlRoot":"public","cssLibrary":"CSS/OpenGraphite.css","chapters":[group]});
        let path = relative(file.parent().unwrap(), &root);
        if path != "." {
            manifest["repositoryRoot"] = json!(path)
        }
        check_manifest(&manifest)?;
        writes.push(Change {
            path: file.clone(),
            before: None,
            after: Some(json_source::create(&manifest)?),
        });
        workspace.commit(&writes)?;
        Self::open(&file)
    }

    pub fn resolve(&self, path: &Path) -> Result<PathBuf> {
        let result = absolute(&self.root.join(path))?;
        if result != self.file && (!result.starts_with(&self.root) || result == self.root) {
            return Err(format!("プロジェクト外のパスです。 {}", display(path)).into());
        }
        Ok(result)
    }
    pub fn html_path(&self, path: &str) -> Result<PathBuf> {
        let p = Path::new(path);
        if p.is_absolute()
            || path.contains('\\')
            || path.contains(':')
            || path.contains('\0')
            || path.split('/').any(|s| s == "..")
        {
            return Err("HTML path は htmlRoot 配下の相対パスを指定してください。".into());
        }
        let requested = self.public.join(p);
        let result = self.resolve(&requested)?;
        // Never substitute a link target for the registered document. Rename
        // and delete derive the sibling stylesheet from this exact path.
        if result != requested {
            return Err(format!("HTML は実ファイルのパスで登録してください。 {path}").into());
        }
        if !result.starts_with(&self.public)
            || result == self.public
            || result == self.file
            || result == self.library
            || !result
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
        {
            return Err(format!("HTML のパスが不正です。 {path}").into());
        }
        Ok(result)
    }
    pub fn cards(&self) -> Vec<Card> {
        let mut result = Vec::new();
        for component in [false, true] {
            let (groups, items) = keys(component);
            for (group, g) in array(&self.manifest[groups]).iter().enumerate() {
                for index in 0..array(&g[items]).len() {
                    result.push(Card {
                        component,
                        group,
                        index,
                    });
                }
            }
        }
        result
    }
    pub fn card(&self, id: &str, component: bool) -> Result<Card> {
        let mut matches = self.cards().into_iter().filter(|c| {
            c.component == component
                && (c.data(self)["id"] == id
                    || c.data(self)["internalID"] == id
                    || c.reference(self, None) == id)
        });
        let card = matches
            .next()
            .ok_or_else(|| Failure::from(format!("登録が見つかりません。 {id}")))?;
        if matches.next().is_some() {
            return Err(format!("登録が重複しています。 {id}").into());
        }
        Ok(card)
    }
    /// Resolve a stable node reference against its exact placement, even when
    /// two cards share the same file. A conflicting explicit target must fail
    /// before a renderer extracts the local node ID or an edit is staged.
    pub fn target(&self, args: &Args) -> Result<Card> {
        let Some(id) = args.get("id").filter(|id| id.starts_with("ogref:")) else {
            let (id, component) = args.target()?;
            return self.card(id, component);
        };
        let parts: Vec<_> = id.split(':').collect();
        let [
            "ogref",
            kind @ ("node" | "component-node"),
            group,
            entry,
            node,
        ] = parts[..]
        else {
            return Err(Failure::usage("ノードの参照 ID が不正です。"));
        };
        if group.is_empty() || entry.is_empty() || node.is_empty() {
            return Err(Failure::usage("ノードの参照 ID が不完全です。"));
        }
        let card = if args.get("page-id").is_some() || args.get("component-id").is_some() {
            let (name, component) = args.target()?;
            self.card(name, component)?
        } else {
            let component = kind == "component-node";
            let segment = if component { "component" } else { "page" };
            self.card(&format!("ogref:{segment}:{group}:{entry}"), component)?
        };
        if card.reference(self, Some(node)) != id {
            return Err(Failure::usage(
                "ノードの参照先と指定した配置が一致しません。",
            ));
        }
        Ok(card)
    }
    fn original(&self, path: &Path) -> Result<Option<Arc<Vec<u8>>>> {
        if path == self.file {
            return Ok(Some(self.manifest_bytes.clone()));
        }
        if let Some(old) = self.cache.borrow().get(path) {
            return Ok(old.clone());
        }
        let value = read_optional(path)?.map(Arc::new);
        self.cache
            .borrow_mut()
            .insert(path.to_owned(), value.clone());
        self.untracked.borrow_mut().insert(path.to_owned());
        Ok(value)
    }
    pub fn read(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        let path = self.resolve(path)?;
        self.reads.borrow_mut().insert(path.clone());
        if let Some(data) = self.pending.get(&path) {
            return Ok(data.clone());
        }
        Ok(self.original(&path)?.map(|bytes| (*bytes).clone()))
    }
    pub fn source(&self, path: &Path) -> Result<String> {
        let bytes = self.read(path)?.ok_or_else(|| {
            Failure::from(format!("ファイルが見つかりません。 {}", display(path)))
        })?;
        String::from_utf8(bytes)
            .map_err(|_| format!("UTF-8 を読み込めません。 {}", display(path)).into())
    }
    pub fn stage(&mut self, path: &Path, value: Option<Vec<u8>>) -> Result<()> {
        let target = self.resolve(path)?;
        // Companion paths are derived from HTML names. Following a link here
        // could move or delete a different document's stylesheet on rename.
        if self.root.join(path) != target || target == self.library || target == self.file {
            return Err(format!("読み取り専用の参照先は変更できません。 {}", display(path)).into());
        }
        self.original(&target)?;
        self.pending.insert(target, value);
        Ok(())
    }
    pub fn write_manifest(&mut self) -> Result<()> {
        check_manifest(&self.manifest)?;
        let bytes = json_source::update(&self.manifest_bytes, &self.manifest)?;
        self.pending.insert(self.file.clone(), Some(bytes));
        Ok(())
    }
    pub fn save(&mut self) -> Result<Vec<Change>> {
        let mut changes = Vec::new();
        for (path, after) in std::mem::take(&mut self.pending) {
            let before = self.original(&path)?.map(|bytes| (*bytes).clone());
            if before != after {
                changes.push(Change {
                    path,
                    before,
                    after,
                });
            }
        }
        if changes.is_empty() {
            self.reads.get_mut().clear();
            return Ok(changes);
        }
        if fs::read(&self.file)? != *self.manifest_bytes {
            return Err("プロジェクトが外部で変更されています。再読み込みしてください。".into());
        }
        let mut guards = Vec::new();
        for file in std::mem::take(self.reads.get_mut()) {
            if !changes.iter().any(|c| c.path == file) {
                guards.push((
                    file.clone(),
                    self.original(&file)?
                        .as_deref()
                        .map(|bytes| og_storage::digest(bytes)),
                ));
            }
        }
        if !changes.iter().any(|c| c.path == self.file)
            && !guards.iter().any(|(p, _)| p == &self.file)
        {
            guards.push((
                self.file.clone(),
                Some(og_storage::digest(&self.manifest_bytes)),
            ))
        }
        self.workspace.commit_guarded(&changes, &guards)?;
        for c in &changes {
            if c.path == self.file {
                self.manifest_bytes = Arc::new(c.after.clone().unwrap())
            } else {
                self.cache
                    .get_mut()
                    .insert(c.path.clone(), c.after.clone().map(Arc::new));
                self.untracked.get_mut().insert(c.path.clone());
            }
        }
        Ok(changes)
    }
    pub fn track(&self, monitor: &mut og_storage::Monitor) {
        monitor.track(
            self.file.clone(),
            Some(og_storage::digest(&self.manifest_bytes)),
        );
        let cache = self.cache.borrow();
        for p in self.untracked.borrow_mut().drain() {
            let bytes = cache.get(&p).and_then(Option::as_ref);
            monitor.track(p, bytes.map(|v| og_storage::digest(v)));
        }
    }

    pub fn inspect(&self) -> Result<Value> {
        let mut summary = json!({"schemaVersion":SCHEMA,"projectName":self.manifest["name"],
            "projectURL":display(&self.file),"rootURL":display(&self.root),"htmlRoot":self.manifest["htmlRoot"],
            "cssURL":display(&self.library),"diagnostics":[]});
        if self.read(&self.library).ok().flatten().is_none() {
            let d = warning(
                "missing-css-library",
                format!(
                    "プロジェクト内の CSS library を読み込めません: {}",
                    display(&self.library)
                ),
                &self.library,
                None,
            );
            summary["diagnostics"] = json!([d]);
        }
        for component in [false, true] {
            let (groups, items) = keys(component);
            let mut containers = Vec::new();
            let mut all = Vec::new();
            for (group, g) in array(&self.manifest[groups]).iter().enumerate() {
                let mut container = json!({"id":g["id"],"internalID":g["internalID"],"index":group,
                    "annotationCount":array(&g["annotations"]).len(),"guideCount":array(&g["guides"]).len(),
                    "referenceCount":array(&g["references"]).len()});
                if let Some(title) = g["title"].as_str() {
                    container["title"] = json!(title)
                }
                if !component {
                    container["isSidebarHidden"] = json!(g["isSidebarHidden"] == true)
                }
                let mut entries = Vec::new();
                for index in 0..array(&g[items]).len() {
                    let value = Card {
                        component,
                        group,
                        index,
                    }
                    .summary(self)?;
                    all.push(value.clone());
                    entries.push(value);
                }
                container[items] = Value::Array(entries);
                containers.push(container);
            }
            summary[groups] = Value::Array(containers);
            summary[items] = Value::Array(all);
        }
        Ok(summary)
    }

    pub(super) fn annotations(&self, args: &Args) -> Result<Value> {
        let (mut component, mut container) = (
            args.get("collection-id").is_some(),
            args.get("collection-id").or_else(|| args.get("chapter-id")),
        );
        if args.get("collection-id").is_some() && args.get("chapter-id").is_some() {
            return Err(Failure::usage("キャンバスを1つだけ指定してください。"));
        }
        let mut id = args.get("id");
        if let Some(value) = id.and_then(|s| s.strip_prefix("ogref:annotation:")) {
            let parts = value.split(':').collect::<Vec<_>>();
            if parts.len() != 3 || !matches!(parts[0], "pages" | "components") {
                return Err("注釈の参照が不正です。".into());
            }
            if container.is_none() {
                component = parts[0] == "components";
                container = Some(parts[1]);
            }
            id = Some(parts[2]);
        }
        let (groups, segment) = keys(component);
        let kind = if component { "collection" } else { "chapter" };
        let group_id = container
            .ok_or_else(|| Failure::usage("--chapter-id または --collection-id が必要です。"))?;
        let g = array(&self.manifest[groups])
            .iter()
            .find(|g| {
                g["id"] == group_id
                    || g["internalID"] == group_id
                    || format!("ogref:{kind}:{}", text(g, "internalID")) == group_id
            })
            .ok_or("キャンバスが見つかりません。")?;
        let internal = text(g, "internalID");
        let mut output = json!({"schemaVersion":SCHEMA,"projectURL":display(&self.file),"segment":segment,
            "containerID":g["id"],"containerInternalID":internal,"containerReferenceID":format!("ogref:{kind}:{internal}"),"diagnostics":[]});
        let mut list = Vec::new();
        for a in array(&g["annotations"]) {
            let key = text(a, "internalID");
            let reference = format!("ogref:annotation:{segment}:{internal}:{key}");
            if args.command == "annotation get" {
                if id == Some(key)
                    && !args
                        .get("id")
                        .is_some_and(|s| s.starts_with("ogref:") && s != reference)
                {
                    output["annotation"] = json!({"referenceID":reference,"annotation":a});
                    return Ok(output);
                }
            } else {
                let strokes = array(&a["strokes"]);
                let points: usize = strokes.iter().map(|s| array(&s["points"]).len()).sum();
                let mut v = json!({"kind":a["kind"],"internalID":key,"referenceID":reference,
                    "frame":a["frame"],"strokeCount":strokes.len(),"pointCount":points});
                for field in ["text", "textColor", "backgroundColor"] {
                    if !a[field].is_null() {
                        v[field] = a[field].clone()
                    }
                }
                list.push(v)
            }
        }
        if args.command == "annotation get" {
            return Err("注釈が見つかりません。".into());
        }
        output["annotations"] = Value::Array(list);
        Ok(output)
    }

    pub(super) fn resource(&mut self, args: &Args) -> Result<Value> {
        let component = args.command.starts_with("project component ");
        let op = args
            .command
            .split_whitespace()
            .nth(2)
            .ok_or_else(|| Failure::usage("操作が必要です。"))?;
        let id = args.need(if component { "component-id" } else { "page-id" })?;
        if id.trim().is_empty() {
            return Err("ID が空です。".into());
        }
        let (groups, items) = keys(component);
        match op {
            "create" | "add" => {
                let path = args.need("path")?;
                let html = self.html_path(path)?;
                let css = html.with_extension("css");
                let same = |a: &Path, b: &Path| display(a).eq_ignore_ascii_case(&display(b));
                if same(&css, &self.library) {
                    return Err("同名 CSS が共有 CSS と重複しています。".into());
                }
                for card in self.cards() {
                    if card.data(self)["id"] == id {
                        return Err(
                            format!("page or component id \"{id}\" は既に存在します。").into()
                        );
                    }
                    let registered = card.path(self)?;
                    if same(&registered, &html) || same(&registered.with_extension("css"), &css) {
                        if op == "add"
                            && !component
                            && !card.component
                            && args.flag("allow-duplicate-path")
                            && registered == html
                        {
                            continue;
                        }
                        return Err(format!(
                            "page or component path \"{path}\" は既に存在します。"
                        )
                        .into());
                    }
                }
                let group_id = args.get(if component {
                    "collection-id"
                } else {
                    "chapter-id"
                });
                if array(&self.manifest[groups]).is_empty() && group_id.is_none_or(|g| g == "main")
                {
                    self.manifest[groups] = json!([main_group(component)]);
                }
                let group = array(&self.manifest[groups])
                    .iter()
                    .position(|g| {
                        group_id.is_none_or(|key| g["id"] == key || g["internalID"] == key)
                    })
                    .ok_or("登録先のキャンバスがありません。")?;
                if op == "create" {
                    let make_error = |code: &str, path: &Path, msg: String| {
                        Failure::response(json!({
                            "schemaVersion":SCHEMA,"created":false,"htmlPath":display(&html),"project":self.inspect().ok(),
                            "diagnostics":[error(code,msg,path,None)]
                        }))
                    };
                    if !args.flag("overwrite") {
                        if html.exists() {
                            return Err(make_error(
                                "page-already-exists",
                                &html,
                                format!("HTML は既に存在します: {}", display(&html)),
                            ));
                        }
                        if css.exists() {
                            return Err(make_error(
                                "companion-css-already-exists",
                                &css,
                                format!("同名 CSS は既に存在します: {}", display(&css)),
                            ));
                        }
                    }
                    if self.source(&self.library).is_err() {
                        return Err(make_error(
                            "missing-css-library",
                            &self.library,
                            format!(
                                "プロジェクト内の共有 CSS を読み込めません。{}",
                                display(&self.library)
                            ),
                        ));
                    }
                    let dir = html.parent().unwrap();
                    let href = relative_url(dir, &self.library, "")?;
                    let companion = relative_url(dir, &css, "")?;
                    let body = if args.get("body-html").is_some() || args.get("body-file").is_some()
                    {
                        args.content("body-html", "body-file")?
                    } else {
                        starter_body(args.need("title")?, component.then_some(id), &companion)?
                    };
                    let mut source = render_page(
                        args.need("title")?,
                        args.get("lang").unwrap_or("ja"),
                        Some(args.get("stylesheet").unwrap_or(&href)),
                        &companion,
                        &body,
                    );
                    if component && body.contains("data-og-component") {
                        source = self.link_component_resources(&html, &source, &[])?;
                    }
                    self.stage(&html, Some(source.into_bytes()))?;
                    self.stage(&css, Some(Vec::new()))?;
                } else if !html.is_file() {
                    return Err(format!("HTMLが見つかりません: {}", display(&html)).into());
                }
                let mut canvas = json!({"name":"","x":0,"y":0,"width":1440,"height":1200});
                update_canvas(&mut canvas, args)?;
                let entries = self.manifest[groups][group][items]
                    .as_array_mut()
                    .ok_or("登録先が不正です。")?;
                let index = entries.len();
                entries.push(placement(component, group, index, id, path, canvas));
                self.write_manifest()?;
                if op == "create" {
                    let card = Card {
                        component,
                        group,
                        index,
                    };
                    let diagnostics = self.check_document(card)?;
                    if !diagnostics.is_empty() {
                        return Err(Failure::response(
                            json!({"schemaVersion":SCHEMA,"created":false,"htmlPath":display(&html),"diagnostics":diagnostics}),
                        ));
                    }
                    return Ok(
                        json!({"schemaVersion":SCHEMA,"created":true,"page":card.summary(self)?,
                        "project":self.inspect()?,"htmlPath":display(&html),"diagnostics":[]}),
                    );
                }
            }
            "place" => {
                let card = self.card(id, component)?;
                update_canvas(&mut card.data_mut(self)["canvas"], args)?;
                self.write_manifest()?;
            }
            "remove" => {
                let card = self.card(id, component)?;
                let path = card.path(self)?;
                let prefix = card.reference(self, Some(""));
                self.manifest[groups][card.group][items]
                    .as_array_mut()
                    .unwrap()
                    .remove(card.index);
                for name in ["chapters", "collections"] {
                    if let Some(groups) = self.manifest.get_mut(name).and_then(Value::as_array_mut)
                    {
                        for group in groups {
                            if let Some(references) =
                                group.get_mut("references").and_then(Value::as_array_mut)
                            {
                                references.retain(|entry| {
                                    !text(entry, "referenceID").starts_with(&prefix)
                                });
                            }
                        }
                    }
                }
                if args.flag("delete-file") {
                    if self
                        .cards()
                        .iter()
                        .any(|c| c.path(self).is_ok_and(|p| p == path))
                    {
                        return Err("他の配置がこのファイルを参照しています。".into());
                    }
                    let css = self.resolve(&path.with_extension("css"))?;
                    if css == self.library
                        || self
                            .cards()
                            .iter()
                            .any(|c| c.path(self).is_ok_and(|p| p.with_extension("css") == css))
                    {
                        return Err("共有中の CSS は削除できません。".into());
                    }
                    self.stage(&path, None)?;
                    self.stage(&path.with_extension("css"), None)?;
                }
                self.write_manifest()?;
            }
            "rename" => self.rename(self.card(id, component)?, args.need("path")?)?,
            "document" => return self.document_context(args),
            _ => return Err(Failure::usage("プロジェクト操作が不正です。")),
        }
        self.inspect()
    }
}

fn update_canvas(c: &mut Value, args: &Args) -> Result<()> {
    if let Some(name) = args.get("name") {
        c["name"] = json!(name)
    }
    for key in ["x", "y", "width", "height"] {
        if let Some(n) = args.float(key)? {
            if matches!(key, "width" | "height") && n <= 0.0 {
                return Err("幅と高さは正の値を指定してください。".into());
            }
            c[key] = number(n);
        }
    }
    for item in args.all("preview-mock") {
        let (key, value) = item
            .split_once('=')
            .filter(|(k, _)| !k.is_empty())
            .ok_or("key=value が必要です。")?;
        c["previewContext"]["fieldMocks"][key] = json!(value);
    }
    for item in args.all("preview-placement-mock") {
        let (id, rest) = item
            .split_once(':')
            .ok_or("placement-id:key=value が必要です。")?;
        let (key, value) = rest
            .split_once('=')
            .ok_or("placement-id:key=value が必要です。")?;
        c["previewContext"]["placementMocks"][id][key] = json!(value);
    }
    Ok(())
}

/// Read a loose HTML file with the same sandbox and preview loader as an
/// ordinary page. The synthetic registration is never written to disk.
impl Project {
    pub fn standalone(path: &Path) -> Result<Self> {
        let page = fs::canonicalize(path)?;
        if !page.is_file()
            || !page
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
        {
            return Err("HTML ファイルを指定してください。".into());
        }
        let public = page.parent().ok_or("親フォルダがありません。")?.to_owned();
        let file = public.join(".preview.ogp");
        let library = public.join(".preview.css");
        let manifest = json!({"name":"Preview","version":"0.1.0","htmlRoot":".","cssLibrary":".preview.css",
            "chapters":[{"id":"main","internalID":"main","pages":[
                placement(false,0,0,"preview",&relative(&public,&page),json!({"x":0,"y":0,"width":1440,"height":1200}))]}]});
        check_manifest(&manifest)?;
        let workspace = Workspace::open(&public)?;
        Ok(Self {
            file,
            root: public.clone(),
            public,
            library,
            workspace,
            manifest,
            manifest_bytes: Arc::default(),
            cache: RefCell::default(),
            untracked: RefCell::default(),
            reads: RefCell::default(),
            pending: BTreeMap::new(),
        })
    }
}

/// A new card with no supplied body gets editable roots. The same template
/// is used by GUI creation, ogkiln and MCP callers.
fn starter_body(title: &str, component: Option<&str>, stylesheet: &str) -> Result<String> {
    let identity = |name: &str| {
        format!(
            r#"data-og-id="{name}" data-og-internal-id="{}""#,
            uuid::Uuid::new_v4().simple()
        )
    };
    let heading = format!("<h1 {}>{}</h1>", identity("title"), escape(title));
    let root = identity("root");
    let Some(name) = component else {
        return Ok(format!("    <main {root}>\n      {heading}\n    </main>"));
    };
    let tag = name.to_ascii_lowercase();
    if !tag.contains('-')
        || !tag.starts_with(|c: char| c.is_ascii_lowercase())
        || !tag
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || matches!(
            tag.as_str(),
            "annotation-xml"
                | "color-profile"
                | "font-face"
                | "font-face-src"
                | "font-face-uri"
                | "font-face-format"
                | "font-face-name"
                | "missing-glyph"
        )
    {
        return Err(
            "コンポーネント ID は my-card のようなカスタム要素名を指定してください。".into(),
        );
    }
    Ok(format!(
        r#"    <{tag} data-og-component="{tag}" {root}><template>
      <link rel="stylesheet" href="{}">
      {heading}
      <slot></slot>
    </template></{tag}>"#,
        attr(stylesheet)
    ))
}
