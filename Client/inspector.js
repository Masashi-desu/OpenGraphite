function bindValue(input, save) {
  const current = () => input.type === "checkbox" ? input.checked : input.value;
  let baseline = current();
  input.onchange = guarded(async () => {
    const value = current();
    if (value === baseline) return;
    try { await save(value); baseline = value; }
    catch (error) {
      input.setAttribute("aria-invalid", "true");
      canvas({ kind: "preview", changes: [] });
      throw error;
    }
  });
  input.addEventListener("keydown", event => {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      if (input.type === "checkbox") input.checked = baseline;
      else input.value = baseline;
      canvas({ kind: "preview", changes: [] });
      input.blur();
    } else if (event.key === "Enter" && (input.tagName !== "TEXTAREA" || event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      input.blur();
    }
  });
  return input;
}
function bindScrub(label, input) {
  const key = input.dataset.property;
  if (OGValues.scrub(key, input.value) === undefined || input.hasAttribute("data-mixed")) return;
  label.className = "scrub";
  label.title = "左右にドラッグ · Shift で大きく、Option / Alt で細かく調整";
  label.onpointerdown = event => {
    if (event.button !== 0 || dragging || composing) return;
    const start = event.clientX, initial = input.value;
    if (OGValues.scrub(key, initial) === undefined) return;
    event.preventDefault();
    label.setPointerCapture(event.pointerId);
    dragging = true;
    label.onpointermove = current => {
      if (current.pointerId !== event.pointerId) return;
      const value = OGValues.scrub(key, initial, current.clientX - start, current);
      if (value === undefined || value === input.value) return;
      input.value = value;
      input.dispatchEvent(new Event("input"));
    };
    label.onpointerup = label.onpointercancel = label.onlostpointercapture = end => {
      if (end.pointerId !== event.pointerId) return;
      label.onpointermove = label.onpointerup = label.onpointercancel = label.onlostpointercapture = null;
      dragging = false;
      if (end.type !== "pointerup" || input.value === initial) {
        input.value = initial;
        canvas({ kind: "preview", changes: [] });
      } else input.dispatchEvent(new Event("change"));
      finishSwitch();
    };
  };
}
function nodeProperties(nodes) {
  const first = nodes[0];
  const target = $("properties");
  if (nodes.length === 1 && first.tagName === "og-instance" && first.attributes["data-og-component"]) {
    const name = first.attributes["data-og-component"];
    const link = button(translate("マスターを開く  ↗"), () => openMaster(name));
    link.dataset.master = name;
    const instance = section(translate("コンポーネント"));
    instance.append(element("span", { class: "mono" }, name), link);
    target.append(instance);
  }
  if (nodes.length === 1 && !first.locked) {
    if (first.capabilities.includes("edit-text") && typeof first.text === "string") {
      const text = section(translate("内容"));
      const input = control(first.text, "textarea");
      input.dataset.text = "true";
      input.setAttribute("aria-label", translate("テキスト"));
      bindValue(input, value => edit("テキストを変更", nodeOp("text set", { id: first.key, value }), selectResult));
      text.append(input);
      if (!first.attributes["data-i18n-key"]) text.append(button(translate("翻訳キーを設定…"), () => setTranslationKey(first)));
      target.append(text);
    }
    if (first.attributes["data-i18n-key"]) guarded(translationFields)(target, first);
  }
  const locked = nodes.some(n => n.locked);
  if (first.capabilities.includes("edit-layout")) renderCSS(target, nodes);
  if (!locked && nodes.length === 1) renderAttributes(first);
  target.append(button(translate("レイヤー操作…"), layerMenu));
}
function renderAttributes(node) {
  const block = section("HTML", false);
  const names = new Set(Object.keys(node.attributes).filter(k => editableAttributes.includes(k)));
  if (node.capabilities.includes("edit-link")) names.add("href").add("target");
  if (node.tagName === "img") names.add("alt").add("src");
  if (node.capabilities.includes("edit-control")) names.add("aria-label");
  for (const name of names) {
    const attr = control(node.attributes[name] || "");
    if (name === "hidden" || name === "data-og-locked") continue;
    if (node.attributes["data-i18n-key"] && (name === "data-i18n-key" || name.startsWith("data-og-text-variant-"))) continue;
    bindValue(attr, value => edit(name + " を変更", attributeOp(node, name, value), selectResult));
    block.append(field(name, attr));
  }
  block.append(button(translate("属性を編集…"), async () => {
    const data = await ask(translate("HTML 属性"), [["name", translate("属性"), "", "text", editableAttributes.map(name => [name, name])],
      ["value", translate("値"), ""], ["remove", translate("属性を削除"), false, "checkbox"]]);
    if (data) return edit("属性を編集", attributeOp(node, data.name, data.remove ? null : data.value), selectResult);
  }));
  if (node.attributes["data-og-icon-name"]) {
    block.append(button(translate("アイコンを変更…"), async () => {
      const values = await ask(translate("アイコン"), [["name", "Lucide", node.attributes["data-og-icon-name"]]]);
      if (values) return edit("アイコンを変更", nodeOp("icon set", { id: node.key, name: values.name }), selectResult);
    }));
  }
  $("properties").append(block);
}

async function editLanguage() {
  const doc = panel.document;
  const options = await ask(translate("文書の言語と方向"), [
    ["lang", "lang", doc.lang || ""], ["lang-source", translate("言語の指定"), doc.langSource || "literal", "text", [["literal", translate("固定")], ["binding", translate("フィールド")]]],
    ["lang-field", translate("フィールド"), doc.langField || ""], ["dir", "dir", doc.dir || "", "text", [["", translate("未指定")], ["ltr", translate("左から右")], ["rtl", translate("右から左")], ["auto", translate("自動")]]],
    ["dir-source", translate("方向の指定"), doc.dirSource || "literal", "text", [["literal", translate("固定")], ["binding", translate("フィールド")], ["auto", translate("言語に合わせる")]]],
    ["dir-field", translate("フィールド"), doc.dirField || ""]
  ]);
  if (options) return edit("文書の言語を変更", projectCommand("document", options));
}
async function editFamily() {
  const data = await ask(translate("言語別の書体"), [["locale", translate("言語"), "default"], ["value", "font-family", "system-ui, sans-serif"]]);
  if (data) return saveFamily(data.locale, data.value);
}
function saveFamily(locale, value) {
  return edit("書体を変更", { command: value.trim() ? "locale-typography set" : "locale-typography remove",
    card: cardKey, options: { locale, value } });
}
function saveToken(name, value) {
  return edit("デザイントークンを変更", { command: value.trim() ? "design-token set" : "design-token remove", options: { name, value } });
}
function renderTokens() {
  const target = $("tokens");
  target.replaceChildren();
  if (!panel) return;
  const font = section(translate("書体"));
  for (const item of panel.typography?.declarations || []) {
    font.append(field(item.locale, bindValue(control(item.value), value => saveFamily(item.locale, value))));
  }
  font.append(button(translate("言語別の書体を追加…"), editFamily));
  const translations = button(translate("翻訳の設定…"), setupTranslations);
  translations.dataset.translationSetup = "";
  target.append(button(translate("文書の言語と方向…"), editLanguage), translations, font);
  const list = section(translate("デザイントークン"));
  list.append(button(translate("新しいトークン…"), async () => {
    const data = await ask(translate("デザイントークン"), [["name", translate("変数名"), "--"], ["value", translate("CSS 値"), ""]]);
    if (data) return saveToken(data.name, data.value);
  }));
  for (const token of panel.tokens || []) {
    const row = element("label", { class: "field" });
    const input = bindValue(control(token.value), value => saveToken(token.name, value));
    row.append(element("span", {}, token.name), input);
    list.append(row);
  }
  target.append(list);
  target.append(button(translate("プロジェクトを検証"), validateProject), button(translate("デザインのビルド結果を確認"), () => previewDesign()));
}
async function validateProject() {
  const result = await host.call("query", { command: "validate" });
  const diagnostics = result.diagnostics || [];
  if (!diagnostics.length) { status(translate("検証完了 · 診断 0 件")); return; }
  await choose(translate("検証結果"), [["close", translate("閉じる")]], diagnostics.map(d => d.message).join("\n"));
}
function frameControls(target, frame, change) {
  const block = section(translate("配置"));
  for (const [key, label] of [["x", "X"], ["y", "Y"], ["width", translate("幅")], ["height", translate("高さ")]]) {
    const input = bindValue(control(frame[key] ?? 0, "number"), value => change({ [key]: Number(value) }));
    input.step = "any";
    input.dataset.frame = key;
    block.append(field(translate(label), input));
  }
  target.append(block);
}
let computedExpanded = false;
function updateMeasurement() {
  const info = $("selection-info");
  const measurement = currentMetrics();
  const selected = selectedMeasurement();
  info.replaceChildren();
  if (selectedMark) return;
  if (panel?.selected?.length) {
    const first = panel.selected[0];
    info.append(element("span", { class: "mono" }, first.tagName + (first.attributes.id ? "#" + first.attributes.id : "")));
    const marker = first.referenceStability === "stable" ? translate("安定 ID") : translate("一時参照");
    info.append(element("span", { class: "source", "data-stability": first.referenceStability },
      marker + " · " + ({ complete: translate("注釈あり"), partial: translate("一部の注釈"), none: translate("注釈なし") })[first.annotationStatus]));
    const sample = $("properties").querySelector(".sample");
    layoutFields($("properties"), selected?.styles || first.cssResolvedValues);
    if (sample) sample.replaceChildren(sampleFor(selected?.styles || first.cssResolvedValues, first.text));
    if (selected) {
      const r = selected.rect;
      info.append(element("span", { class: "mono", "data-dimensions": "" },
        [r.width, r.height].map(n => Number(n.toFixed(2))).join(" × ") + " px"));
      const computed = element("details", { class: "computed" });
      computed.append(element("summary", {}, translate("ブラウザの計算値")));
      for (const key of ["display", "position", "visibility", "content-visibility"]) {
        computed.append(element("p", { class: "mono" }, key + "  " + (selected.styles[key] || "—")));
      }
      computed.open = computedExpanded;
      computed.ontoggle = () => { if (computed.isConnected) computedExpanded = computed.open; };
      info.append(computed);
    }
    for (const input of $("properties").querySelectorAll("[data-property][data-caption]")) {
      if (input.dataset.rendered) continue;
      const computed = selected?.styles[input.dataset.property] || "";
      if (!input.hasAttribute("data-mixed")) input.placeholder = computed;
      input.title = input.dataset.caption + (computed ? " · 計算値 " + computed : "");
      input.parentElement.title = input.title + (input.readOnly ? " · 読み取り専用" : "");
    }
    if (first.hasIncompleteCSSProvenance) info.append(element("small", { class: "warning" }, first.animated && first.canEditAnimation
      ? translate("アニメーションの設定だけを編集できます。") : translate("CSS の適用元を確定できないため読み取り専用です。")));
  } else if (activeCard()) {
    info.append(element("span", { class: "mono" }, activeCard().path));
  }
  if (measurement?.language && previewLanguages.has(cardKey)) {
    info.append(element("span", { class: "mono", "data-preview-language": measurement.language },
      "プレビュー · " + measurement.language));
  }
  const diagnostics = [...(documentKeys.get(activeInstance)?.diagnostics || []), ...(measurement?.diagnostics || [])];
  for (const item of new Set(diagnostics.slice(0, 4))) info.append(element("small", { class: "warning" }, item));
}
function renderInspector(preserve) {
  const target = $("properties");
  const scroller = target.parentElement;
  const scrollTop = preserve ? scroller.scrollTop : 0;
  const nodes = panel?.selected || [], card = activeCard();
  $("copy-reference").disabled = !panel;
  $("focus").disabled = !card && !focusKey;
  pressed("focus", !!focusKey);
  target.replaceChildren();
  $("selection-name").textContent = nodes.length > 1 ? nodes.length + " 件を選択" : nodes[0]?.id || nodes[0]?.tagName ||
    (card && pageName(card)) || translate("インスペクタ");
  if (selectedMark) markInspector(target);
  else if (nodes.length) nodeProperties(nodes);
  else if (placedReference(activeInstance)) {
    const reference = placedReference(activeInstance);
    frameControls(target, reference, patch => edit("参照の配置を変更", canvasOp("update", "reference", activeInstance, patch)));
    target.append(button(translate("参照元を開く  ↗"), () => openReference(reference)));
  } else if (card) {
    frameControls(target, card.canvas, change => edit("配置を変更", updateCard(card, change)));
    target.append(button(translate("配置とプレビュー…"), () => editPlacement(card)), button(translate("ページ操作…"), () => cardMenu(card)),
      button(translate("ガイドを追加…"), addGuide), button(translate("プロジェクトを検証"), validateProject));
    if (panel?.diagnostics?.length) target.append(element("output", {}, panel.diagnostics[0].message));
  } else target.append(button(translate("追加"), () => createCard()));
  if (!nodes.length && !selectedMark && group()) target.append(button(translate("参照 ID から配置…"), () => referenceDialog()));
  renderTokens();
  updateMeasurement();
  scroller.scrollTop = scrollTop;
}
function bindInspector() {
  on("copy-reference", () => copyText(panel?.selected[0]?.reference || panel?.reference));
  on("focus", toggleFocus);
  for (const id of ["properties", "tokens"]) on(id, event => event.preventDefault(), "submit");
}
