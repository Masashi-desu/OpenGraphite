//! The eraser sweeps disks in canvas coordinates. Clip the original segments
//! analytically so even a single long pen segment can be erased in the middle.
use super::*;

#[derive(Clone, Copy)]
struct Point(f64, f64);
impl Point {
    fn read(p: &Value) -> Result<Self> {
        fn coord(x: &Value) -> Result<f64> {
            x.as_f64()
                .filter(|x| x.abs() <= 1e7)
                .ok_or_else(|| "不正なペン座標です。".into())
        }
        Ok(Self(coord(&p["x"])?, coord(&p["y"])?))
    }
    fn sub(self, r: Self) -> Self {
        Self(self.0 - r.0, self.1 - r.1)
    }
    fn dot(self, r: Self) -> f64 {
        self.0 * r.0 + self.1 * r.1
    }
    fn cross(self, r: Self) -> f64 {
        self.0 * r.1 - self.1 * r.0
    }
}

const EPS: f64 = 1e-8;
type Interval = (f64, f64);
struct Sweep {
    a: Point,
    b: Point,
}
impl Sweep {
    /// Project a segment onto both axes of the eraser strip and each round cap.
    fn cut(&self, p: Point, q: Point, r: f64, out: &mut Vec<Interval>) {
        let Self { a, b } = *self;
        if p.0.max(q.0) + r < a.0.min(b.0)
            || p.0.min(q.0) - r > a.0.max(b.0)
            || p.1.max(q.1) + r < a.1.min(b.1)
            || p.1.min(q.1) - r > a.1.max(b.1)
        {
            return;
        }
        let u = b.sub(a);
        let d = q.sub(p);
        let uu = u.dot(u);
        let dd = d.dot(d);
        let mut include = |lo: f64, hi: f64| {
            if hi.min(1.) - lo.max(0.) > EPS {
                out.push((lo.max(0.), hi.min(1.)))
            }
        };
        for center in [a, b] {
            let w = center.sub(p);
            if dd < EPS * EPS {
                if w.dot(w) <= r * r {
                    include(0., 1.)
                }
            } else {
                let h2 = dd * r * r - d.cross(w).powi(2);
                if h2 > 0. {
                    let t = d.dot(w);
                    include((t - h2.sqrt()) / dd, (t + h2.sqrt()) / dd);
                }
            }
            if uu < EPS * EPS {
                return;
            }
        }
        let band = |initial: f64, delta: f64, low: f64, high: f64| {
            if delta.abs() <= EPS * EPS {
                return if initial >= low && initial <= high {
                    (0., 1.)
                } else {
                    (1., 0.)
                };
            }
            let t = (low - initial) / delta;
            let s = (high - initial) / delta;
            (t.min(s), t.max(s))
        };
        let w = p.sub(a);
        let x = band(w.dot(u), d.dot(u), 0., uu);
        let h = r * uu.sqrt();
        let y = band(w.cross(u), d.cross(u), -h, h);
        include(x.0.max(y.0), x.1.min(y.1));
    }
}
fn pressure(p: &Value) -> f64 {
    p["pressure"].as_f64().unwrap_or(1.).clamp(0., 1.)
}
fn radius(stroke: &Value, a: &Value, b: &Value) -> f64 {
    let width = stroke["lineWidth"].as_f64().unwrap_or(2.).clamp(0.1, 256.);
    (width * (0.35 + 1.15 * (pressure(a) + pressure(b)) * 0.5)).max(0.5) * 0.5
}
fn coord(n: f64) -> Value {
    number((n * 1e6).round() / 1e6)
}
/// The frame origin is a world position. Samples are local to it, with
/// pressure, tilt and pen width independent of the frame's aspect ratio.
pub(super) fn resize(item: &mut Value, old: &Value) -> Result<()> {
    for (key, dimension) in [("x", "width"), ("y", "height")] {
        let number = |v: &Value| {
            v[dimension]
                .as_f64()
                .filter(|n| *n > 0.0)
                .ok_or("手書きの寸法が不正です。")
        };
        let scale = number(&item["frame"])? / number(old)?;
        if scale == 1.0 {
            continue;
        }
        for stroke in item["strokes"]
            .as_array_mut()
            .ok_or("手書きのデータが不正です。")?
        {
            for sample in stroke["points"]
                .as_array_mut()
                .ok_or("描画点が不正です。")?
            {
                let n = sample[key].as_f64().ok_or("描画点が不正です。")? * scale;
                if !n.is_finite() || n.abs() > 1e6 {
                    return Err("描画点が範囲外です。".into());
                }
                sample[key] = coord(n);
            }
        }
    }
    Ok(())
}
fn interpolate(a: &Value, b: &Value, t: f64, trim_both: bool) -> Value {
    if t < EPS {
        return a.clone();
    }
    if t > 1. - EPS {
        return b.clone();
    }
    let mut result = a.clone();
    for k in ["x", "y", "tiltX", "tiltY"] {
        if a.get(k).is_none() && b.get(k).is_none() {
            continue;
        }
        let av = a[k].as_f64().unwrap_or(0.);
        let bv = b[k].as_f64().unwrap_or(0.);
        result[k] = coord(av + (bv - av) * t);
    }
    if trim_both {
        result["pressure"] = coord((pressure(a) + pressure(b)) * 0.5)
    }
    result
}

/// Segment width uses mean pressure. Each trimmed endpoint keeps the
/// pressure of the original endpoint it replaces.
fn clip(stroke: &Value, path: &[Sweep], size: f64, output: &mut Vec<Value>) -> Result<bool> {
    let points = array(&stroke["points"]);
    if points.is_empty() {
        return Err("描画点がありません。".into());
    }
    let mut changed = false;
    let mut run = Vec::new();
    let mut cuts = Vec::new();
    let mut style = stroke.clone();
    style.as_object_mut().unwrap().remove("points");
    let mut flush = |run: &mut Vec<Value>| {
        if !run.is_empty() {
            let mut piece = style.clone();
            piece["points"] = Value::Array(std::mem::take(run));
            output.push(piece);
        }
    };
    for pair in points.windows(2.min(points.len())) {
        let a = &pair[0];
        let b = pair.last().unwrap();
        let p = Point::read(a)?;
        let q = Point::read(b)?;
        let radius = size + radius(stroke, a, b);
        cuts.clear();
        for sweep in path {
            sweep.cut(p, q, radius, &mut cuts)
        }
        cuts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        changed |= !cuts.is_empty();
        let mut low = 0.;
        for &(hi, next) in cuts.iter().chain(std::iter::once(&(1., 1.))) {
            if hi > low + EPS {
                let both = low > EPS && hi < 1. - EPS;
                if run.is_empty() {
                    run.push(interpolate(a, b, low, both))
                }
                if pair.len() == 2 {
                    run.push(interpolate(b, a, 1. - hi, both))
                }
            }
            if hi < 1. - EPS {
                flush(&mut run)
            }
            low = low.max(next);
        }
    }
    flush(&mut run);
    Ok(changed)
}

fn reframe(item: &mut Value, origin: Point, mut strokes: Vec<Value>) -> Result<()> {
    let (mut x, mut y, mut right, mut bottom) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for stroke in &strokes {
        let pts = array(&stroke["points"]);
        for pair in pts.windows(pts.len().min(2)) {
            let r = radius(stroke, &pair[0], pair.last().unwrap());
            for p in pair {
                let Point(px, py) = Point::read(p)?;
                x = x.min(px - r);
                y = y.min(py - r);
                right = right.max(px + r);
                bottom = bottom.max(py + r);
            }
        }
    }
    for stroke in &mut strokes {
        for p in stroke["points"].as_array_mut().unwrap() {
            let Point(px, py) = Point::read(p)?;
            p["x"] = coord(px - x);
            p["y"] = coord(py - y);
        }
    }
    item["strokes"] = Value::Array(strokes);
    let frame = &mut item["frame"];
    frame["x"] = coord(origin.0 + x);
    frame["y"] = coord(origin.1 + y);
    frame["width"] = coord((right - x).max(1.));
    frame["height"] = coord((bottom - y).max(1.));
    Ok(())
}

pub(crate) fn erase(group: &mut Value, gesture: &Value) -> Result<usize> {
    let size = gesture["radius"]
        .as_f64()
        .filter(|n| *n > 0. && *n <= 4096.)
        .ok_or("消しゴムの大きさが不正です。")?;
    let points = array(&gesture["points"])
        .iter()
        .map(Point::read)
        .collect::<Result<Vec<_>>>()?;
    if points.is_empty() || points.len() > 65536 {
        return Err("消しゴムの軌跡が不正です。".into());
    }
    let Some(items) = group["annotations"].as_array_mut() else {
        return Ok(0);
    };
    let mut changed = 0;
    for i in (0..items.len()).rev() {
        let item = &mut items[i];
        if item["kind"] != "ink" {
            continue;
        }
        let origin = Point::read(&item["frame"])?;
        let path = points
            .windows(points.len().min(2))
            .map(|pair| Sweep {
                a: pair[0].sub(origin),
                b: pair.last().unwrap().sub(origin),
            })
            .collect::<Vec<_>>();
        let mut result = Vec::new();
        let mut touched = false;
        for stroke in array(&item["strokes"]) {
            touched |= clip(stroke, &path, size, &mut result)?;
        }
        if !touched {
            continue;
        }
        changed += 1;
        if result.is_empty() {
            items.remove(i);
        } else {
            reframe(item, origin, result)?
        }
    }
    Ok(changed)
}
