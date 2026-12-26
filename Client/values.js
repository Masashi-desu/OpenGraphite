// The raw CSS input stays authoritative. These controls support shapes that
// can round-trip without guessing at the meaning of unrecognised tokens.
const OGValues = (() => {
  const numeric = /^([+-]?(?:\d+(?:\.\d+)?|\.\d+))([a-z%]*)$/i;
  const profiles = new Map();
  function define(keys, unit = "px", step = 1, min = 0, max = Infinity) {
    for (const key of keys.split(" ")) profiles.set(key, { unit, step, min, max });
  }
  define("width height min-width min-height max-width max-height gap padding border-radius font-size");
  define("left right top bottom margin letter-spacing", "px", 1, -Infinity);
  define("font-weight", "", 10, 1, 1000);
  define("line-height", "", 0.05);
  define("stroke-width", "", 0.25);
  define("scale", "", 0.05, -Infinity);
  define("z-index", "", 1, -Infinity);
  define("opacity", "", 0.01, 0, 1);
  define("animation-delay", "s", 0.05, -Infinity);
  define("animation-duration", "s", 0.05);
  define("animation-iteration-count", "");
  function scrub(key, source, dx = 0, modifiers = {}) {
    const profile = profiles.get(key);
    const raw = source.trim(), match = numeric.exec(raw || "0");
    if (!profile || !match || !Number.isFinite(dx)) return;
    const unit = match[2] || profile.unit;
    const original = Number(match[1]);
    if (!Number.isFinite(original)) return;
    const steps = Math.trunc(dx / 3);
    if (!steps) return source;
    const multiplier = modifiers.altKey ? 0.1 : modifiers.shiftKey ? 10 : 1;
    let { step, min, max } = profile;
    if (key === "opacity" && unit === "%") { step = 1; max = 100; }
    if (unit === "ms") step = 50;
    const whole = ["z-index", "font-weight"].includes(key);
    const delta = Math.max(whole ? 1 : 0, step * multiplier) * steps;
    const value = Math.min(max, Math.max(min, original + delta));
    return value === original ? source : Number(value.toFixed(5)) + unit;
  }

  function shape(labels, values, join, choices = {}) {
    return {
      fields: values.map((value, i) => [String(i), labels[i], value, "text", choices[i]?.map(v => [v, v])]),
      serialize: form => {
        const next = values.map((_, i) => form[i].trim());
        if (next.every((part, i) => part === values[i])) return;
        if (next.some(part => !part)) return "";
        return join(next);
      }
    };
  }
  const spaced = parts => parts.join(" ");
  const compress = ([top, right, bottom, left]) => {
    if (right !== left) return spaced([top, right, bottom, left]);
    if (top !== bottom) return spaced([top, right, bottom]);
    return top === right ? top : spaced([top, right]);
  };
  function parts(key, raw) {
    if (!raw || /[;{}\\'"/*]|(?:var|env|attr)\s*\(/i.test(raw)) return;
    const value = raw.trim();
    const simple = value.split(/\s+/);
    const lengths = simple.every(v => numeric.test(v));
    if (["margin", "padding", "border-radius"].includes(key) && simple.length <= 4 &&
        (lengths || key === "margin" && simple.every(v => v === "auto" || numeric.test(v)))) {
      const [top, right = top, bottom = top, left = right] = simple;
      const labels = key === "border-radius" ? ["左上", "右上", "右下", "左下"] : ["上", "右", "下", "左"];
      return shape(labels, [top, right, bottom, left], compress);
    }
    if (["scale", "gap"].includes(key) && lengths && simple.length <= 2) {
      return shape(key === "scale" ? ["X", "Y"] : ["行", "列"], [simple[0], simple[1] || simple[0]],
        ([a, b]) => a === b ? a : a + " " + b);
    }
    if (key === "flex" && simple.length === 3 && simple.slice(0, 2).every(v => numeric.test(v) && Number(v) >= 0) &&
        (numeric.test(simple[2]) || simple[2] === "auto")) return shape(["伸長", "縮小", "基準幅"], simple, spaced);
    if (key === "transform-origin" && lengths && simple.length >= 2 && simple.length <= 3)
      return shape(["X", "Y", "Z"], simple, spaced);
    const fn = /^(min|max|clamp|linear-gradient|scroll|view)\(([^()]*)\)$/i.exec(value);
    if (fn) {
      const name = fn[1].toLowerCase();
      const args = fn[2].split(",").map(v => v.trim());
      const format = fields => name + "(" + fields.join(", ") + ")";
      if (["min", "max", "clamp"].includes(name) && args.length >= 2 && args.length <= 6 &&
          (name !== "clamp" || args.length === 3) && args.every(v => numeric.test(v))) {
        return shape(name === "clamp" ? ["最小", "推奨", "最大"] : args.map((_, i) => "値 " + (i + 1)), args, format);
      }
      if (name === "linear-gradient" && args.length >= 3 && args.length <= 7 &&
          /^[-+.\d]+(?:deg|turn|rad|grad)$/.test(args[0]) &&
          args.slice(1).every(v => /^(?:#[a-f\d]{3,8}|[a-z]+)(?:\s+[\d.]+%)?$/i.test(v)))
        return shape(args.map((_, i) => i ? "カラー " + i : "角度"), args, format);
      if (key === "animation-timeline" && name === "scroll") {
        const axes = ["block", "inline", "x", "y"], sources = ["nearest", "root", "self"];
        const terms = fn[2].trim().split(/\s+/).filter(Boolean);
        const data = [terms.find(v => sources.includes(v)), terms.find(v => axes.includes(v))];
        if (terms.length === data.filter(Boolean).length)
          return shape(["基準", "軸"], [data[0] || "nearest", data[1] || "block"],
            values => "scroll(" + spaced(values) + ")", { 0: sources, 1: axes });
      }
      if (key === "animation-timeline" && name === "view") {
        const axes = ["block", "inline", "x", "y"];
        const terms = fn[2].trim().split(/\s+/).filter(Boolean);
        const axis = axes.includes(terms[0]) ? terms.shift() : "block";
        if (terms.length <= 2 && terms.every(v => numeric.test(v) || v === "auto"))
          return shape(["軸", "開始", "終了"], [axis, terms[0] || "auto", terms[1] || terms[0] || "auto"],
            values => "view(" + spaced(values) + ")", { 0: axes });
      }
    }

    const color = token => /^(?:#[a-f\d]{3,8}|[a-z]+|(?:rgb|hsl)a?\([^()]*\))$/i.test(token);
    const line = value.match(/^(?:inset\s+)?(?:[^\s(,]+\s+)+([^\s(,]+|(?:rgb|hsl)a?\([^()]*\))$/i);
    if (line && color(line[1])) {
      const rest = value.slice(0, -line[1].length).trim().split(/\s+/);
      if (key === "border" && rest.length === 2 && numeric.test(rest[0])) {
        const kinds = ["solid", "dotted", "dashed", "double", "groove", "ridge", "inset", "outset", "none", "hidden"];
        if (kinds.includes(rest[1])) return shape(["線幅", "種類", "色"], [...rest, line[1]], spaced, { 1: kinds });
      }
      if (key === "box-shadow") {
        const inset = rest[0] === "inset";
        if (inset) rest.shift();
        if (rest.length >= 2 && rest.length <= 4 && rest.every(v => numeric.test(v))) {
          const labels = ["X", "Y", "ぼかし", "広がり"].slice(0, rest.length);
          return shape([...labels, "色"], [...rest, line[1]], values => (inset ? "inset " : "") + spaced(values));
        }
      }
    }
    const dimension = numeric.exec(value);
    if (dimension && profiles.has(key) && (dimension[2] || profiles.get(key).unit)) {
      const unit = dimension[2] || profiles.get(key).unit;
      const options = unit === "ms" || unit === "s" ? ["s", "ms"] : ["px", "%", "em", "rem", "vw", "vh", "ch", "vmin", "vmax"];
      return shape(["値", "単位"], [dimension[1], unit], ([n, suffix]) => n + suffix,
        { 1: [...new Set([unit, ...options])] });
    }
  }
  // Alignment follows the computed writing mode and formatting context,
  // even when neither was explicitly authored on this element.
  function layout(styles = {}) {
    const display = (styles.display || "").split(/\s+/).pop();
    const mode = /^(?:inline-)?flex$/.test(display) ? "flex" : /^(?:inline-)?grid$/.test(display) ? "grid" : "flow";
    const vertical = /^(vertical|sideways)-/.test(styles["writing-mode"]);
    const column = mode === "flex" && /^column/.test(styles["flex-direction"]);
    const alongY = vertical !== column;
    return {
      mode, positioned: !!styles.position && styles.position !== "static",
      justify: alongY ? "縦" : "横", align: alongY ? "横" : "縦"
    };
  }
  return Object.freeze({ scrub, parts, layout });
})();
