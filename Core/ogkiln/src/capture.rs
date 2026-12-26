//! All three renderers consume the same immutable loopback snapshot. The
//! platform helpers only render, never open a project or write a caller's file.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use og_core::{
    Args, Card, Failure, Project, Result, SCHEMA, array, display, preview::PreviewSite, text,
};
use og_preview::{Cancel, Catalog, Engine, Worker};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
const MAX_EDGE: u64 = 32767;
const MAX_PIXELS: u64 = 33_554_432;

struct Renderer {
    worker: Option<Worker>,
    site: PreviewSite,
    diagnostics: Vec<Value>,
    actual: Value,
}
struct Image {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    measurement: Value,
}
fn dimensions(width: f64, height: f64) -> Result<(u32, u32)> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err("幅と高さには有限の正数が必要です。".into());
    }
    let (w, h) = (width.ceil() as u64, height.ceil() as u64);
    if w > MAX_EDGE || h > MAX_EDGE || w * h > MAX_PIXELS {
        return Err(format!("出力寸法 {w}x{h} が上限を超えています。").into());
    }
    Ok((w as u32, h as u32))
}
fn image_size(bytes: &[u8]) -> Result<(u32, u32)> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("PNG を取得できません。".into());
    }
    let pixel = |at| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    dimensions(pixel(16).into(), pixel(20).into())
}

impl Renderer {
    fn new(project: &Project, args: &Args) -> Result<Self> {
        let worker = match args.get("engine").unwrap_or("system") {
            "system" => None,
            name => Some(Worker::open(
                &Catalog::new(&og_storage::app_support()),
                Engine::parse(name)?,
                &Cancel::default(),
            )?),
        };
        Ok(Self {
            worker,
            site: PreviewSite::new(project)?,
            diagnostics: vec![],
            actual: Value::Null,
        })
    }
    fn render(&mut self, input: Value) -> Result<Image> {
        let mut output = if let Some(worker) = self.worker.as_mut() {
            worker.render(&input, &Cancel::default())?
        } else {
            og_preview::system_capture(&input)?
        };
        self.actual = output["actual"].take();
        for source in [
            &input["diagnostics"],
            &output["diagnostics"],
            &output["measurement"]["diagnostics"],
        ] {
            for message in array(source) {
                self.diagnostics.push(
                    json!({"severity":"warning","code":"preview-resource","message":message}),
                );
            }
        }
        let bytes = STANDARD
            .decode(text(&output, "image"))
            .map_err(|_| "画像データが不正です。")?;
        let (width, height) = image_size(&bytes)?;
        Ok(Image {
            bytes,
            width,
            height,
            measurement: output["measurement"].take(),
        })
    }
    fn page(&mut self, p: &Project, card: Card, args: &Args, node: Option<&str>) -> Result<Image> {
        let c = &card.data(p)["canvas"];
        let size = |s: &str, default| -> Result<f64> {
            Ok(args.float(s)?.or_else(|| c[s].as_f64()).unwrap_or(default))
        };
        let (width, height) = dimensions(size("width", 1440.)?, size("height", 1200.)?)?;
        let mut input=self.site.prepare(p,card,&json!({"width":width,"height":height,"language":args.get("language"),"theme":args.get("theme"),"webFonts":args.flag("web-fonts")}))?;
        input["fullPage"] = json!(node.is_some() || args.flag("full-page"));
        if let Some(key) = node {
            let key = key
                .strip_prefix("ogref:")
                .and_then(|s| s.rsplit(':').next())
                .unwrap_or(key);
            input["selection"] = json!([key]);
        }
        self.render(input)
    }
    fn crop(&mut self, image: Image, padding: f64) -> Result<Image> {
        let rect = &image.measurement["selected"][0]["rect"];
        let n = |key: &str| rect[key].as_f64().unwrap_or_default();
        let left = (n("x") - padding).floor().max(0.);
        let top = (n("y") - padding).floor().max(0.);
        let right = (n("x") + n("width") + padding)
            .ceil()
            .min(image.width.into());
        let bottom = (n("y") + n("height") + padding)
            .ceil()
            .min(image.height.into());
        if n("width") <= 0. || n("height") <= 0. || left >= right || top >= bottom {
            return Err("ノードが見つからないか表示範囲が空です。".into());
        }
        let (width, height) = dimensions(right - left, bottom - top)?;
        let frame = json!({"x":0,"y":0,"width":image.width,"height":image.height});
        let sheet = self.site.compose(
            width,
            height,
            left,
            top,
            vec![(frame, image.bytes)],
            &Value::Null,
        )?;
        let mut result = self.render(sheet)?;
        result.measurement = image.measurement;
        Ok(result)
    }

    fn canvas(&mut self, p: &Project, args: &Args) -> Result<(Image, Vec<Value>)> {
        let component = args.get("collection-id").is_some();
        if component && args.get("chapter-id").is_some() {
            return Err("章とコレクションは同時に選択できません。".into());
        }
        let (group_key, kind, segment) = if component {
            ("collections", "collection", "components")
        } else {
            ("chapters", "chapter", "pages")
        };
        let selected = args.get(&format!("{kind}-id"));
        let (index, group) = array(&p.manifest[group_key])
            .iter()
            .enumerate()
            .find(|(_, g)| {
                selected.map_or(g["isSidebarHidden"] != true, |name| {
                    g["id"] == name
                        || g["internalID"] == name
                        || name == format!("ogref:{kind}:{}", text(g, "internalID"))
                })
            })
            .ok_or("キャンバスのグループが見つかりません。")?;
        let cards = p
            .cards()
            .into_iter()
            .filter(|c| {
                c.component == component && c.group == index && c.data(p)["isCanvasHidden"] != true
            })
            .collect::<Vec<_>>();
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut pixels = 0;
        let marks = &group["annotations"];
        let references = array(&group["references"]);
        for (f, card) in cards
            .iter()
            .map(|c| (&c.data(p)["canvas"], true))
            .chain(array(marks).iter().map(|a| (&a["frame"], false)))
        {
            let v = |key: &str| f[key].as_f64().ok_or("キャンバスの範囲が不正です。");
            let (x, y, w, h) = (v("x")?, v("y")?, v("width")?, v("height")?);
            let (width, height) = dimensions(w, h)?;
            if card {
                pixels += u64::from(width) * u64::from(height)
            }
            if pixels > MAX_PIXELS {
                return Err("カードの総ピクセル数が上限を超えています。".into());
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + w);
            max_y = max_y.max(y + h);
        }
        // A stored reference frame is only a limit. Its upper-left corner is
        // known up front, but only the renderer knows the node's border box.
        for reference in references {
            let x = reference["x"].as_f64().ok_or("参照の X 座標が不正です。")?;
            let y = reference["y"].as_f64().ok_or("参照の Y 座標が不正です。")?;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        if references.is_empty() || (max_x > min_x && max_y > min_y) {
            dimensions(max_x - min_x, max_y - min_y)?;
        }
        let mut images = Vec::new();
        let mut pages = Vec::new();
        // A sheet always uses its authored dimensions, with the same
        // preview options as its references.
        let mut options = args.clone();
        for key in ["width", "height"] {
            options.options.remove(key);
        }
        options.flags.remove("full-page");
        for c in cards {
            let entry = c.data(p);
            let image = self.page(p, c, &options, None)?;
            images.push((entry["canvas"].clone(), image.bytes));
            let mut summary = json!({"segment":segment,"id":entry["id"],"path":entry["path"],"htmlURL":display(&c.path(p)?),"canvas":entry["canvas"]});
            summary[format!("{kind}ID")] = group["id"].clone();
            pages.push(summary);
        }
        for reference in references {
            let (source, node) = p.reference_target(text(reference, "referenceID"))?;
            let mut input=self.site.prepare(p,source,&json!({"target":node,"theme":args.get("theme"),"webFonts":args.flag("web-fonts"),"language":args.get("language")}))?;
            let (w, h) = dimensions(
                input["width"].as_f64().unwrap_or_default(),
                input["height"].as_f64().unwrap_or_default(),
            )?;
            pixels += u64::from(w) * u64::from(h);
            if pixels > MAX_PIXELS {
                return Err("参照を含むカードの総ピクセル数が上限を超えています。".into());
            }
            input["selection"] = json!([{"id":node}]);
            let image = self.render(input)?;
            let rect = &image.measurement["selected"][0]["rect"];
            if !rect.is_object() {
                return Err(
                    format!("参照 {} を描画できません。", text(reference, "referenceID")).into(),
                );
            }
            let rw = rect["width"].as_f64().unwrap_or_default();
            let rh = rect["height"].as_f64().unwrap_or_default();
            if rw <= 0. || rh <= 0. {
                return Err("参照要素に表示領域がありません。".into());
            }
            let scale = 1.0_f64
                .min(reference["width"].as_f64().unwrap_or_default() / rw)
                .min(reference["height"].as_f64().unwrap_or_default() / rh);
            let (width, height) = (rw * scale, rh * scale);
            let mut frame = reference.clone();
            frame["width"] = json!(width);
            frame["height"] = json!(height);
            max_x = max_x.max(reference["x"].as_f64().unwrap_or_default() + width);
            max_y = max_y.max(reference["y"].as_f64().unwrap_or_default() + height);
            frame["crop"] = json!({"rect":rect,"scroll":image.measurement["scroll"]});
            images.push((frame, image.bytes));
        }
        let (width, height) = dimensions(max_x - min_x, max_y - min_y)?;
        let sheet = self
            .site
            .compose(width, height, min_x, min_y, images, marks)?;
        Ok((self.render(sheet)?, pages))
    }
}

pub fn capture(args: &Args) -> Result<Value> {
    let path = match args.project.as_deref() {
        Some("current") => og_core::current_path()?,
        Some(path) => PathBuf::from(path),
        None => return Err(Failure::usage(".ogp のパスが必要です。")),
    };
    let out = og_storage::absolute(Path::new(args.need("output")?))?;
    if !out
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("png"))
    {
        return Err("PNG の出力先を指定してください。".into());
    }
    let kind = args.command.strip_prefix("screenshot ").unwrap_or_default();
    let loose = kind == "page"
        && path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("html") || s.eq_ignore_ascii_case("htm"));
    let p = if loose {
        Project::standalone(&path)?
    } else {
        Project::open(&path)?
    };
    let mut renderer = Renderer::new(&p, args)?;
    let mut data = json!({"schemaVersion":SCHEMA,"kind":kind,"outputPath":display(&out)});
    let image = match kind {
        "canvas" => {
            let (image, pages) = renderer.canvas(&p, args)?;
            data["pages"] = json!(pages);
            image
        }
        "page" | "node" => {
            let card = if loose { p.cards()[0] } else { p.target(args)? };
            data["pageURL"] = json!(display(&card.path(&p)?));
            if kind == "node" {
                let id = args.need("id")?;
                data["nodeID"] = json!(id);
                let image = renderer.page(&p, card, args, Some(id))?;
                renderer.crop(image, args.float("padding")?.unwrap_or(0.))?
            } else {
                if !loose {
                    data["pageID"] = card.data(&p)["id"].clone();
                }
                renderer.page(&p, card, args, None)?
            }
        }
        _ => {
            return Err(Failure::usage(
                "screenshot の対象は canvas、page または node です。",
            ));
        }
    };
    let parent = out.parent().ok_or("PNG の保存場所が不正です。")?;
    fs::create_dir_all(parent)?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    pending.write_all(&image.bytes)?;
    pending.persist(&out).map_err(|e| e.error)?;
    data["width"] = json!(image.width);
    data["height"] = json!(image.height);
    data["diagnostics"] = json!(renderer.diagnostics);
    if args.flag("details") || args.get("engine").is_some() {
        data["engine"] = renderer.actual;
    }
    if args.flag("details") {
        data["measurement"] = image.measurement;
    }
    Ok(data)
}
