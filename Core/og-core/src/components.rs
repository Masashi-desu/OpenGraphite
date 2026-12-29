//! Inserting a component is a document operation. The instance, dependencies
//! and (only when absent) public runtime are saved as a single undo step.
use super::*;
use crate::html::{Document, patched};

const RUNTIME: &str = include_str!("../../../public/OpenGraphite.runtime.js");

fn definitions<'a>(doc: &'a Document) -> Vec<&'a str> {
    doc.elements
        .iter()
        .filter(|el| {
            html::custom(&el.tag)
                && el.tag != "og-instance"
                && el
                    .children
                    .iter()
                    .any(|&i| doc.elements[i].tag == "template")
        })
        .map(|e| e.val("data-og-component"))
        .filter(|s| !s.is_empty())
        .collect()
}
impl Project {
    pub(super) fn component_list(&self) -> Result<Value> {
        let mut list = Vec::new();
        for card in self.cards().into_iter().filter(|c| c.component) {
            let path = card.path(self)?;
            let src = self.source(&path)?;
            let doc = Document::parse(&src, &path);
            for name in definitions(&doc) {
                list.push(json!({"component":name,"master":card.data(self)["internalID"],"path":card.data(self)["path"]}));
            }
        }
        Ok(json!({"components":list}))
    }
    pub(super) fn link_component_resources(
        &mut self,
        page: &Path,
        raw: &str,
        masters: &[PathBuf],
    ) -> Result<String> {
        let doc = Document::parse(raw, page);
        let mut links = String::new();
        let head = doc
            .elements
            .iter()
            .find(|e| e.tag == "head")
            .ok_or("部品を配置するには head 要素が必要です。")?;
        let mut known = HashSet::new();
        for el in doc.elements.iter().filter(|e| e.tag == "link") {
            if let Some(path) = doc
                .local(&self.public, el.val("href"))
                .and_then(|p| self.resolve(&p).ok())
            {
                known.insert((el.val("rel").to_owned(), path));
            }
        }
        for master in masters {
            for (rel, path) in [
                ("stylesheet", master.with_extension("css")),
                ("opengraphite-components", master.clone()),
            ] {
                if (rel == "stylesheet" && self.read(&path)?.is_none())
                    || !known.insert((rel.into(), path.clone()))
                {
                    continue;
                }
                let url = attr(&doc.local_href(&self.public, &path)?);
                links.push_str(&format!("    <link rel=\"{rel}\" href=\"{url}\">\n"));
            }
        }
        if !doc.elements.iter().any(|e| {
            e.tag == "script"
                && e.val("src")
                    .split(['?', '#'])
                    .next()
                    .is_some_and(|s| s.ends_with("OpenGraphite.runtime.js"))
        }) {
            let path = self.resolve(&self.public.join("OpenGraphite.runtime.js"))?;
            if self.read(&path)?.is_none() {
                self.stage(&path, Some(RUNTIME.as_bytes().to_vec()))?
            }
            let url = attr(&doc.local_href(&self.public, &path)?);
            links.push_str(&format!("    <script src=\"{url}\" defer></script>\n"));
        }
        if links.is_empty() {
            return Ok(raw.to_owned());
        }
        let pos = head.close.start;
        let line = raw[..pos].rfind('\n').map_or(pos, |n| n + 1);
        let at = if raw[line..pos].trim().is_empty() {
            line
        } else {
            pos
        };
        patched(raw, vec![(at..at, links)])
    }

    pub(super) fn insert_component(&mut self, card: Card, args: &Args) -> Result<Value> {
        let master = self.card(args.need("master")?, true)?;
        if master == card {
            return Err("自身のコンポーネント内には配置できません。".into());
        }
        let name = args.need("component")?;
        let path = card.path(self)?;
        let mut required = vec![master.path(self)?];
        let mut position = 0;
        while position < required.len() {
            let file = &required[position];
            let src = self.source(file)?;
            let doc = Document::parse(&src, file);
            if position == 0 && !definitions(&doc).contains(&name) {
                return Err("コンポーネント定義が見つかりません。".into());
            }
            for el in doc
                .elements
                .iter()
                .filter(|el| el.tag == "link" && el.val("rel") == "opengraphite-components")
            {
                let linked = self.resolve(
                    &doc.local(&self.public, el.val("href"))
                        .ok_or("参照パスが不正です。")?,
                )?;
                if linked == path || !linked.starts_with(&self.public) || required.len() > 1024 {
                    return Err("コンポーネントの依存関係を解決できません。".into());
                }
                if !required.contains(&linked) {
                    required.push(linked)
                }
            }
            position += 1;
        }
        let src = self.source(&path)?;
        let doc = Document::parse(&src, &path);
        let mut ids = doc.elements.iter().map(|e| e.id().to_string()).collect();
        let display_id = adopt::unused(&mut ids, name);
        let internal = uuid::Uuid::new_v4().simple().to_string();
        let mut op = args.clone();
        op.command = "node html insert".into();
        op.set("html",format!("<og-instance data-og-component=\"{}\" data-og-id=\"{}\" data-og-internal-id=\"{internal}\"></og-instance>",attr(name),attr(&display_id)));
        let mut result = self.edit(&op)?;
        let source = self.source(&path)?;
        let linked = self.link_component_resources(&path, &source, &required)?;
        let owner = card.component.then(|| text(card.data(self), "internalID"));
        self.expand_document(&linked, &path, false, owner)?;
        self.stage(&path, Some(linked.into_bytes()))?;
        result["instance"] = json!(internal);
        Ok(result)
    }
}
