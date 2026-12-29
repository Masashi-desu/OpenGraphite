use super::*;
use crate::{
    css::{Cascade, Style},
    html::{Document, Element, custom},
    project::Card,
    vocabulary::*,
};

fn is_operational(e: &Element) -> bool {
    let t = e.tag.as_str();
    !NON_OPERATIONAL.contains(&t) && !matches!(t, "html" | "head" | "body")
}
fn mask_child(wrapper: &Element, child: &Element) -> bool {
    matches!(wrapper.val("data-og-icon-source"), "cdn" | "asset")
        && matches!(child.tag.as_str(), "i" | "span")
        && child.val("aria-hidden") == "true"
}
fn layout(style: &Style) -> &str {
    let display = style.get("display");
    if display
        .split_ascii_whitespace()
        .any(|s| matches!(s, "flex" | "inline-flex"))
    {
        if style.get("flex-direction").starts_with("column") {
            "vertical"
        } else {
            "horizontal"
        }
    } else if display
        .split_ascii_whitespace()
        .any(|s| matches!(s, "grid" | "inline-grid"))
    {
        "grid"
    } else {
        display
    }
}

pub struct Graph<'a, 'b> {
    pub doc: &'a Document<'b>,
    pub css: Cascade,
    pub refs: Vec<String>,
    pub boundaries: HashSet<usize>,
    pub diagnostics: Vec<Value>,
    pub path: PathBuf,
}
impl<'a, 'b> Graph<'a, 'b> {
    pub fn new(
        project: &Project,
        card: Card,
        doc: &'a Document<'b>,
        media: &[String],
    ) -> Result<Self> {
        Self::scoped(project, card, doc, media, |_, _, _| true)
    }

    pub fn selected<'s>(
        project: &Project,
        card: Card,
        doc: &'a Document<'b>,
        media: &[String],
        keys: impl Iterator<Item = &'s str>,
    ) -> Result<Self> {
        let keys = keys.filter(|s| !s.is_empty()).collect::<HashSet<_>>();
        Self::scoped(project, card, doc, media, |_, el, reference| {
            keys.contains(el.key()) || keys.contains(reference) || keys.contains(el.path.as_str())
        })
    }

    /// Parse every source and retain all references. Cascade only on the chosen
    /// subtrees (including media/SVG targets) and their inheritance chains.
    /// Matching still uses the complete DOM including siblings and ancestor combinators.
    pub fn scoped(
        project: &Project,
        card: Card,
        doc: &'a Document<'b>,
        media: &[String],
        include: impl Fn(usize, &Element, &str) -> bool,
    ) -> Result<Self> {
        let path = card.path(project)?;
        let mut css = Cascade::read(project, &path, doc);
        let root = doc
            .elements
            .iter()
            .position(|e| e.tag == "body")
            .or_else(|| doc.elements.iter().position(|e| e.tag == "html"));
        let boundaries = doc
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                (is_operational(e) && (e.parent == root || e.parent.is_none())).then_some(i)
            })
            .collect();
        let mut refs = Vec::new();
        for (i, el) in doc.elements.iter().enumerate() {
            refs.push(if doc.stable_key(i) {
                card.reference(project, Some(el.key()))
            } else {
                doc.session_ref(i)
            });
        }
        let mut scope = vec![false; doc.elements.len()];
        let mut end = 0;
        for (i, el) in doc.elements.iter().enumerate() {
            if i >= end && include(i, el, &refs[i]) {
                end = el.subtree_end
            }
            scope[i] = i < end;
        }
        for (i, el) in doc.elements.iter().enumerate().rev() {
            if scope[i]
                && let Some(parent) = el.parent
            {
                scope[parent] = true
            }
        }
        css.compute(doc, media, &scope);
        let mut diagnostics = document_diagnostics(doc, &path, project, card);
        diagnostics.extend(css.diagnostics.iter().cloned());
        Ok(Self {
            doc,
            css,
            refs,
            boundaries,
            diagnostics,
            path,
        })
    }
    pub fn lookup(&self, id: &str, display: bool) -> Result<usize> {
        let matching = |i: usize, e: &Element| {
            !id.is_empty() && (self.refs[i] == id || e.key() == id || (display && e.id() == id))
        };
        let mut hits = self
            .doc
            .elements
            .iter()
            .enumerate()
            .filter(|(i, e)| matching(*i, e));
        let (code, message) = match (hits.next(), hits.next()) {
            (Some((i, _)), None) => return Ok(i),
            (None, _) if id.starts_with("ogref-session:") => (
                "stale-node-reference",
                "参照先の文書が変更されています。".to_string(),
            ),
            (None, _) => (
                "missing-node",
                format!("data-og-internal-id \"{id}\" を持つノードが見つかりません。"),
            ),
            _ => (
                "duplicate-data-og-internal-id",
                format!("data-og-internal-id \"{id}\" が重複しています。"),
            ),
        };
        Err(self.failure(id, code, message))
    }
    pub fn failure(&self, id: &str, code: &str, msg: impl Into<String>) -> Failure {
        Failure::response(
            json!({"schemaVersion":SCHEMA,"updated":false,"path":display(&self.path),
            "diagnostics":[error(code,msg,&self.path,Some(id))]}),
        )
    }
    pub fn capabilities(&self, i: usize) -> (Vec<&'static str>, Value) {
        let e = &self.doc.elements[i];
        let t = e.tag.as_str();
        let native = NATIVE_CONTROL.contains(&t);
        let custom = custom(t) || custom(e.val("is"));
        let role = e
            .val("role")
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .find(|word| RECOGNIZED_ARIA_ROLES.contains(&word.as_str()));
        let link = matches!(t, "a" | "area") && e.has("href") || role.as_deref() == Some("link");
        let subtree = &self.doc.elements[i..e.subtree_end];
        let media = subtree.iter().any(|e| MEDIA.contains(&e.tag.as_str()));
        let svg = subtree.iter().any(|e| SVG.contains(&e.tag.as_str()));
        let mask = e
            .children
            .iter()
            .any(|&j| mask_child(e, &self.doc.elements[j]))
            || self.css.styles[i..e.subtree_end].iter().any(|s| {
                ["mask-image", "-webkit-mask-image"]
                    .iter()
                    .any(|k| !matches!(s.get(k), "" | "none"))
            });
        let boundary = self.boundaries.contains(&i);
        let style = &self.css.styles[i];
        let display = style.get("display");
        let mut evidence = json!({"isProjectResourceRoot":boundary && self.boundaries.len()==1,
            "isNativeControl":native,"isCustomElement":custom,"isLink":link,"hasDirectText":e.direct,
            "hasElementChildren":!e.children.is_empty(),"hasMediaContent":media,"hasSVGContent":svg,
            "hasMaskContent":mask,"resolvedDisplay":display});
        if let Some(r) = &role {
            evidence["ariaRole"] = json!(r)
        }
        let mut out = Vec::new();
        let editable = std::iter::once(i)
            .chain(self.doc.ancestors(i))
            .map(|idx| &self.doc.elements[idx])
            .find(|el| el.has("contenteditable"))
            .is_some_and(|el| matches!(el.val("contenteditable"), "" | "true" | "plaintext-only"));
        if e.can_receive() {
            out.push("receive-children")
        }
        if !NON_TEXT_EDITABLE.contains(&t)
            && !CONTROL_TEXT_CONTENT.contains(&t)
            && (e.direct
                || TEXT_SEMANTIC.contains(&t)
                || role.as_deref() == Some("textbox")
                || editable)
        {
            out.push("edit-text")
        }
        if link && e.has("href") {
            out.push("edit-link")
        }
        if media {
            out.push("edit-media")
        }
        if svg || mask || e.attrs.iter().any(|a| a.name.starts_with("data-og-icon-")) {
            out.push("edit-icon")
        }
        if native
            || role
                .as_deref()
                .is_some_and(|r| INTERACTIVE_ARIA_ROLES.contains(&r))
            || link && !e.has("href")
        {
            out.push("edit-control")
        }
        if !NON_OPERATIONAL.contains(&t) && !matches!(t, "head" | "html") {
            out.push("edit-layout")
        }
        if is_operational(e) && !boundary {
            let positioned = matches!(style.get("position"), "absolute" | "fixed");
            if positioned {
                out.push("drag-position")
            }
            if let Some(p) = e.parent
                && !matches!(self.css.styles[p].get("display"), "none" | "contents")
            {
                let parent = &self.doc.elements[p];
                let generic = parent.can_receive();
                let reorder = generic
                    || matches!(
                        (parent.tag.as_str(), t),
                        ("ol" | "ul" | "menu", "li")
                            | ("thead" | "tbody" | "tfoot", "tr")
                            | ("tr", "td" | "th")
                            | ("optgroup", "option")
                            | ("colgroup", "col")
                    );
                if generic {
                    out.push("group");
                    if !e.children.is_empty() && SAFE_UNGROUP_HOST.contains(&t) {
                        out.push("ungroup")
                    }
                }
                if !positioned
                    && !matches!(display, "none" | "contents")
                    && !e.foreign
                    && !parent.foreign
                    && reorder
                {
                    out.push("reorder-flow")
                }
            }
        }
        out.sort_unstable();
        (out, evidence)
    }
    pub fn rendering_indices(&self, i: usize) -> Vec<(&'static str, usize)> {
        let elements = &self.doc.elements;
        let mut result = Vec::new();
        let mut subtree = Vec::new();
        let mut j = i;
        while j < elements[i].subtree_end {
            let t = &elements[j];
            subtree.push(j);
            if i != j && (!t.id().is_empty() || !t.key().is_empty()) {
                j = t.subtree_end;
                continue;
            }
            j += 1;
        }
        let authored = |i: usize, k: &str| self.css.styles[i].authored.contains_key(k);
        let media = subtree
            .iter()
            .copied()
            .filter(|&j| matches!(elements[j].tag.as_str(), "img" | "video"))
            .collect::<Vec<_>>();
        if let Some(index) = media
            .iter()
            .copied()
            .find(|&j| authored(j, "object-fit"))
            .or_else(|| media.first().copied())
        {
            result.push(("media", index))
        }
        let svg = subtree
            .iter()
            .copied()
            .filter(|&j| {
                matches!(
                    elements[j].tag.as_str(),
                    "svg"
                        | "g"
                        | "path"
                        | "circle"
                        | "ellipse"
                        | "line"
                        | "polyline"
                        | "polygon"
                        | "rect"
                        | "use"
                )
            })
            .collect::<Vec<_>>();
        let deepest = |ids: &[usize], test: &dyn Fn(usize) -> bool| {
            ids.iter()
                .copied()
                .filter(|&j| test(j))
                .min_by_key(|&j| usize::MAX - elements[j].depth)
        };
        if let Some(index) = deepest(&svg, &|j| authored(j, "stroke-width"))
            .or_else(|| {
                deepest(&svg, &|j| {
                    self.css.styles[j].values.contains_key("stroke-width")
                })
            })
            .or_else(|| svg.iter().copied().find(|&j| elements[j].tag == "svg"))
            .or_else(|| svg.first().copied())
        {
            result.push(("svg", index))
        }
        let mask = deepest(&subtree, &|j| {
            j != i && (authored(j, "mask-image") || authored(j, "-webkit-mask-image"))
        });
        if let Some(index) = mask.or_else(|| {
            subtree.into_iter().find(|&j| {
                let e = &elements[j];
                e.parent == Some(i) && mask_child(&elements[i], e)
            })
        }) {
            result.push(("mask", index))
        }
        result
    }

    pub fn relation(&self, i: usize, j: usize) -> (String, String) {
        let mut pieces = Vec::new();
        let mut k = j;
        while k != i {
            let e = &self.doc.elements[k];
            let part = if self
                .doc
                .siblings(k)
                .iter()
                .filter(|&&idx| self.doc.elements[idx].tag == e.tag)
                .count()
                > 1
            {
                format!("{}:nth-of-type({})", e.tag, e.type_index)
            } else {
                e.tag.clone()
            };
            pieces.push(part);
            let Some(p) = e.parent else { break };
            k = p;
        }
        let suffix = pieces
            .into_iter()
            .rev()
            .map(|part| format!(" > {part}"))
            .collect::<String>();
        let preferred = |index: usize, wrapper: bool| {
            let e = &self.doc.elements[index];
            if self.doc.unique("id", e.val("id")) {
                return e.selector.clone();
            }
            for name in ["data-og-internal-id", "data-og-id"] {
                let value = e.val(name);
                if (wrapper || name == "data-og-internal-id") && self.doc.unique(name, value) {
                    return Some(format!("[{name}=\"{value}\"]"));
                }
            }
            None
        };
        let write = preferred(j, false)
            .or_else(|| preferred(i, true).map(|s| format!("{s}{suffix}")))
            .unwrap_or_default();
        (format!(":scope{suffix}"), write)
    }
    fn rendering(&self, i: usize) -> Value {
        Value::Array(self.rendering_indices(i).into_iter().map(|(kind,j)|{
            let e=&self.doc.elements[j];
            let style=&self.css.styles[j];
            let (rel,write)=self.relation(i,j);
            let relation=if i==j{"self"}else if e.parent==Some(i){"direct-child"}else{"descendant"};
            let mut item=json!({"kind":kind,"relation":relation,"relationSelector":rel,"writeSelector":write,"tagName":e.tag,
                "authoredValues":{},"resolvedValues":{},"sourceTrace":{}});
            if !e.key().is_empty(){item["targetInternalID"]=json!(e.key())}
            let keys:&[&str]=match kind{"svg"=>&["stroke-width"],"media"=>&["object-fit"],_=>&["mask-image","-webkit-mask-image"]};
            for &key in keys{
                if let Some(v)=style.authored.get(key){item["authoredValues"][key]=json!(v)}
                if let Some(v)=style.values.get(key){item["resolvedValues"][key]=json!(v)}
                if let Some(v)=style.trace.get(key){item["sourceTrace"][key]=Value::Array(v.iter().map(|c|c.json(key,&self.css.sources)).collect())}
            }
            item
        }).collect())
    }
    pub fn node(&self, i: usize) -> Value {
        self.describe(i, true)
    }
    pub fn panel_node(&self, i: usize) -> Value {
        self.describe(i, false)
    }
    fn describe(&self, i: usize, trace: bool) -> Value {
        let e = &self.doc.elements[i];
        let style = &self.css.styles[i];
        let status = match (e.id().is_empty(), e.key().is_empty()) {
            (true, true) => "none",
            (false, false) => "complete",
            _ => "partial",
        };
        let mut attrs = serde_json::Map::new();
        for a in &e.attrs {
            attrs.entry(&a.name).or_insert_with(|| json!(a.value));
        }
        let (caps, evidence) = self.capabilities(i);
        let mut node = json!({"id":e.id(),"internalID":e.key(),"reference":self.refs[i],
            "annotationStatus":status,"referenceStability":if self.doc.stable_key(i){"stable"}else{"session"},
            "locator":self.doc.locator(i),"tagName":e.tag,"capabilities":caps,"capabilityEvidence":evidence,"layout":layout(style),
            "cssVariables":style.authored,"hasIncompleteCSSProvenance":!self.css.diagnostics.is_empty()||!style.writable("display"),
            "hidden":e.has("hidden"),"locked":e.val("data-og-locked")=="true","depth":e.depth,"attributes":attrs});
        node["renderingTargets"] = self.rendering(i);
        node["cssResolvedValues"] = style.resolved();
        if trace {
            node["cssSourceTrace"] = style.provenance(&self.css.sources);
        }
        for (key, attr) in [("legacyTypeHint", "data-og-type"), ("role", "role")] {
            if !e.val(attr).is_empty() {
                node[key] = json!(e.val(attr))
            }
        }
        if let Some(parent) = e.parent {
            node["parentReference"] = json!(self.refs[parent])
        }
        if let Some(id) = self
            .doc
            .ancestors(i)
            .map(|n| self.doc.elements[n].id())
            .find(|id| !id.is_empty())
        {
            node["parentID"] = json!(id)
        }
        if !e.content.is_empty() {
            node["textContent"] = json!(e.content)
        }
        node
    }
    pub fn data(&self, media: &[String]) -> Value {
        let mut graph = json!({"schemaVersion":SCHEMA,"pageURL":display(&self.path),
            "diagnostics":self.diagnostics,"hasIncompleteCSSProvenance":!self.css.diagnostics.is_empty()||self.css.styles.iter().any(|s|!s.incomplete.is_empty()),"activeMediaQueries":css::media_conditions(media)});
        graph["nodes"] = Value::Array((0..self.doc.elements.len()).map(|i| self.node(i)).collect());
        graph
    }
}

/// A placement can only refer to one independent node on this component
/// canvas. Reject dangling or recursive references before a structural edit
/// is saved, including when an edit removes the referenced node.
pub(super) fn placement_diagnostics(
    doc: &Document,
    path: &Path,
    component: Option<&str>,
) -> Vec<Value> {
    let mut placements = doc
        .elements
        .iter()
        .filter(|e| e.tag == "og-placement")
        .peekable();
    if placements.peek().is_none() {
        return Vec::new();
    }
    let mut sources = BTreeMap::new();
    let mut containers = HashSet::new();
    for (i, e) in doc.elements.iter().enumerate() {
        if e.tag == "og-placement" {
            containers.insert(i);
            containers.extend(doc.ancestors(i));
        } else if !e.key().is_empty() && doc.stable_key(i) {
            sources.insert(e.key(), i);
        }
    }
    let mut diagnostics = Vec::new();
    for host in placements {
        let node = host.val("data-og-source-node-internal-id");
        let owner = host.val("data-og-source-component-internal-id");
        let (code, message) = match component {
            None => (
                "component-placement-outside-collection",
                "og-placement は Components だけに配置できます。",
            ),
            Some(id) if owner != id || owner.is_empty() => (
                "component-placement-wrong-component",
                "同じ部品キャンバスの内部 ID を指定してください。",
            ),
            _ => match sources.get(node) {
                None => (
                    "component-placement-missing-source",
                    "参照先の要素がないか、内部 ID が一意ではありません。",
                ),
                Some(&i)
                    if containers.contains(&i)
                        || doc
                            .ancestors(i)
                            .any(|j| doc.elements[j].tag == "og-placement") =>
                {
                    (
                        "component-placement-nested-source",
                        "配置を含む要素や配置の内部は参照できません。",
                    )
                }
                _ => continue,
            },
        };
        let label = if host.id().is_empty() {
            host.key()
        } else {
            host.id()
        };
        diagnostics.push(error(
            code,
            format!("{message} ({owner} / {node})"),
            path,
            (!label.is_empty()).then_some(label),
        ));
    }
    diagnostics
}

pub fn document_diagnostics(
    doc: &Document,
    path: &Path,
    project: &Project,
    card: Card,
) -> Vec<Value> {
    let mut diagnostics = doc.diagnostics.clone();
    let component = card
        .component
        .then(|| text(card.data(project), "internalID"));
    diagnostics.extend(placement_diagnostics(doc, path, component));
    const IDS: [&str; 2] = ["data-og-id", "data-og-internal-id"];
    for e in &doc.elements {
        for name in IDS {
            let value = e.val(name).trim();
            if !value.is_empty() && e.data(name).is_some_and(|a| a.unresolved) {
                diagnostics.push(error(&format!("unresolved-{name}-character-reference"),
                    format!("{name} \"{value}\" はHTML character referenceのsemantic valueを確定できないため参照identityとして使用できません。"),
                    path,(!e.id().is_empty()).then(||e.id())));
            }
        }
    }
    for name in IDS {
        let mut seen = HashSet::new();
        for el in &doc.elements {
            let value = el.val(name).trim();
            if !value.is_empty() && !doc.unique(name, value) && seen.insert(value) {
                diagnostics.push(error(
                    &format!("duplicate-{name}"),
                    format!("{name} \"{value}\" が重複しています。"),
                    path,
                    if name == "data-og-id" {
                        Some(value)
                    } else {
                        el.data("data-og-id").map(|a| a.value.as_str())
                    },
                ));
            }
        }
    }
    diagnostics
}
impl Project {
    pub fn query(&self, args: &Args) -> Result<Value> {
        let card = self.target(args)?;
        let path = card.path(self)?;
        let bytes = self.source(&path)?;
        let doc = Document::parse(&bytes, &path);
        let media = args.all("active-media");
        let graph = Graph::new(self, card, &doc, media)?;
        if args.command == "page graph" {
            return Ok(graph.data(media));
        }
        if args.command == "node get" {
            let i = graph.lookup(args.need("id")?, true)?;
            let mut result = json!({"path":display(&path),"diagnostics":graph.diagnostics,"schemaVersion":SCHEMA,"updated":false});
            result["node"] = graph.node(i);
            return Ok(result);
        }
        let mut query = json!({"capabilities":args.all("capability")});
        for (k, key) in [
            ("id-contains", "idContains"),
            ("text-contains", "textContains"),
            ("type", "type"),
            ("tag", "tag"),
            ("role", "role"),
        ] {
            if let Some(value) = args.get(k) {
                query[key] = json!(value)
            }
        }
        let mut data = json!({"schemaVersion":SCHEMA,"pageURL":display(&path),"diagnostics":graph.diagnostics,"query":query});
        data["nodes"] = Value::Array(
            doc.elements
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    if args.get("id-contains").is_some_and(|word| {
                        ![e.id(), e.val("id"), &graph.refs[i]]
                            .iter()
                            .any(|s| s.to_lowercase().contains(&word.to_lowercase()))
                    }) || args.get("type").is_some_and(|s| e.val("data-og-type") != s)
                        || args
                            .get("tag")
                            .is_some_and(|s| !s.eq_ignore_ascii_case(&e.tag))
                        || args.get("role").is_some_and(|s| e.val("role") != s)
                        || args
                            .get("text-contains")
                            .is_some_and(|s| !e.content.to_lowercase().contains(&s.to_lowercase()))
                        || args
                            .all("capability")
                            .iter()
                            .any(|s| !graph.capabilities(i).0.contains(&s.as_str()))
                    {
                        None
                    } else {
                        Some(graph.node(i))
                    }
                })
                .collect(),
        );
        Ok(data)
    }
}
