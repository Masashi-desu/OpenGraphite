//! Canvas-only state never enters page HTML, CSS or the public runtime.
use super::*;
use crate::project::{Card, keys};
use uuid::Uuid;

fn coordinate(v: &Value, min: f64, max: f64) -> Result<Value> {
    let n = v
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or("座標には有限の数値が必要です。")?;
    if n < min || n > max {
        return Err(format!("座標または寸法が許容範囲外です。{min} ～ {max}").into());
    }
    Ok(number(n))
}
fn frame(item: &mut Value, src: &Value, new: bool) -> Result<()> {
    for key in ["x", "y", "width", "height"] {
        if new || src.get(key).is_some() {
            let min = if matches!(key, "width" | "height") {
                1.0
            } else {
                -1_000_000.0
            };
            item[key] = coordinate(&src[key], min, 1_000_000.0)?
        }
    }
    Ok(())
}
fn color(s: &str) -> Result<Value> {
    if !s.starts_with('#')
        || !matches!(s.len(), 7 | 9)
        || !s[1..].bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("色は #RRGGBB または #RRGGBBAA で指定してください。".into());
    }
    Ok(json!(s))
}
fn pen_strokes(src: &Value) -> Result<Value> {
    let mut strokes = Vec::new();
    let mut total = 0;
    for stroke in array(src) {
        let mut points = Vec::new();
        for p in array(&stroke["points"]) {
            let mut point =
                json!({"x":coordinate(&p["x"],-1e6,1e6)?,"y":coordinate(&p["y"],-1e6,1e6)?});
            for k in ["tiltX", "tiltY", "pressure"] {
                if p.get(k).is_some() {
                    point[k] = coordinate(&p[k], if k == "pressure" { 0.0 } else { -1.0 }, 1.0)?
                }
            }
            points.push(point);
            total += 1;
            if total > 1_000_000 {
                return Err("ストロークが長すぎます。".into());
            }
        }
        if points.is_empty() {
            return Err("描画点がありません。".into());
        }
        let device = match text(stroke, "inputDevice") {
            "pen" => "pen",
            "touch" => "touch",
            _ => "mouse",
        };
        strokes.push(json!({"color":color(text(stroke,"color"))?,"lineWidth":coordinate(&stroke["lineWidth"],0.1,256.)?,"inputDevice":device,"points":points}));
    }
    if strokes.is_empty() {
        return Err("ストロークがありません。".into());
    }
    Ok(Value::Array(strokes))
}
fn fields(src: &Value) -> Result<Value> {
    let map = src
        .as_object()
        .ok_or("モックはキーと文字列の組で指定してください。")?;
    if map
        .iter()
        .any(|(key, value)| key.trim().is_empty() || !value.is_string())
    {
        return Err("不正なモックです。".into());
    }
    Ok(src.clone())
}
/// Validate persisted values without repairing or rewriting them. The editor
/// cannot safely draw a sheet with a non-finite frame or a dangling shape.
pub(super) fn check_item(list: &str, item: &Value) -> Result<()> {
    let bounds = match list {
        "guides" => {
            if !matches!(text(item, "orientation"), "vertical" | "horizontal") {
                return Err("ガイドの向きが不正です。".into());
            }
            coordinate(&item["position"], -1e6, 1e6)?;
            return Ok(());
        }
        "references" => {
            let parts: Vec<_> = text(item, "referenceID").split(':').collect();
            if !matches!(parts[..], ["ogref", "node" | "component-node", _, _, _])
                || parts.contains(&"")
            {
                return Err("参照 ID が不正です。".into());
            }
            item
        }
        "annotations" => {
            match text(item, "kind") {
                "stickyNote" => {
                    if item.get("text").is_some_and(|v| !v.is_string()) {
                        return Err("付箋の本文が不正です。".into());
                    }
                    if let Some(size) = item.get("fontSize") {
                        coordinate(size, 8., 128.)?;
                    }
                }
                "ink" => {
                    pen_strokes(&item["strokes"])?;
                }
                _ => return Err("注釈の種類が不正です。".into()),
            }
            &item["frame"]
        }
        _ => {
            let canvas = &item["canvas"];
            if let Some(m) = canvas.get("previewContext") {
                if !m.is_object() {
                    return Err("プレビューの設定が不正です。".into());
                }
                if let Some(f) = m.get("fieldMocks") {
                    fields(f)?;
                }
                if let Some(states) = m.get("placementMocks") {
                    for v in states
                        .as_object()
                        .ok_or("配置モックの形式が不正です。")?
                        .values()
                    {
                        fields(v)?;
                    }
                }
            }
            canvas
        }
    };
    for key in ["x", "y"] {
        coordinate(&bounds[key], -1e6, 1e6)?;
    }
    let maximum = if matches!(list, "pages" | "components") {
        32767.0
    } else {
        1e6
    };
    for key in ["width", "height"] {
        coordinate(&bounds[key], 1.0, maximum)?;
    }
    Ok(())
}
fn group_keys(src: &Value) -> Result<(&'static str, &'static str)> {
    match text(src, "segment") {
        "pages" => Ok(keys(false)),
        "components" => Ok(keys(true)),
        _ => Err("キャンバスの種類が不正です。".into()),
    }
}

impl Project {
    pub(crate) fn by_key(&self, key: &str) -> Result<Card> {
        self.cards()
            .into_iter()
            .find(|c| c.data(self)["internalID"] == key)
            .ok_or_else(|| "配置が見つかりません。".into())
    }
    /// Resolve the complete project, placement and node identity before
    /// recording a reference or producing a canvas capture.
    pub fn reference_target<'a>(&self, reference: &'a str) -> Result<(Card, &'a str)> {
        let parts = reference.split(':').collect::<Vec<_>>();
        let ["ogref", "node" | "component-node", _, placement, node] = parts[..] else {
            return Err("安定した要素の参照 ID が必要です。".into());
        };
        let card = self.by_key(placement)?;
        if node.is_empty() || card.reference(self, Some(node)) != reference {
            return Err("参照元のグループまたは配置が一致しません。".into());
        }
        let path = card.path(self)?;
        let source = self.source(&path)?;
        let document = html::Document::parse(&source, &path);
        if !document
            .elements
            .iter()
            .enumerate()
            .any(|(i, e)| e.key() == node && document.stable_key(i))
        {
            return Err("参照元の要素が存在しないか、ID が一意ではありません。".into());
        }
        Ok((card, node))
    }
    pub(crate) fn canvas_event(&mut self, request: &Value) -> Result<Value> {
        let op = text(request, "action");
        let (containers, items) = group_keys(request)?;
        let group_id = text(request, "group");
        let id = text(request, "id");
        let src = &request["value"];
        let new_id = || Uuid::new_v4().simple().to_string();
        if op == "newGroup" {
            let title = text(src, "title").trim();
            if title.is_empty() {
                return Err("グループ名を入力してください。".into());
            }
            let internal = new_id();
            let mut used = array(&self.manifest[containers])
                .iter()
                .map(|g| text(g, "id").to_owned())
                .collect();
            let name = adopt::unused(&mut used, title);
            if self.manifest[containers].is_null() {
                self.manifest[containers] = json!([])
            }
            self.manifest[containers]
                .as_array_mut()
                .ok_or("グループが不正です。")?
                .push(json!({"id":name,"title":title,"internalID":internal,items:[]}));
            self.write_manifest()?;
            return Ok(json!({"group":internal}));
        }
        let gi = array(&self.manifest[containers])
            .iter()
            .position(|g| g["internalID"] == group_id)
            .ok_or("キャンバスが見つかりません。")?;
        if op == "erase" {
            let changed = ink::erase(&mut self.manifest[containers][gi], src)?;
            if changed != 0 {
                self.write_manifest()?
            }
            return Ok(json!({"changed":changed}));
        }
        if op == "updateCard" {
            let card = self.by_key(id)?;
            if card.keys().1 != items || card.group != gi {
                return Err("選択中の配置が異なります。".into());
            }
            let entry = card.data_mut(self);
            if let Some(v) = src["title"].as_str() {
                entry["title"] = json!(v.trim())
            }
            if let Some(v) = src["isCanvasHidden"].as_bool() {
                entry["isCanvasHidden"] = json!(v)
            }
            let canvas = &mut entry["canvas"];
            frame(canvas, src, false)?;
            if let Some(v) = src["name"].as_str() {
                canvas["name"] = json!(v)
            }
            if let Some(m) = src.get("fieldMocks") {
                canvas["previewContext"]["fieldMocks"] = fields(m)?
            }
            if let Some(m) = src.get("placementMocks") {
                for v in m
                    .as_object()
                    .ok_or("配置モックの形式が不正です。")?
                    .values()
                {
                    fields(v)?;
                }
                canvas["previewContext"]["placementMocks"] = m.clone();
            }
            self.write_manifest()?;
            return Ok(json!({"card":id}));
        }
        if op == "showGroup" {
            let visible = src["visible"].as_bool().ok_or("表示状態が必要です。")?;
            if !visible
                && !array(&self.manifest[containers])
                    .iter()
                    .enumerate()
                    .any(|(i, g)| i != gi && g["isSidebarHidden"] != true)
            {
                return Err("表示中の最後のグループを隠すことはできません。".into());
            }
            let group = &mut self.manifest[containers][gi];
            if visible {
                group
                    .as_object_mut()
                    .unwrap()
                    .shift_remove("isSidebarHidden");
            } else {
                group["isSidebarHidden"] = json!(true)
            }
            self.write_manifest()?;
            return Ok(json!({"group":group_id}));
        }
        if op == "renameGroup" {
            let title = text(src, "title").trim();
            if title.is_empty() {
                return Err("グループ名を入力してください。".into());
            }
            self.manifest[containers][gi]["title"] = json!(title);
            self.write_manifest()?;
            return Ok(json!({"group":group_id}));
        }
        if op == "removeGroup" {
            let g = &self.manifest[containers][gi];
            if [items, "guides", "annotations", "references"]
                .iter()
                .any(|k| !array(&g[k]).is_empty())
            {
                return Err("空のグループだけを削除できます。".into());
            }
            if !array(&self.manifest[containers])
                .iter()
                .enumerate()
                .any(|(i, g)| i != gi && g["isSidebarHidden"] != true)
            {
                return Err("最後のグループは削除できません。".into());
            }
            self.manifest[containers].as_array_mut().unwrap().remove(gi);
            self.write_manifest()?;
            return Ok(json!({}));
        }
        let kind = match text(request, "kind") {
            "guide" => "guides",
            "reference" => "references",
            "annotation" => "annotations",
            _ => return Err("キャンバス項目の種類が不正です。".into()),
        };
        if op == "add" && kind == "references" {
            let reference = text(src, "referenceID");
            self.reference_target(reference)?;
        }
        let list = &mut self.manifest[containers][gi][kind];
        if list.is_null() {
            *list = json!([])
        }
        let entries = list
            .as_array_mut()
            .ok_or("キャンバス項目の形式が不正です。")?;
        let index = entries.iter().position(|e| e["internalID"] == id);
        if op == "delete" {
            entries.remove(index.ok_or("項目が見つかりません。")?);
            self.write_manifest()?;
            return Ok(json!({}));
        }
        let is_new = op == "add";
        let internal = if is_new { new_id() } else { id.to_owned() };
        let mut item = match op {
            "add" => json!({"internalID":internal}),
            "update" => entries[index.ok_or("項目が見つかりません。")?].clone(),
            _ => return Err("キャンバス操作が不正です。".into()),
        };
        match kind {
            "guides" => {
                if is_new {
                    if !matches!(text(src, "orientation"), "vertical" | "horizontal") {
                        return Err("ガイドの向きが不正です。".into());
                    }
                    item["orientation"] = src["orientation"].clone()
                }
                item["position"] = coordinate(&src["position"], -1e6, 1e6)?;
            }
            "references" => {
                if is_new {
                    item["referenceID"] = src["referenceID"].clone();
                }
                frame(&mut item, src, is_new)?;
            }
            _ => {
                if is_new {
                    item["kind"] = src["kind"].clone()
                }
                let old = item["frame"].clone();
                frame(&mut item["frame"], &src["frame"], is_new)?;
                match text(&item, "kind") {
                    "stickyNote" => {
                        if let Some(s) = src["text"].as_str() {
                            item["text"] = json!(s)
                        }
                        if let Some(size) = src.get("fontSize") {
                            item["fontSize"] = coordinate(size, 8., 128.)?
                        }
                        for key in ["backgroundColor", "textColor"] {
                            if let Some(s) = src[key].as_str() {
                                item[key] = color(s)?
                            }
                        }
                    }
                    "ink" => {
                        if is_new || src.get("strokes").is_some() {
                            item["strokes"] = pen_strokes(&src["strokes"])?;
                        } else if src["frame"].get("width").is_some()
                            || src["frame"].get("height").is_some()
                        {
                            ink::resize(&mut item, &old)?;
                        }
                    }
                    _ => return Err("注釈の種類が不正です。".into()),
                }
            }
        }
        if is_new {
            entries.push(item)
        } else {
            entries[index.unwrap()] = item
        }
        self.write_manifest()?;
        Ok(json!({"id":internal}))
    }
}
