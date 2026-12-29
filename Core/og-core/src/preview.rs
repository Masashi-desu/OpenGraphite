//! A read-only, loopback-only origin for a single project window. A random,
//! per-window capability and an immutable document snapshot are both required.
//! Neither the file system nor the editor RPC is exposed to the page.
use super::*;
use crate::{html::Document, project::Card};
use og_storage::digest;
use std::{
    collections::VecDeque,
    sync::{Arc, RwLock},
};
use uuid::Uuid;

mod inputs;
mod origin;
const INSTRUMENT: &str = include_str!("../../../Client/document.js");

#[derive(Clone)]
enum Asset {
    Text(Arc<[u8]>),
    Media {
        path: PathBuf,
        size: u64,
        modified: std::time::SystemTime,
    },
}
struct Snapshot {
    files: BTreeMap<String, Asset>,
    paths: HashSet<PathBuf>,
    main: String,
    web_fonts: bool,
}
type Slots = Arc<RwLock<BTreeMap<String, Snapshot>>>;

pub struct PreviewSite {
    prefix: String,
    slots: Slots,
    _origin: origin::Origin,
    order: VecDeque<String>,
}

impl PreviewSite {
    pub fn new(_project: &Project) -> Result<Self> {
        let slots = Slots::default();
        let token = format!("/{}/", Uuid::new_v4().simple());
        let origin = origin::Origin::start(token.clone(), Arc::clone(&slots))?;
        let prefix = format!("http://{}{token}", origin.address);
        Ok(Self {
            prefix,
            slots,
            _origin: origin,
            order: VecDeque::new(),
        })
    }

    pub fn owns(&self, url: &str) -> bool {
        let Some((id, file)) = url
            .strip_prefix(&self.prefix)
            .and_then(|s| s.split_once('/'))
        else {
            return false;
        };
        self.slots
            .read()
            .is_ok_and(|s| s.get(id).is_some_and(|slot| slot.main == file))
    }
    pub fn invalidate(&mut self, paths: &[PathBuf]) {
        if let Ok(mut slots) = self.slots.write() {
            slots.retain(|_, s| !paths.iter().any(|p| s.paths.contains(p)));
            self.order.retain(|k| slots.contains_key(k));
        }
    }
    pub fn prepare(&mut self, p: &Project, card: Card, r: &Value) -> Result<Value> {
        self.prepare_view(p, card, r, None)
    }
    pub(crate) fn prepare_view(
        &mut self,
        p: &Project,
        card: Card,
        r: &Value,
        monitor: Option<&mut og_storage::Monitor>,
    ) -> Result<Value> {
        let page = card.path(p)?;
        let raw = p.source(&page)?;
        let doc = Document::parse(&raw, &page);
        let data = card.data(p);
        let canvas = &data["canvas"];
        let size = |key: &str, default: u64| {
            r[key]
                .as_f64()
                .or_else(|| canvas[key].as_f64())
                .map_or(default, |n| n.round() as u64)
                .clamp(1, 32767)
        };
        let width = size("width", 1440);
        let height = size("height", 1200);
        let scale = r["scale"].as_f64().unwrap_or(1.0).clamp(0.5, 4.0);
        let context = r.get("context").unwrap_or(&canvas["previewContext"]);
        let language = text(r, "language");
        let theme = text(r, "theme");
        let web_fonts = r["webFonts"] == true;
        let config = json!({"webFonts":web_fonts,"card":data["internalID"],"component":card.component,"context":context,"language":language,"theme":theme,
            "target":text(r,"target"),"interaction":r["interaction"]==true,"width":width,"height":height,"scale":scale});
        let mut inputs = inputs::collect(p, &page, &doc, &config)?;
        if let Some(monitor) = monitor {
            for (file, stamp) in inputs.assets {
                monitor.track_asset(file, stamp)
            }
        }
        let name = inputs::url_path(p, &page)?;
        let fingerprint = digest(&serde_json::to_vec(&json!([
            config,
            inputs.stamp,
            INSTRUMENT.len()
        ]))?);
        let url = format!("{}{fingerprint}/{name}", self.prefix);
        let mut attrs = config;
        attrs["revision"] = json!(fingerprint);
        attrs["media"] = json!(inputs.media);
        attrs["source"] = json!(name);
        // Preserve authored paths across parser fixups (implicit html, body,
        // tbody, etc.). Only the in-memory preview of an unmarked node needs
        // this transient attribute. The observer consumes it into a WeakMap.
        let locator = format!("data-og-path-{}", &fingerprint[..12]);
        attrs["locator"] = json!(locator);
        let script_path = format!("{}{fingerprint}/_og/instrument.js", self.prefix);
        let argument = serde_json::to_string(&attrs)?
            .replace('<', "\\u003c")
            .replace('>', "\\u003e");
        let script = format!(
            r#"<script src="{}" data-configuration="{}"></script>"#,
            attr(&script_path),
            attr(&argument)
        );
        let mut changes = Vec::new();
        let pos = doc
            .elements
            .iter()
            .find(|e| e.tag == "head")
            .or_else(|| doc.elements.iter().find(|e| e.tag == "html"))
            .map(|e| e.open.end)
            .unwrap_or_else(|| doc.elements.first().map_or(0, |e| e.open.start));
        changes.push((pos..pos, script));
        // An author can omit an explicit link while editing a new document.
        // Resolve its companion in the preview without changing the saved HTML.
        let linked = doc
            .elements
            .iter()
            .filter(|e| e.tag == "link" && e.val("rel").eq_ignore_ascii_case("stylesheet"))
            .filter_map(|e| {
                doc.local(&p.public, e.val("href"))
                    .and_then(|f| p.resolve(&f).ok())
            })
            .collect::<HashSet<_>>();
        for path in [p.library.clone(), page.with_extension("css")] {
            if !linked.contains(&path) && inputs.files.contains_key(&relative(&p.root, &path)) {
                let key = inputs::url_path(p, &path)?;
                let offset = if path == p.library {
                    pos
                } else {
                    doc.elements
                        .iter()
                        .find(|e| e.tag == "head")
                        .map_or(pos, |e| e.close.start)
                };
                changes.push((
                    offset..offset,
                    format!(
                        "<link rel=\"stylesheet\" href=\"{}{fingerprint}/{}\">",
                        self.prefix,
                        attr(&key)
                    ),
                ));
            }
        }
        // Project-root URLs use the project's public directory, never the host's.
        let root = inputs::url_path(p, &p.public)?;
        let prefix = format!(
            "{}{fingerprint}/{}",
            self.prefix,
            root.trim_end_matches('/')
        );
        let css_prefix = prefix
            .replace('(', "%28")
            .replace(')', "%29")
            .replace('\'', "%27");
        for (name, file) in &mut inputs.files {
            if let Asset::Text(bytes) = file
                && name.to_ascii_lowercase().ends_with(".css")
                && let Ok(source) = std::str::from_utf8(bytes)
                && let Some(updated) = style_urls(source, &css_prefix)?
            {
                *bytes = Arc::from(updated.as_bytes());
            }
        }
        for (i, e) in doc.elements.iter().enumerate() {
            if !doc.stable_key(i)
                && !matches!(
                    e.tag.as_str(),
                    "html"
                        | "head"
                        | "body"
                        | "style"
                        | "title"
                        | "meta"
                        | "script"
                        | "link"
                        | "base"
                        | "template"
                )
            {
                changes.push(e.patch_attr(&raw, &locator, Some(&e.path))?);
            }
            for key in [
                "href",
                "src",
                "data",
                "poster",
                "action",
                "formaction",
                "xlink:href",
            ] {
                let original = e.val(key).trim();
                if rooted(original) {
                    changes.push(e.patch_attr(&raw, key, Some(&format!("{prefix}{original}")))?);
                }
            }
            for key in ["srcset", "imagesrcset"] {
                let srcset = e.val(key);
                let patches: Vec<_> = links::srcset_urls(srcset)
                    .into_iter()
                    .filter(|range| rooted(&srcset[range.clone()]))
                    .map(|range| (range.start..range.start, prefix.clone()))
                    .collect();
                if !patches.is_empty() {
                    changes.push(e.patch_attr(&raw, key, Some(&html::patched(srcset, patches)?))?)
                }
            }
            if e.tag == "style"
                && let Some(updated) = style_urls(&raw[e.inner()], &css_prefix)?
            {
                changes.push((e.inner(), updated));
            }
            if let Some(updated) = style_urls(e.val("style"), &css_prefix)? {
                changes.push(e.patch_attr(&raw, "style", Some(&updated))?);
            }
        }
        let html = html::patched(&raw, changes)?;
        inputs.files.insert(
            relative(&p.root, &page),
            Asset::Text(Arc::from(html.as_bytes())),
        );
        inputs.files.insert(
            "_og/instrument.js".into(),
            Asset::Text(Arc::from(INSTRUMENT.as_bytes())),
        );
        let relative_paths = inputs
            .paths
            .iter()
            .map(|path| relative(&p.root, path))
            .collect::<Vec<_>>();
        let mut slots = self
            .slots
            .write()
            .map_err(|_| "プレビューのロックに失敗しました。")?;
        slots.insert(
            fingerprint.clone(),
            Snapshot {
                files: inputs.files,
                paths: inputs.paths,
                main: name,
                web_fonts,
            },
        );
        self.order.retain(|k| k != &fingerprint);
        self.order.push_back(fingerprint.clone());
        while self.order.len() > 64 {
            if let Some(id) = self.order.pop_front() {
                slots.remove(&id);
            }
        }
        Ok(
            json!({"url":url,"webFonts":web_fonts,"revision":fingerprint,"card":data["internalID"],"width":width,"height":height,
            "scale":scale,"language":language,"theme":theme,"dependencies":relative_paths,"diagnostics":inputs.diagnostics}),
        )
    }
}
fn rooted(href: &str) -> bool {
    href.starts_with('/') && !href.starts_with("//")
}

/// Insert only the public prefix, keeping author's quoting, escapes and fragments.
fn style_urls(source: &str, prefix: &str) -> Result<Option<String>> {
    if source.is_empty() {
        return Ok(None);
    }
    let Some(references) = links::css_references(source) else {
        return Ok(None);
    };
    let patches: Vec<_> = references
        .into_iter()
        .filter(|r| rooted(&r.location))
        .map(|r| (r.range.start..r.range.start, prefix.to_owned()))
        .collect();
    if patches.is_empty() {
        Ok(None)
    } else {
        html::patched(source, patches).map(Some)
    }
}

/// A per-capture sheet. Each input is already a PNG from the selected browser.
/// Only the fixed annotation painter runs, independent of the source document.
impl PreviewSite {
    pub fn compose(
        &mut self,
        width: u32,
        height: u32,
        left: f64,
        top: f64,
        images: Vec<(Value, Vec<u8>)>,
        marks: &Value,
    ) -> Result<Value> {
        let mut files = BTreeMap::<String, Asset>::new();
        let mut placements = Vec::new();
        let mut hashes = Vec::new();
        for (index, (frame, png)) in images.into_iter().enumerate() {
            let file = format!("card-{index}.png");
            hashes.push(digest(&png));
            files.insert(file.clone(), Asset::Text(png.into()));
            placements.push(json!({"frame":frame,"file":file}));
        }
        let layout = json!({"x":left,"y":top,"marks":marks,"cards":placements});
        let revision = digest(&serde_json::to_vec(&json!([
            hashes, layout, width, height
        ]))?);
        let mut config =
            json!({"card":"canvas","revision":revision,"width":width,"height":height,"scale":1.0});
        let mut html = format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><script src="instrument.js" data-configuration="{}"></script><script src="marks.js"></script>
<style>*{{margin:0}}body{{overflow:hidden;background:#1b1b19}}</style></head><body><script>
const layout = {};"#,
            attr(&serde_json::to_string(&config)?),
            serde_json::to_string(&layout)?.replace('<', "\\u003c")
        );
        html.push_str(r#"
for (const {frame,file} of layout.cards) {
  const image = document.createElement("img");
  image.src = file;
  const box = document.createElement("div");
  Object.assign(box.style, {position:"absolute",overflow:"hidden",background:"white",
    left:(frame.x-layout.x)+"px",top:(frame.y-layout.y)+"px",width:frame.width+"px",height:frame.height+"px"});
  if (frame.crop) {
    const { x, y, scale } = OGMarks.referenceFrame(frame, frame.crop.rect, frame.crop.scroll);
    Object.assign(image.style, {position:"absolute",left:x+"px",top:y+"px",transformOrigin:"0 0",transform:"scale("+scale+")"});
  } else Object.assign(image.style, {display:"block",width:"100%",height:"100%"});
  box.append(image);
  document.body.append(box);
}
for (const item of OGMarks.ordered(layout.marks || [])) document.body.append(OGMarks.create(item,layout.x,layout.y));
</script></body></html>"#);
        files.insert(
            "instrument.js".into(),
            Asset::Text(Arc::from(INSTRUMENT.as_bytes())),
        );
        files.insert(
            "marks.js".into(),
            Asset::Text(Arc::from(
                include_bytes!("../../../Client/marks.js").as_slice(),
            )),
        );
        files.insert("canvas.html".into(), Asset::Text(html.into_bytes().into()));
        self.slots
            .write()
            .map_err(|_| "プレビューを作成できません。")?
            .insert(
                revision.clone(),
                Snapshot {
                    files,
                    paths: HashSet::new(),
                    main: "canvas.html".into(),
                    web_fonts: false,
                },
            );
        config["url"] = json!(format!("{}{revision}/canvas.html", self.prefix));
        Ok(config)
    }
}
