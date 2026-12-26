use super::*;
use tempfile::TempDir;

pub struct Window {
    resources: PathBuf,
    support: PathBuf,
    version: String,
    system: String,
    session: Option<Session>,
    controller: Controller,
    displayed: Option<TempDir>,
    candidate: Option<TempDir>,
}

fn directory_copy(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for item in fs::read_dir(source)? {
        let item = item?;
        let kind = item.file_type()?;
        let dest = target.join(item.file_name());
        if kind.is_dir() {
            directory_copy(&item.path(), &dest)?
        } else if kind.is_file() {
            fs::copy(item.path(), dest)?;
        } else {
            return Err(io::Error::other("教材にリンクを含めることはできません。"));
        }
    }
    Ok(())
}

impl Window {
    pub fn new(input: &Value) -> Result<Self> {
        Self::with_support(input, og_storage::app_support())
    }
    pub(crate) fn with_support(input: &Value, support: PathBuf) -> Result<Self> {
        let resources = PathBuf::from(text(input, "resources"));
        if !resources.is_absolute() {
            return Err("アプリの資源がありません。".into());
        }
        let version = text(input, "version");
        if !version.starts_with(|c: char| c.is_ascii_digit())
            || !version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
        {
            return Err("アプリのバージョンが不正です。".into());
        }
        fs::create_dir_all(&support)?;
        let support = fs::canonicalize(support)?;
        let controller = Controller::new(&support);
        Ok(Self {
            resources,
            support,
            version: version.into(),
            system: text(input, "system").into(),
            session: None,
            controller,
            displayed: None,
            candidate: None,
        })
    }
    fn read(&self, name: &str) -> Value {
        fs::read(self.support.join(name))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null)
    }
    fn save(&self, files: &[(&str, Value)]) -> Result<()> {
        let workspace = Workspace::with_state(&self.support, &self.support.join("State"))?;
        workspace.recover()?;
        let changes = files
            .iter()
            .map(|(key, data)| {
                Ok(Change::write(
                    &self.support.join(key),
                    serde_json::to_vec(data)?,
                )?)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(workspace.commit(&changes)?)
    }
    fn home(&self) -> Value {
        json!({"version":self.version,"system":self.system,"recent":self.read("recent.json"),"preferences":self.read("preferences.json")})
    }
    fn activate(&mut self, project: Project) -> Result<Value> {
        let mut recent = self
            .read("recent.json")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let path = display(&project.file);
        recent.retain(|r| r["path"] != path);
        recent.insert(0, json!({"name":project.manifest["name"],"path":path}));
        recent.truncate(12);
        self.save(&[
            (
                "current-project.json",
                json!({"projectURL":as_uri(&project.file)}),
            ),
            ("recent.json", json!(recent)),
        ])?;
        self.controller.stop();
        self.clear_design();
        let session = Session::open(project);
        let state = session.state();
        self.session = Some(session);
        Ok(state)
    }
    fn example(&self, example: &str) -> Result<PathBuf> {
        let (name, file) = match example {
            "design" => ("AppUI", "OpenGraphiteUI.ogp"),
            "sample" => ("Sample", "SampleProject/OpenGraphiteSample.ogp"),
            _ => return Err("教材の種類が不正です。".into()),
        };
        let source = self.resources.join("Examples").join(name);
        let parent = self.support.join("Examples").join(&self.version);
        let target = parent.join(name);
        let project = target.join(file);
        if target.exists() {
            if !project.is_file() {
                return Err(
                    format!("編集用コピーに {file} がありません。{}", display(&target)).into(),
                );
            }
            return Ok(project);
        }
        fs::create_dir_all(&parent)?;
        let scratch = tempfile::tempdir_in(&parent)?;
        let pending = scratch.path().join(name);
        directory_copy(&source, &pending)?;
        Project::open(&pending.join(file))?;
        if let Err(error) = fs::rename(&pending, &target)
            && !project.is_file()
        {
            return Err(error.into());
        }
        Ok(project)
    }
    fn clear_design(&mut self) {
        self.candidate = None;
        self.displayed = None;
    }
    fn build_design(&mut self) -> Result<Value> {
        let project = &self
            .session
            .as_ref()
            .ok_or("プロジェクトがありません。")?
            .project;
        let root = tempfile::Builder::new()
            .prefix("OpenGraphite-UI-")
            .tempdir()?;
        let dir = root.path().join("Client");
        let data = project.build(&dir, true)?;
        if og_core::array(&data["diagnostics"])
            .iter()
            .any(|d| d["severity"] == "error")
        {
            return Err(Failure::response(data));
        }
        // This copy is loaded in an inspection-only window without IPC.
        fs::copy(self.resources.join("Client/check.js"), dir.join("shell.js"))?;
        let file = dir.join("index.html");
        // Keep the last known-good directory live through failed builds,
        // until the native host has finished loading a replacement.
        self.candidate = Some(root);
        Ok(json!({"file":display(&file)}))
    }

    pub fn dispatch(&mut self, r: &Value) -> Result<Value> {
        let op = text(r, "op");
        match op {
            "home" => Ok(self.home()),
            "font.prepare" => {
                let session = self
                    .session
                    .as_ref()
                    .ok_or("プロジェクトを開いてください。")?;
                let family = text(r, "family");
                if session.project.has_font(family)? {
                    return Ok(json!({"local":true}));
                }
                if r["download"] != true {
                    return Ok(json!({"local":false}));
                }
                Ok(json!({"source":og_preview::fetch_font(family)?}))
            }
            "preferences" => {
                let data = &r["value"];
                if !data.is_object() || serde_json::to_vec(data)?.len() > 4096 {
                    return Err("設定の内容が不正です。".into());
                }
                self.save(&[("preferences.json", data.clone())])?;
                Ok(data.clone())
            }
            "open" | "example" | "recent" | "create" => {
                let path = match op {
                    "example" => self.example(text(r, "example"))?,
                    "recent" => {
                        let path = text(r, "path");
                        if !og_core::array(&self.read("recent.json"))
                            .iter()
                            .any(|e| e["path"] == path)
                        {
                            return Err("最近使った項目が見つかりません。".into());
                        }
                        PathBuf::from(path)
                    }
                    _ => PathBuf::from(text(r, "path")),
                };
                if !path.is_absolute()
                    || !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("ogp"))
                {
                    return Err(".ogp ファイルを選択してください。".into());
                }
                let project = if op == "create" {
                    let mut args = Args::new("project create");
                    args.set(
                        "root",
                        if text(r, "root").is_empty() {
                            display(path.parent().ok_or("作成先を確認してください。")?)
                        } else {
                            text(r, "root").into()
                        },
                    );
                    args.set("output", display(&path));
                    Project::create(&args)?
                } else {
                    Project::open(&path)?
                };
                self.activate(project)
            }
            "close" => {
                self.controller.stop();
                self.session = None;
                self.clear_design();
                Ok(self.home())
            }
            "buildUI" => self.build_design(),
            "showUI" => {
                if let Some(dir) = &self.candidate
                    && display(&dir.path().join("Client/index.html")) == text(r, "file")
                {
                    self.displayed = self.candidate.take();
                }
                Ok(Value::Null)
            }
            "closeUI" => {
                self.clear_design();
                Ok(Value::Null)
            }
            command if command.starts_with("engine.") => {
                if command == "engine.render"
                    && !self
                        .session
                        .as_ref()
                        .is_some_and(|s| s.owns_preview(text(r, "url")))
                {
                    return Err("現在のプレビューに含まれない URL です。".into());
                }
                self.controller.dispatch(r)
            }
            _ => self
                .session
                .as_mut()
                .ok_or("プロジェクトを開いてください。")?
                .dispatch(r),
        }
    }
}
