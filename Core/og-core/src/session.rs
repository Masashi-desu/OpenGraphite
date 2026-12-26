//! One session per window. Host actions carry the revision that was inspected.
//! A transaction stages every change first, then saves and records one undo step.
use super::*;
use crate::{
    css::mutation::Edit, graph::Graph, html::Document, preview::PreviewSite, project::Card,
};
use og_storage::Monitor;
use std::collections::VecDeque;

struct Step {
    entry: Value,
    changes: Vec<Change>,
    bytes: usize,
}
#[derive(Default)]
struct History {
    steps: VecDeque<Step>,
    cursor: usize,
    bytes: usize,
}
impl History {
    fn record(&mut self, request: &Value, changes: Vec<Change>) {
        if changes.is_empty() {
            return;
        }
        for step in self.steps.drain(self.cursor..) {
            self.bytes -= step.bytes
        }
        let bytes = changes
            .iter()
            .map(|c| c.before.as_ref().map_or(0, Vec::len) + c.after.as_ref().map_or(0, Vec::len))
            .sum::<usize>();
        self.bytes += bytes;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let field = |key: &str| text(request, key).chars().take(160).collect::<String>();
        let entry = json!({"label":field("label"),"name":field("name"),"kind":field("kind"),"time":now.as_millis()});
        self.steps.push_back(Step {
            entry,
            changes,
            bytes,
        });
        while self.steps.len() > 1 && (self.bytes > 64 * 1024 * 1024 || self.steps.len() > 200) {
            self.bytes -= self.steps.pop_front().unwrap().bytes;
        }
        self.cursor = self.steps.len();
    }
    // An edit spanning several files is indivisible. Walk outwards from the
    // cursor, discarding only steps that depend on an externally changed file.
    fn invalidate(&mut self, paths: &HashSet<PathBuf>) {
        let mut affected = paths.clone();
        let mut skip = HashSet::new();
        for range in [
            (0..self.cursor).rev().collect::<Vec<_>>(),
            (self.cursor..self.steps.len()).collect(),
        ] {
            affected.clone_from(paths);
            for i in range {
                let step = &self.steps[i];
                if step.changes.iter().any(|c| affected.contains(&c.path)) {
                    affected.extend(step.changes.iter().map(|c| c.path.clone()));
                    skip.insert(i);
                }
            }
        }
        let mut cursor = 0;
        let mut index = 0;
        self.steps.retain(|step| {
            let discard = skip.contains(&index);
            if discard {
                self.bytes -= step.bytes
            } else if index < self.cursor {
                cursor += 1
            }
            index += 1;
            !discard
        });
        self.cursor = cursor;
    }
    fn seek(&mut self, p: &Project, target: usize, monitor: &mut Monitor) -> Result<Vec<PathBuf>> {
        if target > self.steps.len() {
            return Err("指定された履歴が見つかりません。".into());
        }
        let mut combined = BTreeMap::<PathBuf, Change>::new();
        let mut add = |c: Change| -> Result<()> {
            if let Some(old) = combined.get_mut(&c.path) {
                if old.after != c.before {
                    return Err("外部編集をまたぐ履歴は適用できません。".into());
                }
                old.after = c.after;
            } else {
                combined.insert(c.path.clone(), c);
            }
            Ok(())
        };
        if target < self.cursor {
            for step in self.steps.range(target..self.cursor).rev() {
                for c in step.changes.iter().rev() {
                    add(c.invert())?
                }
            }
        } else {
            for step in self.steps.range(self.cursor..target) {
                for c in &step.changes {
                    add(c.clone())?
                }
            }
        }
        let changes = combined.into_values().collect::<Vec<_>>();
        let guards = if changes.iter().any(|c| c.path == p.file) {
            vec![]
        } else {
            vec![(
                p.file.clone(),
                p.read(&p.file)?.as_deref().map(og_storage::digest),
            )]
        };
        p.workspace.commit_guarded(&changes, &guards)?;
        self.cursor = target;
        // A fresh project has not yet re-read edited files. Track the exact
        // committed bytes now so Undo is never mistaken for an external edit.
        for c in &changes {
            monitor.track(c.path.clone(), c.after.as_deref().map(og_storage::digest));
        }
        Ok(changes.into_iter().map(|c| c.path).collect())
    }
}

pub struct Session {
    pub project: Project,
    pub revision: u64,
    history: History,
    monitor: Monitor,
    site: Option<PreviewSite>,
    window: String,
}

fn strings(v: &Value) -> Vec<String> {
    array(v)
        .iter()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}
fn as_option(v: &Value) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        _ => Err("入力値が不正です。".into()),
    }
}

impl Session {
    pub fn open(project: Project) -> Self {
        let mut monitor = Monitor::new(&project.root);
        project.track(&mut monitor);
        Self {
            project,
            revision: 1,
            history: History::default(),
            monitor,
            site: None,
            window: uuid::Uuid::new_v4().simple().to_string(),
        }
    }
    pub fn state(&self) -> Value {
        let h = &self.history;
        json!({"project":self.project.manifest,"file":display(&self.project.file),
            "window":self.window,"revision":self.revision,"history":{"cursor":h.cursor,"entries":h.steps.iter().map(|s|&s.entry).collect::<Vec<_>>()}})
    }
    fn check(&self, request: &Value) -> Result<()> {
        if request["revision"].as_u64() != Some(self.revision) || request["window"] != self.window {
            return Err(
                "プロジェクトの内容が更新されました。現在の表示を確認してください。".into(),
            );
        }
        Ok(())
    }
    fn reload(&mut self, paths: Vec<PathBuf>, external: bool) -> Result<Value> {
        let p = Project::open(&self.project.file)?;
        let reset = p.root != self.project.root
            || p.public != self.project.public
            || p.library != self.project.library;
        if reset {
            self.history = History::default();
            self.site = None;
            self.monitor = Monitor::new(&p.root);
        } else if external {
            let mut changed = paths.iter().cloned().collect::<HashSet<_>>();
            if changed.contains(&p.file) {
                let live = p
                    .cards()
                    .iter()
                    .filter_map(|c| c.path(&p).ok())
                    .collect::<HashSet<_>>();
                for path in self
                    .project
                    .cards()
                    .iter()
                    .filter_map(|c| c.path(&self.project).ok())
                {
                    if !live.contains(&path) {
                        changed.insert(path.with_extension("css"));
                        changed.insert(path);
                    }
                }
            }
            self.history.invalidate(&changed);
        }
        self.project = p;
        let mut state = self.finish(paths)?;
        state["refresh"] = json!(reset);
        state["external"] = json!(external);
        Ok(state)
    }
    fn finish(&mut self, paths: Vec<PathBuf>) -> Result<Value> {
        self.revision += 1;
        if let Some(site) = self.site.as_mut() {
            site.invalidate(&paths)
        }
        self.project.track(&mut self.monitor);
        let mut result = self.state();
        result["changed"] = json!(
            paths
                .iter()
                .map(|p| relative(&self.project.root, p))
                .collect::<Vec<_>>()
        );
        Ok(result)
    }
    fn edit(&mut self, request: &Value) -> Result<Value> {
        self.check(request)?;
        let mut candidate = self.project.clone();
        candidate.reads.get_mut().clear();
        let ops = array(&request["operations"]);
        if ops.is_empty() || ops.len() > 1024 {
            return Err("操作の数が不正です。".into());
        }
        let mut result = Value::Null;
        for op in ops {
            result = candidate.perform(op)?;
            if failed(array(&result["diagnostics"])) {
                return Err(Failure::response(result));
            }
        }
        let changes = candidate.save()?;
        let paths = changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>();
        self.history.record(request, changes);
        self.project = candidate;
        let mut state = if paths.is_empty() {
            self.state()
        } else {
            self.finish(paths)?
        };
        state["result"] = result;
        Ok(state)
    }

    /// Only the signed operation panel can issue these messages. The separately
    /// hosted canvas has no access to this endpoint.
    pub fn dispatch(&mut self, request: &Value) -> Result<Value> {
        let op = text(request, "op");
        let result = match op {
            "state" => Ok(self.state()),
            "edit" => self.edit(request),
            "history" => {
                self.check(request)?;
                let cursor = request["cursor"].as_u64().ok_or("履歴の位置が必要です。")? as usize;
                let paths = self
                    .history
                    .seek(&self.project, cursor, &mut self.monitor)?;
                self.reload(paths, false)
            }
            "inspect" => self.project.panel(request),
            "source" => {
                let card = self.project.by_key(text(request, "card"))?;
                let file = card.path(&self.project)?;
                let html = self.project.source(&file)?;
                let doc = Document::parse(&html, &file);
                let g = Graph::new(&self.project, card, &doc, &[])?;
                let el = &doc.elements[g.lookup(text(request, "id"), false)?];
                Ok(json!({"source":&html[el.range()]}))
            }
            "preview" => {
                self.check(request)?;
                let card = self.project.by_key(text(request, "card"))?;
                if self.site.is_none() {
                    self.site = Some(PreviewSite::new(&self.project)?)
                }
                self.site.as_mut().unwrap().prepare_view(
                    &self.project,
                    card,
                    request,
                    Some(&mut self.monitor),
                )
            }
            "query" => self.project.interrogate(request),
            "reload" => {
                let changed = self.monitor.poll(true)?;
                let mut state = self.reload(changed, true)?;
                state["refresh"] = json!(true);
                Ok(state)
            }
            "poll" => {
                let changed = self.monitor.poll(request["force"] == true)?;
                if changed.is_empty() {
                    Ok(Value::Null)
                } else {
                    self.reload(changed, true)
                }
            }
            _ => Err("操作が許可されていません。".into()),
        }?;
        if !matches!(op, "state" | "poll" | "reload" | "history" | "edit") {
            self.project.track(&mut self.monitor)
        }
        Ok(result)
    }
    pub fn owns_preview(&self, url: &str) -> bool {
        self.site.as_ref().is_some_and(|s| s.owns(url))
    }
}

impl Project {
    fn targeted_args(&self, r: &Value) -> Result<Args> {
        let mut args = Args::new(text(r, "command"));
        if !text(r, "card").is_empty() {
            let card = self.by_key(text(r, "card"))?;
            args.set(
                if card.component {
                    "component-id"
                } else {
                    "page-id"
                },
                card.reference(self, None),
            );
        }
        if let Some(map) = r["options"].as_object() {
            for (key, value) in map {
                if key.ends_with("-file")
                    || matches!(
                        key.as_str(),
                        "root" | "output" | "apply" | "overwrite" | "delete-file" | "product-ui"
                    )
                {
                    return Err("この入力ではファイルの指定はできません。".into());
                }
                if matches!(key.as_str(), "page-id" | "component-id") && r.get("card").is_some() {
                    return Err("配置の指定が重複しています。".into());
                }
                if let Some(values) = value.as_array() {
                    args.options.insert(
                        key.clone(),
                        values.iter().map(as_option).collect::<Result<_>>()?,
                    );
                } else {
                    args.set(key, as_option(value)?)
                }
            }
        }
        if r["deleteFile"] == true {
            if !matches!(
                args.command.as_str(),
                "project page remove" | "project component remove"
            ) || text(r, "card").is_empty()
            {
                return Err("削除する登録済みの配置を選択してください。".into());
            }
            args.flags.insert("delete-file".into());
        }
        if r["allowDuplicate"] == true {
            args.flags.insert("allow-duplicate-path".into());
        }
        if args.command == "node adopt" && r["apply"] == true {
            args.flags.insert("apply".into());
        }
        Ok(args)
    }
    fn interrogate(&self, r: &Value) -> Result<Value> {
        let args = self.targeted_args(r)?;
        match args.command.as_str() {
            "validate" => self.validate(),
            "component list" => self.component_list(),
            "design-token list" | "locale-typography list" | "i18n inspect" => {
                self.clone().language(&args)
            }
            "node adopt" if !args.flag("apply") => self.clone().edit(&args),
            "node get" | "node query" => self.query(&args),
            _ => Err("照会できない操作です。".into()),
        }
    }
    fn perform(&mut self, r: &Value) -> Result<Value> {
        match text(r, "command") {
            "canvas" => self.canvas_event(r),
            "font resource" => self.link_font(r),
            "styles" => {
                let card = self.by_key(text(r, "card"))?;
                let path = card.path(self)?;
                let src = self.source(&path)?;
                let doc = Document::parse(&src, &path);
                let media = strings(&r["media"]);
                let g = Graph::selected(
                    self,
                    card,
                    &doc,
                    &media,
                    array(&r["edits"]).iter().map(|e| text(e, "id")),
                )?;
                let mut edits = Vec::new();
                for change in array(&r["edits"]) {
                    let mut edit = Edit::new(
                        text(change, "id"),
                        text(change, "property"),
                        change["value"].as_str().ok_or("値がありません。")?,
                    );
                    edit.on_node = change["self"] == true;
                    edit.expected = change["expected"].as_str().map(str::to_owned);
                    edits.push(edit)
                }
                self.change_styles(card, &g, &media, &edits)
            }
            "node adopt"
            | "node attr set"
            | "node attr remove"
            | "node text set"
            | "node html insert"
            | "node html replace"
            | "node component insert"
            | "node delete"
            | "node move"
            | "node copy"
            | "node group"
            | "node ungroup"
            | "node rename"
            | "node icon set"
            | "node icon insert"
            | "design-token set"
            | "design-token remove"
            | "locale-typography set"
            | "locale-typography remove"
            | "text variant set"
            | "i18n recommend"
            | "i18n resource set"
            | "project page create"
            | "project component create"
            | "project page add"
            | "project component add"
            | "project page remove"
            | "project component remove"
            | "project page rename"
            | "project component rename"
            | "project page document"
            | "project component document"
            | "project page place"
            | "project component place" => {
                let args = self.targeted_args(r)?;
                self.stage_request(&args)
            }
            _ => Err("未対応の編集操作です。".into()),
        }
    }

    fn panel(&self, request: &Value) -> Result<Value> {
        let card = self.by_key(text(request, "card"))?;
        let path = card.path(self)?;
        let raw = self.source(&path)?;
        let doc = Document::parse(&raw, &path);
        let media = strings(&request["media"]);
        let requested = strings(&request["selection"]);
        let graph = Graph::selected(
            self,
            card,
            &doc,
            &media,
            requested.iter().map(String::as_str),
        )?;
        let mut layers = Vec::new();
        let mut selected = Vec::new();
        let body = doc.elements.iter().position(|el| el.tag == "body");
        let layer_root = body.map_or(0, |i| doc.elements[i].depth + 1);
        for (i, el) in doc.elements.iter().enumerate() {
            if body.is_some_and(|b| i <= b || i >= doc.elements[b].subtree_end)
                || matches!(
                    el.tag.as_str(),
                    "script" | "link" | "meta" | "style" | "title"
                )
            {
                continue;
            }
            let id = if doc.stable_key(i) {
                el.key()
            } else {
                &graph.refs[i]
            };
            let mut item = json!({"id":id,"reference":graph.refs[i],"name":el.id(),"tag":el.tag,"depth":el.depth.saturating_sub(layer_root),
                "domPath":el.path,"hidden":el.has("hidden"),"locked":el.val("data-og-locked")=="true","htmlID":el.val("id"),
                "text":el.content.chars().take(50).collect::<String>(),"parent":el.parent.map(|p|&graph.refs[p]),"children":el.children.len()});
            if el.has("data-og-component") {
                item["component"] = json!(el.val("data-og-component"))
            }
            layers.push(item);
            if requested
                .iter()
                .any(|v| [id, &graph.refs[i], &el.path].contains(&v.as_str()))
            {
                let mut node = graph.panel_node(i);
                node["key"] = json!(id);
                let style = &graph.css.styles[i];
                node["canEditAnimation"] =
                    json!(graph.css.diagnostics.is_empty() && style.writable("animation"));
                node["animated"] = json!(style.animated);
                node["styleSources"] = Value::Object(
                    style
                        .winners
                        .iter()
                        .filter(|(key, _)| css::values::KNOWN.contains(*key))
                        .map(|(key, winner)| (key.clone(), winner.json(key, &graph.css.sources)))
                        .collect(),
                );
                for (entry, (_, target)) in node["renderingTargets"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(graph.rendering_indices(i))
                {
                    let source = &doc.elements[target];
                    entry["key"] = if doc.stable_key(target) {
                        json!({"id":source.key()})
                    } else {
                        json!({"path":source.path})
                    };
                    let rendering_style = &graph.css.styles[target];
                    entry["editable"] = json!(rendering_style.writable("display"));
                    entry["styleSources"] = Value::Object(
                        rendering_style
                            .winners
                            .iter()
                            .filter(|(key, _)| entry["sourceTrace"].get(*key).is_some())
                            .map(|(key, winner)| {
                                (key.clone(), winner.json(key, &graph.css.sources))
                            })
                            .collect(),
                    );
                }
                let ancestors = doc.ancestors(i).collect::<Vec<_>>();
                let provider = style.get("animation-timeline");
                let context = ancestors
                    .iter()
                    .copied()
                    .find(|&j| {
                        provider.starts_with("--")
                            && [
                                "scroll-timeline",
                                "scroll-timeline-name",
                                "view-timeline",
                                "view-timeline-name",
                            ]
                            .iter()
                            .any(|key| {
                                graph.css.styles[j]
                                    .get(key)
                                    .split([',', ' '])
                                    .any(|name| name == provider)
                            })
                    })
                    .or_else(|| {
                        ancestors.iter().copied().find(|&j| {
                            graph.css.styles[j]
                                .authored
                                .keys()
                                .any(|k| k.starts_with("animation") || k.contains("timeline"))
                        })
                    });
                if let Some(j) = context {
                    let e = &doc.elements[j];
                    node["animationContext"] = json!({"key":if doc.stable_key(j){e.key()}else{&graph.refs[j]},
                        "name":if e.id().is_empty(){&e.tag}else{e.id()}});
                }
                if el.children.is_empty() && !el.void {
                    node["text"] = json!(html::decode(&raw[el.inner()]).0)
                }
                selected.push(node);
            }
        }
        let mut result = json!({"card":card.data(self)["internalID"],"layers":layers,"selected":selected,
            "diagnostics":graph.diagnostics,"media":media,"reference":card.reference(self,None),"body":body.map(|n|&graph.refs[n])});
        if request["project"] == true {
            result["tokens"] =
                self.clone().design_token(&Args::new("design-token list"))?["tokens"].clone();
            result["typography"] = self.typography_for(card)?;
            result["document"]=doc.elements.iter().find(|e|e.tag=="html").map(|e|
                json!({"lang":e.val("lang"),"dir":e.val("dir"),"langSource":e.val("data-og-lang-source"),"langField":e.val("data-og-lang-field"),
                    "dirSource":e.val("data-og-dir-source"),"dirField":e.val("data-og-dir-field")})).unwrap_or_default();
        }
        Ok(result)
    }
    fn typography_for(&self, card: Card) -> Result<Value> {
        let mut args = Args::new("locale-typography list");
        args.set(
            if card.component {
                "component-id"
            } else {
                "page-id"
            },
            card.reference(self, None),
        );
        self.clone().typography(&args)
    }
}
