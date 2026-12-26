const cssSections = [
  ["レイアウト", ["display", "position", "width", "height", "gap", "padding", "margin", "align-items", "justify-content", "flex-direction", "flex-wrap", "grid-template-columns", "grid-template-rows", "top", "right", "bottom", "left"]],
  ["テキスト", ["font-family", "font-size", "font-weight", "line-height", "letter-spacing", "text-align", "color"]],
  ["外観", ["background", "border", "border-radius", "box-shadow", "opacity", "overflow"]],
];
const labels = {
  width: "幅", height: "高さ", gap: "間隔", "column-gap": "列の間隔", "row-gap": "行の間隔",
  "border-radius": "角丸", display: "表示", position: "配置", padding: "内側の余白", margin: "外側の余白",
  "font-family": "書体", "font-size": "文字サイズ", "font-weight": "太さ", "line-height": "行の高さ",
  "letter-spacing": "文字間隔", "text-align": "文字揃え", background: "背景", color: "文字色",
  border: "境界線", "box-shadow": "影", "align-items": "交差軸", "justify-content": "主軸",
  "flex-direction": "方向", "flex-wrap": "折り返し", "grid-template-columns": "列", "grid-template-rows": "行", opacity: "不透明度",
};
const presets = {
  display: ["block", "flex", "grid", "inline", "inline-flex", "inline-block", "none", "contents"],
  "object-fit": ["contain", "cover", "fill", "none", "scale-down"],
  "animation-play-state": ["running", "paused"],
  "animation-direction": ["normal", "reverse", "alternate", "alternate-reverse"],
  "animation-fill-mode": ["none", "both", "forwards", "backwards"],
  "animation-timing-function": ["linear", "ease", "ease-in", "ease-out", "ease-in-out"],
  position: ["relative", "absolute", "fixed", "sticky", "static"],
  "align-items": ["stretch", "flex-start", "center", "flex-end", "baseline"],
  "justify-content": ["flex-start", "center", "flex-end", "space-between", "space-around", "space-evenly"],
  "flex-direction": ["row", "column", "row-reverse", "column-reverse"],
  "flex-wrap": ["nowrap", "wrap", "wrap-reverse"], "text-align": ["left", "center", "right", "justify", "start", "end"]
};

const relatedProperties = { media: ["object-fit"], svg: ["stroke-width"], mask: ["mask-image", "-webkit-mask-image"] };
const cssNames = Object.keys(editableProperties);
const motions = cssNames.filter(key => editableProperties[key] === "animation");
const timelines = cssNames.filter(key => editableProperties[key] === "scroll-animation");
const strips = {
  "object-fit": { contain: "⊡", cover: "▣", fill: "↔", none: "1:1", "scale-down": "↘" },
  "text-align": { start: "⇤", center: "↔", end: "⇥", justify: "☰" },
  "flex-direction": { row: "→", column: "↓", "row-reverse": "←", "column-reverse": "↑" },
  "animation-play-state": { running: "▶", paused: "Ⅱ" },
  scale: { "1 1": "1×", "-1 1": "↔", "1 -1": "↕" }
};
Object.assign(labels, {
  "animation-duration": "再生時間", "animation-delay": "遅延", "animation-name": "名前",
  "animation-timing-function": "速度曲線", "animation-iteration-count": "繰り返し",
  "animation-direction": "再生方向", "animation-play-state": "再生状態", "animation-fill-mode": "終了時",
  "animation-timeline": "タイムライン", "animation-range": "再生範囲", "object-fit": "画像の収め方",
  "stroke-width": "線幅", "mask-image": "マスク", scale: "倍率・反転", top: "上", bottom: "下", left: "左", right: "右"
});

function renderTarget(node, property) {
  return node.renderingTargets?.find(item => relatedProperties[item.kind]?.includes(property));
}
function declared(node, property) {
  const target = renderTarget(node, property);
  return (target ? target.authoredValues[property] : node.cssVariables[property]) || "";
}
function canEditProperty(node, property) {
  return !node.locked && node.capabilities.includes("edit-layout") && Object.hasOwn(editableProperties, property) &&
    (!node.hasIncompleteCSSProvenance || (node.canEditAnimation && (property === "animation" || property.startsWith("animation-")))) &&
    renderTarget(node, property)?.editable !== false;
}
function styleEdit(nodes, values) {
  const edits = nodes.flatMap((node, index) => Object.entries(Array.isArray(values) ? values[index] : values)
    .map(([property, value]) => {
      if (!canEditProperty(node, property)) throw Error("この宣言の適用元を確認できません。");
      return { id: node.key, property, value, expected: declared(node, property),
        self: !renderTarget(node, property) && Object.hasOwn(node.cssVariables, property) };
    }));
  return { command: "styles", card: cardKey, edits, media: media() };
}
function commonValue(nodes, property) {
  const values = new Set(nodes.map(n => declared(n, property)));
  return values.size === 1 ? values.values().next().value : null;
}
function sourceText(source) {
  if (!source) return "";
  const location = source.sourceKind === "inline" ? "style" : source.sourceID?.split("/").pop();
  return [location, ...source.atRules.map(rule => "@" + rule.name + " " + rule.prelude),
    source.selector, source.authoredProperty, source.important && "!important", source.inherited && translate("継承")].filter(Boolean).join(" · ");
}
function presetButtons(input, key) {
  const group = element("div", { class: "options", role: "group", "aria-label": translate(labels[key] || key), "data-options": key });
  for (const [value, glyph] of Object.entries(strips[key])) {
    const option = button(glyph, () => {
      input.value = input.value === value ? "" : value;
      input.dispatchEvent(new Event("input"));
      input.dispatchEvent(new Event("change"));
    });
    option.setAttribute("aria-label", value);
    option.title = value;
    option.setAttribute("aria-pressed", value === input.value);
    option.disabled = input.readOnly;
    group.append(option);
  }
  return group;
}
function addValueEditor(row, key, nodes, raw) {
  const model = OGValues.parts(key, raw);
  if (!model) return;
  const label = translate(labels[key] || key);
  const open = button("⋯", async () => {
    const current = session;
    const values = await ask(label, model.fields, "適用", key + "  " + raw);
    if (!values) return;
    const result = model.serialize(values);
    if (result === undefined || result === raw) return;
    if (current !== session || !row.isConnected) throw Error("原稿が更新されました。値を確認してください。");
    if (!result || !CSS.supports(key, result)) throw Error(key + " の値を確認してください。");
    await edit(label + " を変更", styleEdit(nodes, { [key]: result }));
  }, "quiet");
  open.slot = "details";
  open.dataset.editValue = key;
  open.title = label + " · " + translate("項目別に編集");
  open.setAttribute("aria-label", open.title);
  open.setAttribute("aria-haspopup", "dialog");
  row.append(open);
}
function styleControl(nodes, key) {
  const first = nodes[0], authored = commonValue(nodes, key), target = renderTarget(first, key);
  const computed = target?.resolvedValues?.[key] || selectedMeasurement()?.styles?.[key] || "";
  const winner = (target || first).styleSources[key];
  const input = control(authored || "");
  input.dataset.property = key;
  input.placeholder = authored === null ? translate("複数の値") : computed;
  if (authored === null) input.dataset.mixed = "";
  if (target) input.dataset.rendered = target.tagName;
  input.dataset.caption = [key, sourceText(winner)].filter(Boolean).join(" · ");
  input.title = input.dataset.caption + (computed ? " · 計算値 " + computed : "");
  const row = field(translate(labels[key] || key), input, input.title);
  input.readOnly = !nodes.every(node => canEditProperty(node, key));
  if (input.readOnly) {
    input.setAttribute("aria-readonly", "true");
    row.title = input.title + " · 読み取り専用";
  } else {
    bindValue(input, value => edit(key + " を変更", styleEdit(nodes, { [key]: value.trim() })));
    const values = [...(presets[key] || []), ...(panel.tokens || []).filter(t => CSS.supports(key, t.value)).map(t => t.reference)];
    if (values.length) {
      const list = element("datalist", { id: "values-" + key });
      list.append(...values.map(value => new Option(value, value)));
      input.setAttribute("list", list.id);
      row.append(list);
    }
    input.oninput = () => {
      input.removeAttribute("aria-invalid");
      const value = input.value.trim();
      if (engine !== "system") return;
      const changes = CSS.supports(key, value) ? selectedKeys().map((locator, i) =>
        ({ key: renderTarget(nodes[i], key)?.key || locator, property: key, value })) : [];
      canvas({ kind: "preview", changes });
    };
    bindScrub(row.querySelector("[slot=label]"), input);
    addValueEditor(row, key, nodes, authored);
  }
  if (!strips[key]) return row;
  const lines = document.createDocumentFragment();
  lines.append(row, presetButtons(input, key));
  return lines;
}
async function extraStyle(nodes) {
  const options = cssNames.filter(name => nodes.every(node => canEditProperty(node, name)) &&
    (!["icon", "media"].includes(editableProperties[name]) || nodes.every(n => renderTarget(n, name))));
  if (!options.length) return;
  const values = await ask("CSS プロパティ", [["property", "名前", options[0], "text", options.map(key => [key, key])], ["value", "値", ""]], "保存");
  if (values) return edit("スタイルを編集", styleEdit(nodes, { [values.property]: values.value.trim() }));
}

// Swatches are inert. Never move image URLs or custom expressions supplied
// by the project into the trusted navigation or resource-loading context.
function sampleFor(values, text) {
  const frame = element("div", { class: "appearance" });
  const sample = element("span", {}, (text || "Ag あ").trim().slice(0, 36));
  const safe = value => value && value.length < 512 &&
    !/url\s*\(|image-set\s*\(|image\s*\(|var\s*\(|attr\s*\(|\\|\/\*/i.test(value);
  const apply = (node, key, value) => {
    if (safe(value) && CSS.supports(key, value)) node.style.setProperty(key, value);
  };
  for (const key of ["background", "background-color", "border", "border-radius", "box-shadow", "color"]) apply(sample, key, values[key]);
  for (const key of ["font-family", "font-weight", "font-style", "line-height", "letter-spacing", "text-align"]) apply(sample, key, values[key]);
  if (safe(values["font-size"])) sample.style.fontSize = "clamp(10px, " + values["font-size"] + ", 28px)";
  frame.append(sample);
  return frame;
}
const layoutProperties = {
  "flex-direction": ["flex"], "flex-wrap": ["flex"],
  "grid-template-columns": ["grid"], "grid-template-rows": ["grid"],
  "align-items": ["flex", "grid"], "justify-content": ["flex", "grid"], gap: ["flex", "grid"],
  top: ["positioned"], right: ["positioned"], bottom: ["positioned"], left: ["positioned"]
};
function layoutFields(target, styles) {
  const { mode, align, justify, positioned } = OGValues.layout(styles);
  const group = target.querySelector("[data-layout-context]");
  if (!group) return;
  group.dataset.layoutContext = mode;
  const axisLabels = mode === "grid" ? { "align-items": "項目 · " + align, "justify-content": "列 · " + justify }
    : { "align-items": "交差軸 · " + align, "justify-content": "主軸 · " + justify };
  for (const input of group.querySelectorAll("[data-property]")) {
    const key = input.dataset.property, modes = layoutProperties[key];
    if (!modes) continue;
    const visible = modes.includes(mode) || (positioned && modes.includes("positioned"));
    const row = input.closest("og-field");
    row.hidden = !visible;
    const options = group.querySelector('[data-options="' + key + '"]');
    if (options) options.hidden = !visible;
    if (axisLabels[key]) {
      const label = row.querySelector("[slot=label]");
      const value = translate(axisLabels[key]);
      if (label.textContent !== value) label.textContent = value;
      input.setAttribute("aria-label", value);
    }
  }
  group.querySelector("[data-layout-hint]").hidden = mode !== "flow";
}
function renderCSS(target, nodes) {
  const first = nodes[0];
  const keys = new Set(nodes.flatMap(n => Object.keys(n.cssVariables)));
  const controls = (block, names) => {
    for (const key of names) {
      block.append(styleControl(nodes, key));
      keys.delete(key);
    }
  };
  for (const item of first.renderingTargets || []) {
    if (!nodes.every(n => n.renderingTargets?.some(t => t.kind === item.kind))) continue;
    const block = section(translate(item.kind === "media" ? "画像・動画" : "アイコン"));
    block.append(element("small", { class: "hint mono" }, "<" + item.tagName + ">  " + item.relationSelector));
    controls(block, relatedProperties[item.kind]);
    target.append(block);
  }
  for (const [title, list] of cssSections) {
    const block = section(translate(title));
    const layout = title === "レイアウト" && nodes.length === 1;
    const relevant = list.filter(key => keys.has(key) || ["width", "height", "display", "position"].includes(key) ||
      (layout && (key === "padding" || key in layoutProperties)) ||
      (title === "テキスト" && first.capabilities.includes("edit-text")) ||
      (title === "外観" && ["background", "border-radius"].includes(key)));
    controls(block, relevant);
    if (layout) {
      block.dataset.layoutContext = "";
      block.append(element("span", { class: "hint", "data-layout-hint": "" }, translate("Flex または Grid にすると整列を指定できます。")));
    }
    if (relevant.includes("font-family") && nodes.every(n => canEditProperty(n, "font-family"))) {
      const picker = button("書体を選択…", () => chooseFont(nodes));
      picker.dataset.fontPicker = "";
      block.append(picker);
    }
    if (nodes.length === 1 && title === "外観") {
      const preview = element("div", { class: "sample", "aria-label": translate("値のプレビュー") });
      preview.append(sampleFor(first.cssResolvedValues, first.text));
      block.append(preview);
    }
    if (relevant.length) target.append(block);
  }
  const extra = section("CSS");
  controls(extra, [...keys].filter(key => !motions.includes(key) && !timelines.includes(key)));
  if (nodes.every(n => !n.locked && (!n.hasIncompleteCSSProvenance || n.canEditAnimation)))
    extra.append(button(translate("プロパティを追加…"), () => extraStyle(nodes)));
  if (media().length) extra.append(element("p", { class: "hint" }, media().join(" · ")));
  if (extra.querySelector("og-field, button, p")) target.append(extra);
  const motion = section(translate("アニメーション"), false);
  const context = first.animationContext;
  if (context && nodes.length === 1) motion.append(button(translate("親へ移動") + " · " + context.name, () =>
    selectLayer(context.key, {}, { reveal: true })));
  controls(motion, motions);
  const scroll = section(translate("スクロール連動"), false);
  controls(scroll, timelines);
  target.append(motion, scroll);
  if (nodes.length === 1) {
    const origin = section(translate("適用元"), false);
    for (const [key, source] of Object.entries(first.styleSources)) {
      const value = element("p", { class: "source" });
      value.append(element("b", {}, key), element("span", {}, sourceText(source)));
      origin.append(value);
    }
    if (origin.querySelector("p")) target.append(origin);
  }
}
