use super::*;
use crate::{
    graph::{document_diagnostics, placement_diagnostics},
    html::Document,
    project::Card,
};
impl Project {
    pub fn check_document(&self, card: Card) -> Result<Vec<Value>> {
        self.document_checks(card, false)
    }

    fn document_checks(&self, card: Card, expand_pages: bool) -> Result<Vec<Value>> {
        let path = card.path(self)?;
        let html = self.source(&path)?;
        let doc = Document::parse(&html, &path);
        let mut diagnostics = document_diagnostics(&doc, &path, self, card);
        diagnostics.extend(css::Cascade::read(self, &path, &doc).diagnostics);
        // Only pages are exported. A master canvas may preview its own definitions.
        if expand_pages
            && !card.component
            && !failed(&diagnostics)
            && doc
                .elements
                .iter()
                .any(|e| component_link(e) || e.tag == "og-instance")
            && let Err(e) = self.static_html(&html, &path, false)
        {
            report_expansion_error(&mut diagnostics, e, &path);
        }
        Ok(diagnostics)
    }

    pub fn validate(&self) -> Result<Value> {
        let diagnostics = self.source_diagnostics(true)?;
        Ok(json!({"schemaVersion":SCHEMA,"valid":!failed(&diagnostics),"diagnostics":diagnostics}))
    }

    fn source_diagnostics(&self, expand_pages: bool) -> Result<Vec<Value>> {
        let mut diagnostics = array(&self.inspect()?["diagnostics"]).to_vec();
        let mut checked = HashSet::new();
        for card in self.cards() {
            let path = card.path(self)?;
            if !checked.insert((card.component, path.clone())) {
                continue;
            }
            match self.document_checks(card, expand_pages) {
                Ok(d) => diagnostics.extend(d),
                Err(e) => diagnostics.push(error("missing-html", e.message, path, None)),
            }
        }
        Ok(diagnostics)
    }
}

fn report_expansion_error(diagnostics: &mut Vec<Value>, failure: Failure, source: &Path) {
    if let Some(result) = failure.result {
        diagnostics.extend(array(&result["diagnostics"]).iter().cloned());
    } else {
        diagnostics.push(error(
            "component-build-failed",
            failure.message,
            source,
            None,
        ));
    }
}

use crate::html::{Element, Patch, patched};
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Master {
    file: PathBuf,
    html: String,
}
type Registry = BTreeMap<String, Master>;

pub(super) fn local_ref(doc: &Document, public: &Path, href: &str) -> Option<PathBuf> {
    if href.is_empty() || href.starts_with(['#', '?', '/']) || Url::parse(href).is_ok() {
        return None;
    }
    doc.local(public, href)
}
fn runtime(el: &Element) -> bool {
    el.tag == "script"
        && el
            .val("src")
            .split(['?', '#'])
            .next()
            .is_some_and(|src| src.split('/').next_back() == Some("OpenGraphite.runtime.js"))
}
fn component_link(el: &Element) -> bool {
    el.tag == "link"
        && el
            .val("rel")
            .eq_ignore_ascii_case("opengraphite-components")
}

impl Project {
    fn register(&self, path: &Path, registry: &mut Registry) -> Result<()> {
        let src = self.source(path)?;
        let doc = Document::parse(&src, path);
        for el in &doc.elements {
            let name = el.val("data-og-component");
            if name.is_empty()
                || el.tag == "og-instance"
                || !el
                    .children
                    .iter()
                    .any(|&i| doc.elements[i].tag == "template")
            {
                continue;
            }
            if !html::custom(&el.tag) {
                return Err(format!("Custom Element が必要です。 {name}").into());
            }
            let master = Master {
                file: path.into(),
                html: src[el.range()].to_owned(),
            };
            if registry
                .get(name)
                .is_some_and(|old| old.file != master.file || old.html != master.html)
            {
                return Err(format!("コンポーネントの定義が重複しています。 {name}").into());
            }
            registry.insert(name.to_string(), master);
        }
        Ok(())
    }

    fn registry(&self, doc: &Document) -> Result<Registry> {
        let mut registry = Registry::new();
        for el in doc.elements.iter().filter(|e| component_link(e)) {
            let path = doc
                .local(&self.public, el.val("href"))
                .ok_or("コンポーネントの参照先がローカルファイルではありません。")?;
            let path = self.resolve(&path)?;
            if !path.starts_with(&self.public)
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("html"))
            {
                return Err(
                    format!("コンポーネントの参照先が不正です。 {}", display(&path)).into(),
                );
            }
            self.register(&path, &mut registry)?;
        }
        Ok(registry)
    }

    /// Expand registered masters using Declarative Shadow DOM. Slot content is
    /// inserted only after rewriting component-relative URLs and master IDs.
    fn expand(
        &self,
        html: &str,
        page: &Path,
        registry: &Registry,
        stack: &mut Vec<String>,
        budget: &mut usize,
        depth: usize,
    ) -> Result<String> {
        let doc = Document::parse(html, page);
        let mut edits = Vec::<Patch>::new();
        let mut i = 0;
        while i < doc.elements.len() {
            let el = &doc.elements[i];
            if el.tag != "og-instance" || !el.has("data-og-component") {
                i += 1;
                continue;
            }
            let name = el.val("data-og-component");
            if depth >= 32 || stack.iter().any(|s| s == name) {
                return Err(Failure::diagnostic(error(
                    "component-expansion-cycle",
                    if depth >= 32 {
                        format!("コンポーネントの入れ子が 32 階層を超えています: {name}")
                    } else {
                        format!(
                            "component参照が循環しています: {} -> {name}",
                            stack.join(" -> ")
                        )
                    },
                    page,
                    Some(el.id()),
                )));
            }
            let master = registry.get(name).ok_or_else(|| {
                Failure::diagnostic(error(
                    "missing-component-master",
                    format!("component master が見つかりません: {name}"),
                    page,
                    Some(el.id()),
                ))
            })?;
            *budget = budget
                .checked_sub(master.html.len())
                .ok_or("コンポーネントの展開サイズが大きすぎます。")?;
            let template = Document::parse(&master.html, &master.file);
            let root = &template.elements[0];
            let prefix = if el.id().is_empty() {
                format!("{name}-instance")
            } else {
                el.id().into()
            };
            let mut patches = Vec::new();
            let mut first = true;
            let mut converted = false;
            for child in &template.elements {
                if child.tag == "template" && !converted {
                    patches.push(child.patch_attr(&master.html, "shadowrootmode", Some("open"))?);
                    let end = child.insertion(&master.html);
                    for attr in ["shadowrootclonable", "shadowrootserializable"] {
                        if !child.has(attr) {
                            patches.push((end..end, format!(" {attr}")))
                        }
                    }
                    converted = true;
                }
                if child.has("data-og-id") {
                    let id = if first || child.id() == "root" {
                        prefix.clone()
                    } else {
                        format!("{prefix}-{}", child.id())
                    };
                    patches.push(child.patch_attr(&master.html, "data-og-id", Some(&id))?);
                    first = false;
                }
                for key in [
                    "href",
                    "src",
                    "poster",
                    "action",
                    "data",
                    "formaction",
                    "xlink:href",
                ] {
                    // An instance URL is authored relative to the page, not the master.
                    if child.parent.is_none() && el.has(key) {
                        continue;
                    }
                    let href = child.val(key);
                    if let Some(path) = local_ref(&template, &self.public, href) {
                        let path = self.resolve(&path)?;
                        let value = relative_url(page.parent().unwrap(), &path, href)?;
                        patches.push(child.patch_attr(&master.html, key, Some(&value))?)
                    }
                }
            }
            // Match copyInstanceHostAttributes in OpenGraphite.runtime.js. The
            // static host also takes the wrapper's place in its parent's slot.
            let mut seen = HashSet::new();
            for attribute in &el.attrs {
                let key = attribute.name.as_str();
                if matches!(
                    key,
                    "data-og-id" | "data-og-internal-id" | "data-og-component"
                ) || !seen.insert(key)
                {
                    continue;
                }
                let val = attribute.value.as_str();
                let value = if key == "style" {
                    if val.is_empty() {
                        continue;
                    }
                    [root.val(key), val]
                        .into_iter()
                        .map(|s| s.trim_matches([' ', '\t', '\n', ';']))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("; ")
                } else {
                    val.to_string()
                };
                patches.push(root.patch_attr(&master.html, key, Some(&value))?)
            }
            // Light DOM belongs to the caller. Only the master's own template
            // can introduce a dependency on this instance's component name.
            let content = &html[el.inner()];
            let content = if doc.elements[i + 1..el.subtree_end]
                .iter()
                .any(|child| child.tag == "og-instance")
            {
                self.expand(content, page, registry, stack, budget, depth + 1)?
            } else {
                content.to_owned()
            };
            patches.push((root.close.start..root.close.start, content));
            let rendered = patched(&master.html, patches)?;
            stack.push(name.into());
            let expanded = self.expand(&rendered, page, registry, stack, budget, depth + 1)?;
            stack.pop();
            edits.push((el.range(), expanded));
            i = el.subtree_end;
        }
        patched(html, edits)
    }
    pub fn static_html(&self, source: &str, page: &Path, product: bool) -> Result<String> {
        self.expand_document(source, page, product, None)
    }

    // A component insertion also checks the expanded document for cycles.
    // That preflight keeps the containing canvas's own preview placements.
    pub(super) fn expand_document(
        &self,
        source: &str,
        page: &Path,
        product: bool,
        component: Option<&str>,
    ) -> Result<String> {
        let doc = Document::parse(source, page);
        let registry = self.registry(&doc)?;
        let mut edits = Vec::new();
        for e in &doc.elements {
            if component_link(e)
                || runtime(e)
                || (product && e.tag == "script" && e.val("src") == "./preview.js")
            {
                edits.push((e.range(), String::new()));
            }
        }
        let html = patched(source, edits)?;
        let base_url = doc.base(&self.public)?;
        let base = file_path(&base_url).unwrap_or_else(|_| page.to_path_buf());
        let page = if base_url.path().ends_with('/') {
            base.join("index.html")
        } else {
            base
        };
        let expanded = self.expand(
            &html,
            &page,
            &registry,
            &mut Vec::new(),
            &mut (64 * 1024 * 1024),
            0,
        )?;
        let output = Document::parse(&expanded, &page);
        let diagnostics = placement_diagnostics(&output, &page, component);
        if !diagnostics.is_empty() {
            return Err(Failure::response(json!({"diagnostics":diagnostics})));
        }
        let mut patches = Vec::new();
        let mut i = 0;
        while i < output.elements.len() {
            let e = &output.elements[i];
            if product && e.has("data-sample") {
                patches.push((e.range(), String::new()));
                i = e.subtree_end;
                continue;
            }
            if e.tag == "link"
                && e.val("rel").eq_ignore_ascii_case("stylesheet")
                && output
                    .local(&self.public, e.val("href"))
                    .and_then(|p| self.resolve(&p).ok())
                    .as_ref()
                    == Some(&self.library)
            {
                let dest = self.public.join(
                    self.library
                        .file_name()
                        .ok_or("CSS ファイル名が不正です。")?,
                );
                let href = relative_url(page.parent().unwrap(), &dest, e.val("href"))?;
                patches.push(e.patch_attr(&expanded, "href", Some(&href))?);
            }
            i += 1;
        }
        patched(&expanded, patches)
    }

    fn assets(&self, dir: &Path, product: bool, paths: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let file = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.')
                || name == "OpenGraphite.runtime.js"
                || product && name == "preview.js"
            {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(format!(
                    "出力元のシンボリックリンクを解決できません。 {}",
                    display(&file)
                )
                .into());
            }
            if kind.is_dir() {
                self.assets(&file, product, paths)?
            } else if kind.is_file()
                && file != self.library
                && !file.extension().is_some_and(|ext| {
                    ["html", "htm", "ogp"]
                        .iter()
                        .any(|x| ext.eq_ignore_ascii_case(x))
                })
            {
                paths.push(file)
            }
        }
        Ok(())
    }
    pub fn build(&self, dir: &Path, product: bool) -> Result<Value> {
        let output = og_storage::absolute(dir)?;
        if output.starts_with(&self.public)
            || self.public.starts_with(&output)
            || self.library.starts_with(&output)
            || self.file.starts_with(&output)
        {
            return Err("ソースの上にビルドできません。出力先を変更してください。".into());
        }
        let mut pages = Vec::new();
        let mut assets = Vec::new();
        let mut rendered = BTreeMap::<PathBuf, Arc<Vec<u8>>>::new();
        let mut diagnostics = Vec::new();
        let mut paths = Vec::new();
        self.assets(&self.public, product, &mut paths)?;
        paths.sort();
        paths.insert(0, self.library.clone());
        for file in paths {
            let library = file == self.library;
            let path = if library {
                PathBuf::from(
                    file.file_name()
                        .ok_or("CSS の参照先にファイル名がありません。")?,
                )
            } else {
                file.strip_prefix(&self.public)
                    .map_err(|_| "公開フォルダ外です。")?
                    .to_owned()
            };
            let Some(bytes) = self.read(&file)? else {
                diagnostics.push(warning(
                    "missing-css-library",
                    format!("CSS library が見つかりません: {}", display(&file)),
                    &file,
                    None,
                ));
                continue;
            };
            if rendered.insert(path.clone(), Arc::new(bytes)).is_some() {
                return Err(format!("出力先が重複しています。 {}", display(&path)).into());
            }
            assets.push(json!({"kind":if library{"css"}else{"asset"},"sourcePath":display(&file),"outputPath":display(&output.join(&path))}));
        }
        for card in self.cards().into_iter().filter(|card| !card.component) {
            let source = card.path(self)?;
            let path = source
                .strip_prefix(&self.public)
                .map_err(|_| "公開フォルダ外です。")?
                .to_owned();
            if !rendered.contains_key(&path) {
                let raw = self.source(&source)?;
                let html = match self.static_html(&raw, &source, product) {
                    Ok(s) => s,
                    Err(e) => {
                        report_expansion_error(&mut diagnostics, e, &source);
                        continue;
                    }
                };
                rendered.insert(path.clone(), Arc::new(html.into_bytes()));
            }
            let filename = text(card.data(self), "path");
            pages.push(json!({"id":card.data(self)["id"],"sourcePath":filename,"outputPath":display(&output.join(path))}));
        }
        if product {
            // Pages have already been expanded above.
            diagnostics.extend(self.source_diagnostics(false)?);
            if diagnostics.is_empty() {
                self.product(&mut rendered)?
            }
        }
        let built = !failed(&diagnostics) && (!product || diagnostics.is_empty());
        if built {
            fs::create_dir_all(&output)?;
            let workspace = Workspace::open(&output)?;
            workspace.recover()?;
            let mut changes = Vec::new();
            for (rel, bytes) in rendered {
                let path = workspace.resolve(&rel)?;
                if path != output.join(&rel) {
                    return Err("ビルド先のシンボリックリンクです。".into());
                }
                changes.push(Change::write(&path, Arc::unwrap_or_clone(bytes))?);
            }
            workspace.commit(&changes)?;
        }
        let result = json!({"schemaVersion":SCHEMA,"built":built,"outputURL":display(&output),"pages":pages,"assets":assets,"diagnostics":diagnostics});
        if built {
            Ok(result)
        } else {
            Err(Failure::response(result))
        }
    }
}
