pub fn initial(property: &str) -> Option<&'static str> {
    Some(match property {
        "width" | "height" | "min-width" | "min-height" => "auto",
        "max-width" | "max-height" => "none",
        "display" => "inline",
        "visibility" | "overflow" => "visible",
        "opacity" => "1",
        "position" => "static",
        "top" | "right" | "bottom" | "left" | "z-index" => "auto",
        "flex-direction" => "row",
        "flex-wrap" => "nowrap",
        "flex" => "0 1 auto",
        "flex-grow" => "0",
        "flex-shrink" => "1",
        "flex-basis" => "auto",
        "grid-template-columns" | "grid-template-rows" => "none",
        "grid-auto-columns" | "grid-auto-rows" => "auto",
        "grid-auto-flow" => "row",
        "grid-column" | "grid-row" => "auto",
        "margin" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => "0px",
        "padding" | "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => "0px",
        "gap" | "row-gap" | "column-gap" => "normal",
        "align-items" | "align-content" | "align-self" | "justify-content" | "justify-items" => {
            "normal"
        }
        "overflow-wrap" => "normal",
        "border" => "medium none currentcolor",
        "border-radius" => "0px",
        "box-shadow" => "none",
        "font-size" => "medium",
        "font-weight" => "normal",
        "line-height" | "letter-spacing" => "normal",
        "text-align" => "start",
        "object-fit" => "fill",
        "stroke-width" => "1px",
        "mask-image" | "-webkit-mask-image" => "none",
        "animation" => "none 0s ease 0s 1 normal none running",
        "animation-name" => "none",
        "animation-duration" | "animation-delay" => "0s",
        "animation-timing-function" => "ease",
        "animation-iteration-count" => "1",
        "animation-direction" => "normal",
        "animation-fill-mode" => "none",
        "animation-play-state" => "running",
        "animation-timeline" => "auto",
        "animation-range" | "animation-range-start" | "animation-range-end" => "normal",
        "timeline-scope"
        | "scroll-timeline"
        | "scroll-timeline-name"
        | "view-timeline"
        | "view-timeline-name" => "none",
        "scroll-timeline-axis" | "view-timeline-axis" => "block",
        "view-timeline-inset" => "auto",
        "scale" => "none",
        "transform-origin" => "50% 50% 0px",
        "content-visibility" => "visible",
        _ => return None,
    })
}
pub fn inherited(property: &str) -> bool {
    property.starts_with("--")
        || matches!(
            property,
            "color"
                | "cursor"
                | "direction"
                | "font"
                | "font-family"
                | "font-size"
                | "font-style"
                | "font-variant"
                | "font-weight"
                | "letter-spacing"
                | "line-height"
                | "text-align"
                | "text-indent"
                | "text-transform"
                | "visibility"
                | "white-space"
                | "word-spacing"
                | "overflow-wrap"
                | "stroke-width"
        )
}

use super::syntax::{delimiter, list, strip_comments, unescape};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

pub static KNOWN: LazyLock<HashSet<String>> = LazyLock::new(|| {
    crate::array(&crate::CONTRACT["cssVariables"])
        .iter()
        .filter(|v| v["editable"] == true)
        .map(|v| crate::text(v, "name").to_string())
        .collect()
});
pub type Values = BTreeMap<String, String>;

/// Resolve only after all sources have contributed to the winning custom
/// properties. Cycles, excessive expansion and missing fallbacks are unknown.
pub fn resolve(value: &str, custom: &Values) -> Option<String> {
    fn inner(
        value: &str,
        custom: &Values,
        trail: &mut Vec<String>,
        budget: &mut usize,
    ) -> Option<String> {
        if trail.len() > 96 || value.len() > *budget {
            return None;
        }
        *budget -= value.len();
        let mut out = String::new();
        let (mut i, mut start, mut quote) = (0, 0, None);
        let bytes = value.as_bytes();
        while i < value.len() {
            let c = bytes[i];
            if c == b'\\' {
                i += 2;
                continue;
            }
            if let Some(q) = quote {
                if c == q {
                    quote = None
                };
                i += 1;
                continue;
            }
            if matches!(c, b'\'' | b'"') {
                quote = Some(c);
                i += 1;
                continue;
            }
            if !matches!(c, b'v' | b'V')
                || !bytes
                    .get(i..i + 4)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"var("))
            {
                i += 1;
                continue;
            }
            let end = delimiter(value, i + 4, bytes.len(), b")")?;
            if end >= bytes.len() {
                return None;
            }
            out.push_str(&value[start..i]);
            let a = &value[i + 4..end];
            let split = delimiter(a, 0, a.len(), b",")?;
            let key = unescape(a[..split].trim());
            if !key.starts_with("--") {
                return None;
            }
            let mut resolved = None;
            if !trail.contains(&key)
                && let Some(v) = custom.get(&key)
            {
                trail.push(key);
                resolved = inner(v, custom, trail, budget);
                trail.pop();
            }
            if resolved.is_none() && split < a.len() {
                resolved = inner(a[split + 1..].trim(), custom, trail, budget)
            }
            out.push_str(&resolved?);
            i = end + 1;
            start = i;
        }
        out.push_str(&value[start..]);
        Some(out)
    }
    if !value.contains("var(") && !value.contains("VAR(") {
        return Some(value.to_owned());
    }
    inner(value, custom, &mut Vec::new(), &mut (1usize << 20))
}

pub fn expanded(name: &str, value: &str) -> Vec<(String, String)> {
    let mut result = vec![(name.into(), value.into())];
    if name == "animation" {
        result.extend(super::motion::expand(value));
        return result;
    }
    if !matches!(
        name,
        "margin"
            | "padding"
            | "inset"
            | "gap"
            | "border-color"
            | "border-style"
            | "border-width"
            | "flex-flow"
            | "grid"
            | "grid-template"
            | "mask"
            | "-webkit-mask"
    ) {
        return result;
    }
    let v = list(value, b" \t\n\r");
    if v.is_empty() {
        return result;
    }
    let mut add = |n: &str, val: &str| {
        result.push((
            n.to_owned(),
            if value.contains("var(") {
                value.to_owned()
            } else {
                val.to_owned()
            },
        ))
    };
    match name {
        "margin" | "padding" | "inset" | "border-color" | "border-style" | "border-width" => {
            if v.len() <= 4 {
                let indexes = match v.len() {
                    1 => [0, 0, 0, 0],
                    2 => [0, 1, 0, 1],
                    3 => [0, 1, 2, 1],
                    _ => [0, 1, 2, 3],
                };
                for (side, j) in ["top", "right", "bottom", "left"].iter().zip(indexes) {
                    if name == "inset" {
                        add(side, v[j])
                    } else if let Some(t) = name.strip_prefix("border-") {
                        add(&format!("border-{side}-{t}"), v[j])
                    } else {
                        add(&format!("{name}-{side}"), v[j])
                    }
                }
            }
        }
        "gap" => {
            add("row-gap", v[0]);
            add("column-gap", v.get(1).unwrap_or(&v[0]))
        }
        "flex-flow" => {
            let direction = v
                .iter()
                .find(|n| n.starts_with("row") || n.starts_with("column"))
                .copied()
                .unwrap_or("row");
            let wrap = v
                .iter()
                .find(|n| n.contains("wrap"))
                .copied()
                .unwrap_or("nowrap");
            add(
                "flex-direction",
                if wide(value) { value } else { direction },
            );
            add("flex-wrap", if wide(value) { value } else { wrap });
        }
        "grid" | "grid-template" => {
            let parts = list(value, b"/");
            if name == "grid" {
                add(
                    "grid-auto-flow",
                    if value.contains("auto-flow")
                        && parts.first().is_some_and(|v| !v.contains("auto-flow"))
                    {
                        "column"
                    } else {
                        "row"
                    },
                );
                add("grid-auto-rows", "auto");
                add("grid-auto-columns", "auto");
            }
            if parts.len() == 2 {
                add(
                    "grid-template-rows",
                    if parts[0].contains("auto-flow") {
                        "none"
                    } else {
                        parts[0]
                    },
                );
                add(
                    "grid-template-columns",
                    if parts[1].contains("auto-flow") {
                        "none"
                    } else {
                        parts[1]
                    },
                );
            } else if wide(value) || value == "none" || value.contains("var(") {
                add("grid-template-rows", value);
                add("grid-template-columns", value);
            }
        }
        "mask" | "-webkit-mask" => {
            let images = list(value, b",")
                .into_iter()
                .map(|layer| {
                    list(layer, b" \t\n\r")
                        .into_iter()
                        .find(|word| {
                            word.starts_with("url(") || word.contains("gradient(") || wide(word)
                        })
                        .unwrap_or("none")
                })
                .collect::<Vec<_>>()
                .join(", ");
            add(&format!("{name}-image"), &images);
        }
        _ => {}
    }
    result
}
pub fn wide(value: &str) -> bool {
    matches!(
        value,
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    )
}

fn numeric(v: &str, negative: bool) -> bool {
    v.parse::<f64>()
        .is_ok_and(|n| n.is_finite() && (negative || n >= 0.))
}
fn length(v: &str, negative: bool) -> bool {
    if matches!(v, "0" | "+0" | "-0" | "0.0") {
        return true;
    }
    if let Some((f, params)) = v.split_once('(') {
        let Some(args) = params.strip_suffix(')') else {
            return false;
        };
        if matches!(
            f,
            "calc"
                | "min"
                | "max"
                | "clamp"
                | "round"
                | "mod"
                | "rem"
                | "hypot"
                | "abs"
                | "sign"
                | "fit-content"
                | "calc-size"
        ) {
            let parts = list(args, b",");
            if parts.is_empty()
                || f == "clamp" && parts.len() != 3
                || f == "calc" && parts.len() != 1
            {
                return false;
            }
            return parts.into_iter().all(|part| {
                if part.is_empty() || part.ends_with(['+', '-', '*', '/']) || part.contains(';') {
                    return false;
                }
                part.bytes().any(|c| c.is_ascii_digit())
                    || part.contains("var(")
                    || part.contains("env(")
                    || part.contains("anchor")
                    || part == "none"
            });
        }
        return false;
    }
    let split = v
        .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%')
        .len();
    let (n, unit) = v.split_at(split);
    numeric(n, negative)
        && matches!(
            unit,
            "%" | "px"
                | "pc"
                | "pt"
                | "cm"
                | "mm"
                | "in"
                | "q"
                | "em"
                | "rem"
                | "ex"
                | "rex"
                | "ch"
                | "rch"
                | "ic"
                | "ric"
                | "cap"
                | "rcap"
                | "lh"
                | "rlh"
                | "vw"
                | "vh"
                | "vi"
                | "vb"
                | "vmin"
                | "vmax"
                | "svw"
                | "svh"
                | "svmin"
                | "svmax"
                | "lvw"
                | "lvh"
                | "dvw"
                | "dvh"
                | "dvi"
                | "dvb"
                | "cqw"
                | "cqh"
                | "cqi"
                | "cqb"
                | "cqmax"
                | "cqmin"
        )
}
fn track(v: &str, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    if v.starts_with('[') && v.ends_with(']') {
        return v.len() > 2;
    }
    if matches!(v, "auto" | "min-content" | "max-content") || length(v, false) {
        return true;
    }
    if let Some(n) = v.strip_suffix("fr") {
        return numeric(n, false);
    }
    if let Some(args) = v.strip_prefix("repeat(").and_then(|s| s.strip_suffix(')')) {
        let parts = list(args, b",");
        if parts.len() != 2 {
            return false;
        }
        let children = list(parts[1], b" \t\n\r");
        return (matches!(parts[0], "auto-fit" | "auto-fill")
            || parts[0].parse::<usize>().is_ok_and(|n| n > 0))
            && !children.is_empty()
            && children
                .iter()
                .all(|v| !v.starts_with("repeat(") && track(v, depth + 1));
    }
    if let Some(args) = v.strip_prefix("minmax(").and_then(|s| s.strip_suffix(')')) {
        let parts = list(args, b",");
        return parts.len() == 2
            && !parts[0].ends_with("fr")
            && parts.iter().all(|p| {
                !p.starts_with("minmax(") && !p.starts_with("repeat(") && track(p, depth + 1)
            });
    }
    false
}

// Setter values form one declaration. Top-level !important, shorthands with
// invalid component counts and unmatched nesting cannot enter an authored rule.
pub fn valid(name: &str, value: &str) -> bool {
    if value.trim().is_empty()
        || value.contains('\0')
        || delimiter(value, 0, value.len(), b";!{}") != Some(value.len())
    {
        return false;
    }
    // Escaped quotes are not CSS token boundaries. Decode identifier
    // escapes only for unquoted keywords, lengths and similar atoms.
    let raw = strip_comments(value);
    let v = if raw.contains(['\'', '"']) {
        raw.to_ascii_lowercase()
    } else {
        unescape(raw.trim()).to_ascii_lowercase()
    };
    let s = v.trim();
    if wide(s)
        || s.contains("var(")
        || s.contains("env(")
        || s.contains("anchor(")
        || s.contains("anchor-size(")
    {
        return true;
    }
    let words = list(s, b" \n\r\t");
    if words.is_empty() {
        return false;
    }
    match name {
        _ if super::motion::control(name) => super::motion::valid(name, s),
        "display" => {
            words.len() <= 3
                && words.iter().all(|p| {
                    matches!(
                        *p,
                        "none"
                            | "contents"
                            | "block"
                            | "inline"
                            | "run-in"
                            | "flow"
                            | "flow-root"
                            | "inline-block"
                            | "list-item"
                            | "flex"
                            | "inline-flex"
                            | "grid"
                            | "inline-grid"
                            | "ruby"
                            | "ruby-base"
                            | "ruby-text"
                            | "ruby-base-container"
                            | "ruby-text-container"
                            | "table"
                            | "inline-table"
                            | "table-caption"
                            | "table-cell"
                            | "table-column"
                            | "table-column-group"
                            | "table-row"
                            | "table-row-group"
                            | "table-header-group"
                            | "table-footer-group"
                            | "-webkit-box"
                            | "-webkit-inline-box"
                    )
                })
        }
        "visibility" => matches!(s, "visible" | "hidden" | "collapse"),
        "opacity" => numeric(s.trim_end_matches('%'), true) || s.starts_with("calc("),
        "overflow" => {
            words.len() <= 2
                && words.iter().all(|part| {
                    matches!(
                        *part,
                        "visible" | "hidden" | "auto" | "scroll" | "clip" | "overlay"
                    )
                })
        }
        "content-visibility" => matches!(s, "visible" | "hidden" | "auto"),
        "position" => matches!(
            s,
            "relative" | "absolute" | "static" | "fixed" | "sticky" | "-webkit-sticky"
        ),
        "overflow-wrap" => matches!(s, "normal" | "break-word" | "anywhere"),
        "flex-direction" => matches!(s, "row" | "row-reverse" | "column" | "column-reverse"),
        "flex-wrap" => matches!(s, "nowrap" | "wrap" | "wrap-reverse"),
        "flex-flow" => match words.as_slice() {
            [a] => valid("flex-wrap", a) || valid("flex-direction", a),
            [a, b] => {
                valid("flex-wrap", a) && valid("flex-direction", b)
                    || valid("flex-wrap", b) && valid("flex-direction", a)
            }
            _ => false,
        },
        "flex" => {
            matches!(s, "none" | "auto")
                || words.len() <= 3
                    && words.iter().all(|v| {
                        numeric(v, false)
                            || length(v, false)
                            || matches!(
                                *v,
                                "auto" | "content" | "min-content" | "max-content" | "fit-content"
                            )
                    })
        }
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => {
            length(s, false)
                || matches!(
                    s,
                    "min-content"
                        | "max-content"
                        | "stretch"
                        | "fit-content"
                        | "contain"
                        | "-webkit-fill-available"
                )
                || (name.starts_with("max-") && s == "none")
                || (!name.starts_with("max-") && s == "auto")
        }
        "top" | "left" | "bottom" | "right" => s == "auto" || length(s, true),
        "margin" | "padding" | "inset" => {
            words.len() <= 4
                && words
                    .iter()
                    .all(|v| length(v, name != "padding") || (*v == "auto" && name != "padding"))
        }
        "gap" | "column-gap" | "row-gap" => {
            words.len() <= if name == "gap" { 2 } else { 1 }
                && words.iter().all(|v| length(v, false) || *v == "normal")
        }
        "object-fit" => matches!(s, "cover" | "contain" | "fill" | "none" | "scale-down"),
        "grid-template-columns" | "grid-template-rows" | "grid-auto-rows" | "grid-auto-columns" => {
            (name.starts_with("grid-template")
                && (matches!(s, "none" | "masonry") || words[0] == "subgrid"))
                || words.iter().all(|p| track(p, 0))
        }
        "grid-auto-flow" => matches!(
            s,
            "row"
                | "column"
                | "dense"
                | "row dense"
                | "column dense"
                | "dense row"
                | "dense column"
        ),
        "z-index" => s == "auto" || s.parse::<i64>().is_ok() || s.starts_with("calc("),
        "font-size" => {
            length(s, false)
                || matches!(
                    s,
                    "xx-small"
                        | "x-small"
                        | "small"
                        | "medium"
                        | "large"
                        | "x-large"
                        | "xx-large"
                        | "xxx-large"
                        | "smaller"
                        | "larger"
                        | "math"
                )
        }
        "font-weight" => {
            matches!(s, "normal" | "bold" | "lighter" | "bolder")
                || s.parse::<f64>().is_ok_and(|n| (1.0..=1000.0).contains(&n))
                || s.starts_with("calc(")
        }
        "line-height" => s == "normal" || numeric(s, false) || length(s, false),
        "letter-spacing" => s == "normal" || length(s, true),
        "stroke-width" => numeric(s, false) || length(s, false),
        "text-align" => matches!(
            s,
            "left"
                | "right"
                | "center"
                | "start"
                | "end"
                | "justify"
                | "match-parent"
                | "-webkit-center"
                | "-webkit-left"
                | "-webkit-right"
        ),
        "align-items" | "justify-content" => {
            words.len() <= 2
                && words.iter().all(|v| {
                    matches!(
                        *v,
                        "normal"
                            | "stretch"
                            | "center"
                            | "start"
                            | "end"
                            | "flex-start"
                            | "flex-end"
                            | "self-start"
                            | "self-end"
                            | "safe"
                            | "unsafe"
                            | "space-around"
                            | "space-between"
                            | "space-evenly"
                            | "baseline"
                            | "first"
                            | "last"
                            | "left"
                            | "right"
                    )
                })
        }
        "border-radius" => {
            s.split('/').count() <= 2
                && s.split('/').all(|v| {
                    let vs = list(v, b" \t\n\r");
                    (1..=4).contains(&vs.len()) && vs.iter().all(|v| length(v, false))
                })
        }
        "scale" => {
            s == "none"
                || words.len() <= 3
                    && words
                        .iter()
                        .all(|v| numeric(v.trim_end_matches('%'), true) || v.starts_with("calc("))
        }
        _ => true,
    }
}
