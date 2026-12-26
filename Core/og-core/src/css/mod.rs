//! Inspect CSS without rewriting it. Candidate ranges always refer to a distinct
//! source. A project, linked or embedded winner can never be edited as a local one.
use super::*;
use crate::html::{Document, Element};
use std::{collections::BTreeSet, sync::Arc};
mod motion;
pub(crate) mod mutation;
pub mod selector;
pub mod syntax;
mod tree;
pub mod values;
use selector::Specificity;
use syntax::{Declaration, Rule, Sheet};
use values::{KNOWN, Values};

#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    pub kind: &'static str,
    pub text: String,
    pub scope: Option<usize>,
    pub order: usize,
    pub sheet: Arc<Sheet>,
}
impl Source {
    fn new(
        id: String,
        kind: &'static str,
        text: String,
        scope: Option<usize>,
        at: &[String],
    ) -> Self {
        let sheet = Arc::new(Sheet::parse(&text, at));
        Self {
            id,
            kind,
            text,
            order: 0,
            scope,
            sheet,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Candidate {
    pub source: usize,
    pub rule: usize,
    pub declaration: Declaration,
    pub selector: Arc<str>,
    pub specificity: Specificity,
    pub value: String,
    pub inherited: bool,
}

impl Candidate {
    fn rank(&self) -> (bool, Specificity, usize, usize) {
        (
            self.declaration.important,
            self.specificity,
            self.source,
            self.declaration.order,
        )
    }
    pub(crate) fn json(&self, key: &str, sources: &[Source]) -> Value {
        let source = sources.get(self.source);
        let (id, kind, order) = source.map_or(("<inline style>", "inline", i64::MAX), |s| {
            (s.id.as_str(), s.kind, s.order as i64)
        });
        let at = source.map_or(&[][..], |s| &s.sheet.rules[self.rule].at[..]);
        let at = at
            .iter()
            .map(|s| {
                let (name, prelude) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
                json!({"name":name.trim_start_matches('@'),"prelude":prelude.trim()})
            })
            .collect::<Vec<_>>();
        let Specificity(ids, classes, types) = self.specificity;
        json!({"sourceID":id,"sourceKind":kind,"sourceEditable":matches!(kind,"inline"|"companion"),
            "sourceOrder":self.declaration.order,"stylesheetOrder":order,"inherited":self.inherited,
            "property":key,"authoredProperty":self.declaration.name,"selector":&*self.selector,
            "important":self.declaration.important,"atRules":at,"specificity":{"ids":ids,"classes":classes,"types":types},"value":self.value})
    }
}

type Trace = BTreeMap<String, Vec<Arc<Candidate>>>;

/// A :root token table is normally shared by every node on a page. Fork
/// only at a custom property declaration and resolve against that scope.
#[derive(Clone, Default, Debug)]
struct Variables {
    values: Values,
    inherited: Trace,
}

fn inherit(candidate: &Arc<Candidate>) -> Arc<Candidate> {
    let mut value = Arc::clone(candidate);
    if !value.inherited {
        Arc::make_mut(&mut value).inherited = true;
    }
    value
}

#[derive(Default, Debug)]
pub struct Style {
    variables: Arc<Variables>,
    pub values: Values,
    pub authored: Values,
    pub trace: Trace,
    pub winners: BTreeMap<String, Arc<Candidate>>,
    pub incomplete: BTreeSet<String>,
    pub animated: bool,
}
impl Style {
    pub fn writable(&self, property: &str) -> bool {
        self.incomplete.is_empty() && (!self.animated || motion::control(property))
    }
    fn lookup(&self, key: &str) -> Option<&String> {
        if key.starts_with("--") {
            self.variables.values.get(key)
        } else {
            self.values.get(key)
        }
    }
    pub fn get(&self, k: &str) -> &str {
        self.lookup(k).map_or("", String::as_str)
    }
    pub fn resolved(&self) -> Value {
        let values = self.variables.values.iter().chain(
            self.values
                .iter()
                .filter(|(k, _)| KNOWN.contains(*k) || *k == "content-visibility"),
        );
        Value::Object(values.map(|(k, v)| (k.clone(), json!(v))).collect())
    }
    pub fn provenance(&self, sources: &[Source]) -> Value {
        let trace = self
            .variables
            .inherited
            .iter()
            .chain(self.trace.iter())
            .collect::<BTreeMap<_, _>>();
        Value::Object(
            trace
                .into_iter()
                .map(|(name, v)| {
                    (
                        name.clone(),
                        Value::Array(v.iter().map(|c| c.json(name, sources)).collect()),
                    )
                })
                .collect(),
        )
    }
    fn add(
        &mut self,
        source: usize,
        rule: usize,
        d: &Declaration,
        selector: &str,
        specificity: Specificity,
    ) {
        if !d.valid {
            if source == usize::MAX && KNOWN.contains(&d.name) {
                self.authored.insert(d.name.clone(), d.value.clone());
            }
            self.incomplete.insert(d.name.clone());
            return;
        }
        for (key, value) in values::expanded(&d.name, &d.value) {
            let c = Arc::new(Candidate {
                source,
                rule,
                declaration: d.clone(),
                selector: selector.into(),
                specificity,
                value,
                inherited: false,
            });
            if self
                .winners
                .get(&key)
                .is_none_or(|old| old.rank() <= c.rank())
            {
                self.winners.insert(key.clone(), c.clone());
            }
            self.trace.entry(key).or_default().push(c);
        }
    }
    fn compute(&mut self, parent: Option<&Style>) {
        if let Some(p) = parent {
            self.variables = Arc::clone(&p.variables);
            for (key, value) in &p.values {
                if values::inherited(key) && !self.winners.contains_key(key) {
                    self.values.insert(key.clone(), value.clone());
                    if let Some(w) = p.winners.get(key) {
                        self.winners.insert(key.clone(), inherit(w));
                    }
                }
            }
            for (key, trace) in &p.trace {
                if !key.starts_with("--") && values::inherited(key) && !self.trace.contains_key(key)
                {
                    self.trace
                        .insert(key.clone(), trace.iter().map(inherit).collect());
                }
            }
        }
        let mut local = None;
        for (key, c) in self.winners.iter().filter(|(key, _)| key.starts_with("--")) {
            local
                .get_or_insert_with(|| self.variables.values.clone())
                .insert(key.clone(), c.value.clone());
            let variables = Arc::make_mut(&mut self.variables);
            variables.values.remove(key);
            variables
                .inherited
                .insert(key.clone(), self.trace[key].iter().map(inherit).collect());
        }
        for (key, c) in &self.winners {
            if c.inherited {
                continue;
            }
            let decl = &c.declaration;
            if KNOWN.contains(key) {
                self.authored.insert(key.clone(), c.value.clone());
            }
            let custom = local.as_ref().unwrap_or(&self.variables.values);
            let Some(raw) = values::resolve(&decl.value, custom) else {
                self.incomplete.insert(key.clone());
                continue;
            };
            let invalid =
                raw != decl.value && !key.starts_with("--") && !values::valid(&decl.name, &raw);
            if invalid {
                self.incomplete.insert(key.clone());
            }
            let value = if invalid && decl.name == "flex-flow" {
                "initial".to_string()
            } else if &decl.name == key {
                raw.clone()
            } else {
                values::expanded(&decl.name, &raw)
                    .into_iter()
                    .find(|(name, _)| name == key)
                    .map_or_else(|| c.value.clone(), |(_, v)| v)
            };
            let semantic =
                syntax::unescape(syntax::strip_comments(&value).trim()).to_ascii_lowercase();
            let inherited = parent.and_then(|p| p.lookup(key)).map(String::as_str);
            let resolved = match semantic.as_str() {
                "inherit" => inherited.or_else(|| values::initial(key)),
                "unset" if values::inherited(key) => inherited.or_else(|| values::initial(key)),
                "initial" | "unset" => values::initial(key),
                "revert" | "revert-layer" => {
                    self.incomplete.insert(key.clone());
                    if values::inherited(key) {
                        inherited
                    } else {
                        None
                    }
                }
                _ if !key.starts_with("--")
                    && (semantic.contains("env(")
                        || semantic.contains("anchor(")
                        || semantic.contains("anchor-size(")
                        || invalid) =>
                {
                    None
                }
                _ => Some(value.as_str()),
            };
            if let Some(v) = resolved {
                let map = if key.starts_with("--") {
                    &mut Arc::make_mut(&mut self.variables).values
                } else {
                    &mut self.values
                };
                map.insert(key.clone(), v.to_owned());
            } else {
                self.incomplete.insert(key.clone());
            }
        }
    }
    fn defaults(&mut self, doc: &Document, i: usize) {
        let e = &doc.elements[i];
        let until = e.val("hidden").eq_ignore_ascii_case("until-found");
        let display = if e.has("hidden") && !until && e.tag != "embed" {
            "none"
        } else {
            default_display(doc, i)
        };
        self.values
            .entry("display".into())
            .or_insert_with(|| display.into());
        for key in [
            "position",
            "flex-direction",
            "visibility",
            "overflow-wrap",
            "grid-auto-columns",
            "grid-auto-rows",
            "grid-auto-flow",
            "grid-template-columns",
            "grid-template-rows",
            "grid-row",
            "grid-column",
        ] {
            self.values
                .entry(key.into())
                .or_insert_with(|| values::initial(key).unwrap().into());
        }
        self.values
            .entry("content-visibility".into())
            .or_insert_with(|| {
                if until {
                    "hidden".into()
                } else {
                    "visible".into()
                }
            });
    }
}

pub struct Cascade {
    pub sources: Vec<Source>,
    pub styles: Vec<Style>,
    pub diagnostics: Vec<Value>,
}
fn scoped(e: &Element) -> Vec<String> {
    let media = e.val("media").trim();
    if media.is_empty() || media.eq_ignore_ascii_case("all") {
        vec![]
    } else {
        vec![format!("@media {media}")]
    }
}
pub fn check_stylesheet(css: &str) -> Result<()> {
    let sheet = Sheet::parse(css, &[]);
    if !sheet.errors.is_empty() {
        return Err(format!("CSS を評価できません。{}", sheet.errors.join(", ")).into());
    }
    Ok(())
}
fn shadow(doc: &Document, i: usize) -> Option<usize> {
    doc.ancestors(i)
        .find(|&p| doc.elements[p].tag == "template")
        .and_then(|p| doc.elements[p].parent)
}
// Match authored and CSSOM media conditions using the same token stream.
// Quoted values are case-sensitive and operators must keep their boundaries.
fn media_key(source: &str) -> String {
    static TOKENS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[<>]=?|[=+*/:,()]|[^\s=+*/:,()<>"']+|["']"#,
        )
        .unwrap()
    });
    let text = syntax::strip_comments(source);
    let mut value = String::new();
    let mut after_atom = false;
    let mut after_operator = false;
    for token in TOKENS.find_iter(&text) {
        let s = token.as_str();
        match s {
            "(" => {
                if after_operator {
                    value.push(' ')
                }
                value.push('(');
            }
            ")" => {
                if value.ends_with(' ') {
                    value.pop();
                }
                value.push(')')
            }
            ":" | "," => {
                value.push_str(s);
                value.push(' ')
            }
            "=" | "<" | ">" | "<=" | ">=" | "+" | "*" | "/" => {
                if !value.is_empty() && !value.ends_with([' ', '(']) {
                    value.push(' ')
                }
                value.push_str(s);
                value.push(' ')
            }
            _ => {
                if after_atom {
                    value.push(' ')
                }
                let word = if s.starts_with(['\'', '"']) {
                    s.to_string()
                } else {
                    syntax::unescape(s).to_ascii_lowercase()
                };
                after_operator = matches!(word.as_str(), "and" | "or" | "not" | "only");
                value.push_str(&word);
                after_atom = true;
                continue;
            }
        }
        after_atom = s == ")";
        after_operator = false;
    }
    value.trim().to_string()
}
pub fn media_conditions(media: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    media
        .iter()
        .map(|s| media_key(s))
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect()
}
fn active(rule: &Rule, media: &[String]) -> Option<bool> {
    let mut unknown = false;
    for at in &rule.at {
        if let Some(query) = at.strip_prefix("@media") {
            let key = media_key(query);
            if key != "all" && !media.contains(&key) {
                return Some(false);
            }
        } else if !at.starts_with("@layer") {
            unknown = true
        }
    }
    (!unknown).then_some(true)
}
fn default_display(doc: &Document, i: usize) -> &'static str {
    let el = &doc.elements[i];
    match el.tag.as_str() {
        "head" | "area" | "base" | "basefont" | "datalist" | "link" | "meta" | "noembed"
        | "noframes" | "noscript" | "param" | "rp" | "style" | "title" | "script" | "template" => {
            "none"
        }
        "dialog" => {
            if el.has("open") {
                "block"
            } else {
                "none"
            }
        }
        "input" => {
            if el.val("type").eq_ignore_ascii_case("hidden") {
                "none"
            } else {
                "inline-block"
            }
        }
        "summary" => {
            if el.parent.is_some_and(|p| doc.elements[p].tag == "details") && el.type_index == 1 {
                "list-item"
            } else {
                "block"
            }
        }
        "slot" => "contents",
        "html" | "body" | "address" | "article" | "aside" | "blockquote" | "details" | "div"
        | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "header" | "hgroup"
        | "legend" | "main" | "menu" | "nav" | "ol" | "p" | "pre" | "search" | "section" | "ul"
        | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" => "block",
        "li" => "list-item",
        "table" => "table",
        "caption" => "table-caption",
        "colgroup" => "table-column-group",
        "col" => "table-column",
        "thead" => "table-header-group",
        "tbody" => "table-row-group",
        "tfoot" => "table-footer-group",
        "tr" => "table-row",
        "td" | "th" => "table-cell",
        "button" | "select" | "textarea" => "inline-block",
        _ => "inline",
    }
}

impl Cascade {
    pub fn read(project: &Project, path: &Path, doc: &Document) -> Self {
        let companion = path.with_extension("css");
        let mut diagnostics = Vec::new();
        let mut sources = Vec::new();
        let mut linked = HashSet::new();
        let mut shared_scope = None;
        let warn = |msg: String, p: &Path| warning("incomplete-css-provenance", msg, p, None);
        for (i, e) in doc.elements.iter().enumerate() {
            if !matches!(e.tag.as_str(), "style" | "link")
                || e.has("disabled")
                || !e.val("type").trim().is_empty()
                    && !e.val("type").trim().eq_ignore_ascii_case("text/css")
            {
                continue;
            }
            let at = scoped(e);
            let scope = shadow(doc, i);
            let index = doc.position(e.open.start);
            if e.tag == "style" {
                sources.push(Source::new(
                    format!("{}#style-{index}", doc.url),
                    "embedded",
                    doc.raw[e.inner()].to_owned(),
                    scope,
                    &at,
                ));
                continue;
            }
            if !e
                .val("rel")
                .split_ascii_whitespace()
                .any(|s| s.eq_ignore_ascii_case("stylesheet"))
            {
                continue;
            }
            let href = e.val("href");
            if href.trim().is_empty() {
                diagnostics.push(warn("stylesheet の href を解決できません。".into(), path));
                continue;
            }
            let Some(file) = doc.local(&project.public, href) else {
                diagnostics.push(warn(
                    format!("外部stylesheetはheadless source provenanceを読めません: {href}"),
                    path,
                ));
                continue;
            };
            let Ok(file) = project.resolve(&file) else {
                diagnostics.push(warn(
                    format!("stylesheetが許可root外を参照します: {}", display(&file)),
                    path,
                ));
                continue;
            };
            let Ok(source) = project.source(&file) else {
                diagnostics.push(warn(
                    format!("stylesheetを読み込めません: {}", display(&file)),
                    &file,
                ));
                continue;
            };
            let kind = if file == project.library {
                "project"
            } else if file == companion {
                "companion"
            } else {
                "linked"
            };
            if kind == "companion" {
                if shared_scope
                    .as_ref()
                    .is_some_and(|previous| previous != &at)
                {
                    diagnostics.push(warn(format!("同じeditable stylesheetが異なるlink media scopeで複数回参照され、単一source rangeを安全に編集できません: {}",display(&file)),&file));
                }
                shared_scope = Some(at.clone())
            }
            linked.insert(file.clone());
            sources.push(Source::new(
                format!("{}#link-{index}", as_uri(&file)),
                kind,
                source,
                scope,
                &at,
            ));
        }
        if companion == project.library {
            diagnostics.push(warn(
                "共有 CSS と同名 CSS の保存先が重複しています。".into(),
                &companion,
            ));
        }
        if !linked.contains(&project.library) {
            if let Ok(text) = project.source(&project.library) {
                sources.insert(
                    0,
                    Source::new(as_uri(&project.library), "project", text, None, &[]),
                );
            } else {
                diagnostics.push(warn("共有 CSS が見つかりません。".into(), &project.library));
            }
        }
        if companion != project.library
            && !linked.contains(&companion)
            && let Ok(text) = project.source(&companion)
        {
            sources.push(Source::new(
                as_uri(&companion),
                "companion",
                text,
                None,
                &[],
            ));
        }
        for (order, source) in sources.iter_mut().enumerate() {
            source.order = order;
            if !source.sheet.errors.is_empty() {
                diagnostics.push(warn(
                    format!(
                        "CSS source {} のwinnerを完全評価できません: {}",
                        source.id,
                        source.sheet.errors.join(", ")
                    ),
                    Path::new(&source.id),
                ))
            }
        }
        Self {
            sources,
            styles: Vec::new(),
            diagnostics,
        }
    }
    pub fn compute(&mut self, doc: &Document, media: &[String], scope: &[bool]) {
        let media = media_conditions(media);
        let activation = self
            .sources
            .iter()
            .map(|s| {
                s.sheet
                    .rules
                    .iter()
                    .map(|r| active(r, &media))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let has_keyframes = self.sources.iter().any(|s| s.sheet.keyframes);
        let projected = tree::projected(doc);
        let doc = projected.as_ref().map_or(doc, |(tree, _)| tree);
        let mut styles = Vec::<Style>::with_capacity(doc.elements.len());
        if projected.is_some() {
            styles.resize_with(doc.elements.len(), Style::default);
        }
        for position in 0..doc.elements.len() {
            let i = projected
                .as_ref()
                .map_or(position, |(_, order)| order[position]);
            let e = &doc.elements[i];
            let mut style = Style::default();
            if scope.get(i) == Some(&false) {
                if projected.is_none() {
                    styles.push(style)
                }
                continue;
            }
            let host = shadow(doc, i);
            for (si, source) in self.sources.iter().enumerate() {
                for (ri, rule) in source.sheet.rules.iter().enumerate() {
                    let enabled = activation[si][ri];
                    if enabled == Some(false) {
                        continue;
                    }
                    for selector in rule
                        .selectors
                        .iter()
                        .filter(|s| s.matches(doc, i, source.scope, host))
                    {
                        for d in &rule.declarations {
                            if enabled.is_none() {
                                style.incomplete.insert(d.name.clone());
                            } else {
                                style.add(si, ri, d, &selector.raw, selector.specificity)
                            }
                        }
                    }
                }
            }
            if let Some(a) = e.data("style") {
                if let Some(decls) =
                    syntax::declarations(&a.value, 0..a.value.len(), &mut 1_000_000_000)
                {
                    for d in decls {
                        style.add(
                            usize::MAX,
                            0,
                            &d,
                            "<inline style>",
                            Specificity(1_000_000, 0, 0),
                        );
                    }
                } else {
                    style.incomplete.insert("style".into());
                }
            }
            let parent = e.parent.map(|p| {
                if doc.elements[p].tag == "template" {
                    host.unwrap_or(p)
                } else {
                    p
                }
            });
            style.compute(parent.map(|p| &styles[p]));
            style.defaults(doc, i);
            style.animated = has_keyframes
                && syntax::list(style.get("animation-name"), b",")
                    .into_iter()
                    .any(|name| !matches!(name, "" | "none" | "initial" | "unset"));
            if projected.is_some() {
                styles[i] = style
            } else {
                styles.push(style)
            }
        }
        styles.truncate(scope.len());
        self.styles = styles;
    }
}
