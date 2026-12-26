//! Resolve CSS animation controls without sampling animated values into source.
use super::syntax::list;
use super::values::{initial, wide};

const FIELDS: [&str; 8] = [
    "animation-name",
    "animation-duration",
    "animation-delay",
    "animation-timing-function",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
];

pub(super) fn control(key: &str) -> bool {
    key == "animation" || key.starts_with("animation-")
}

fn time(s: &str, negative: bool) -> bool {
    s.strip_suffix("ms")
        .or_else(|| s.strip_suffix('s'))
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(|n| n.is_finite() && (negative || n >= 0.0))
}
fn easing(s: &str) -> bool {
    matches!(
        s,
        "ease" | "ease-in" | "ease-out" | "ease-in-out" | "linear" | "step-start" | "step-end"
    ) || ["linear(", "steps(", "cubic-bezier("]
        .iter()
        .any(|p| s.starts_with(p) && s.ends_with(')'))
}
fn count(s: &str) -> bool {
    s == "infinite" || s.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.0)
}
fn direction(s: &str) -> bool {
    matches!(s, "normal" | "reverse" | "alternate" | "alternate-reverse")
}
fn fill(s: &str) -> bool {
    matches!(s, "none" | "forwards" | "backwards" | "both")
}
fn state(s: &str) -> bool {
    matches!(s, "running" | "paused")
}

pub(super) fn valid(key: &str, value: &str) -> bool {
    let fields = list(value, b",");
    !fields.is_empty()
        && fields.into_iter().all(|v| match key {
            "animation-duration" => v == "auto" || time(v, false) || v.starts_with("calc("),
            "animation-delay" => time(v, true) || v.starts_with("calc("),
            "animation-timing-function" => easing(v),
            "animation-direction" => direction(v),
            "animation-fill-mode" => fill(v),
            "animation-play-state" => state(v),
            "animation-iteration-count" => count(v) || v.starts_with("calc("),
            _ => true,
        })
}

/// In a shorthand the first time is duration. Repeated keywords may be a
/// keyframe name only after all other possible roles have been assigned.
pub(super) fn expand(value: &str) -> Vec<(String, String)> {
    let mut columns: [Vec<&str>; 8] = std::array::from_fn(|_| Vec::new());
    for row in list(value, b",") {
        let mut parts = [None; 8];
        if wide(row) || row.contains("var(") {
            parts.fill(Some(row));
        } else {
            for token in list(row, b" \n\r\t") {
                let lower = token.to_ascii_lowercase();
                let s = lower.as_str();
                let index = if parts[1].is_none()
                    && (time(s, false) || s == "auto" || s.starts_with("calc("))
                {
                    1
                } else if parts[2].is_none() && (time(s, true) || s.starts_with("calc(")) {
                    2
                } else if parts[3].is_none() && easing(s) {
                    3
                } else if parts[4].is_none() && count(s) {
                    4
                } else if parts[5].is_none() && direction(s) {
                    5
                } else if parts[6].is_none() && fill(s) {
                    6
                } else if parts[7].is_none() && state(s) {
                    7
                } else {
                    0
                };
                if parts[index].replace(token).is_some() {
                    return Vec::new();
                }
            }
        }
        for (index, name) in FIELDS.iter().enumerate() {
            columns[index].push(parts[index].unwrap_or_else(|| initial(name).unwrap()));
        }
    }
    FIELDS
        .into_iter()
        .zip(columns)
        .map(|(name, parts)| (name.into(), parts.join(", ")))
        .collect()
}
