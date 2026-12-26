
function bindEditor() {
  const menu = id => () => popup(id);
  on("toggle-history", menu("history"));
  on("close-history", closePopup);
  on("undo", () => seek(-1, true));
  on("redo", () => seek(1, true));
  on("normal", () => switchMode("normal"));
  on("flow", () => switchMode("flow"));
  on("interact", toggleInteraction);
  for (const name of ["ruler", "guides", "grid"]) {
    on("show-" + name, () => setAid(name, $("show-" + name).checked), "change");
  }
  on("toggle-grid", () => toggleAid("grid"));
  on("toggle-ruler", () => toggleAid("ruler"));
  on("toggle-ruler", event => { event.preventDefault(); return addGuide(); }, "contextmenu");
  on("toggle-grid", async event => {
    event.preventDefault();
    const d = await ask(translate("グリッド"), [["step", translate("間隔"), preferences.gridSize || 8, "number"]]);
    if (d) { preferences.gridSize = clamp(d.step || 8, 1, 256); setAid("grid", true); }
  }, "contextmenu");
  for (const key of ["pointer", "hand", "note", "pen", "eraser", "lasso"]) on("tool-" + key, () => setTool(key));
  on("tool-pen", async event => {
    event.preventDefault();
    const value = await ask(translate("ペン"), [["width", translate("太さ"), preferences.penWidth || 3, "number"], ["color", translate("色"), preferences.penColor || "#e9503e", "color"]]);
    if (value) { preferences.penColor = value.color; preferences.penWidth = clamp(value.width || 3, 0.5, 100); savePreferences(); setTool("pen"); }
  }, "contextmenu");
  for (const key of ["fit", "zoom-out", "zoom-in", "zoom"]) on(key, () => canvas({ kind: "zoom", value: key }));
}
function cardViews() {
  const list = cards().filter(item => !item.isCanvasHidden).map(card => ({
    instance: card.internalID, card: card.internalID, path: card.path, label: pageName(card),
    width: card.canvas.width, height: card.canvas.height, frame: card.canvas, context: card.canvas.previewContext, language: previewLanguages.get(card.internalID)
  }));
  for (const reference of group()?.references || []) {
    const [, , , key, target] = reference.referenceID.split(":");
    const card = cardFor(key, reference.internalID);
    if (!card || !target) continue;
    list.push({ instance: reference.internalID, card: key, path: card.path, label: "↗ " + pageName(card),
      width: card.canvas.width, height: card.canvas.height, frame: reference, target, context: card.canvas.previewContext, language: previewLanguages.get(key) });
  }
  return list;
}
function updateTools() {
  pressed("normal", mode === "normal");
  pressed("flow", mode === "flow");
  for (const key of ["pointer", "hand", "note", "pen", "eraser", "lasso"]) pressed("tool-" + key, tool === key);
  pressed("toggle-grid", preferences.grid);
  pressed("toggle-ruler", preferences.ruler);
  pressed("interact", interacting);
  pressed("focus", !!focusKey);
  $("interact").title = interacting ? "ページ操作を終了 (Esc)" : translate("ページを操作 (I)");
}
function toolState() {
  return { tool, interacting, ruler: !!preferences.ruler, showGuides: !!preferences.guides, grid: !!preferences.grid, gridSize: clamp(Number(preferences.gridSize) || 8, 1, 256),
    penColor: preferences.penColor || "#e9503e", penWidth: preferences.penWidth || 3 };
}
function syncCanvas(options = {}) {
  if (!session || screenID !== "editor") return;
  canvas({ kind: "model", window: session.window, revision: session.revision, group: groupKey,
    views: cardViews(), marks: group()?.annotations || [], guides: group()?.guides || [],
    root: session.project.htmlRoot, active: activeInstance, selection: selectedKeys(), focus: focusKey || null,
    selectedMark: selectedMark?.id, mode, ...toolState(), generation, engine: requestedEngine, ready: readyEngine, ...options });
}
function syncSelection() {
  if (session) canvas({ kind: "select", active: activeInstance, selection: selectedKeys(), mark: selectedMark?.id });
}
function setTool(key) {
  tool = key;
  interacting = false;
  updateTools();
  canvas({ kind: "tools", ...toolState() });
}
function toggleFocus() {
  if (!focusKey && (!activeCard() || (activeCard().isCanvasHidden && !placedReference(activeInstance)))) return;
  focusKey = focusKey ? null : selectedKeys()[0] || { page: true };
  updateTools();
  syncCanvas({ center: true });
}
function switchMode(value) {
  mode = value;
  focusKey = null;
  updateTools();
  syncCanvas();
}
function toggleInteraction() {
  interacting = !interacting;
  tool = "pointer";
  updateTools();
  canvas({ kind: "tools", ...toolState() });
}
function toggleAid(name) {
  setAid(name, !preferences[name]);
}
function setAid(name, enabled) {
  preferences[name] = enabled;
  $("show-" + name).checked = enabled;
  savePreferences();
  if (session) {
    updateTools();
    canvas({ kind: "tools", ...toolState() });
  }
}
function markOf({ type, id }) {
  return group()?.[type === "guide" ? "guides" : type === "reference" ? "references" : "annotations"]?.find(a => a.internalID === id);
}
function markInspector(target) {
  const item = markOf(selectedMark);
  if (!item) { selectedMark = null; return; }
  const { type, id } = selectedMark;
  const change = patch => edit("キャンバス項目を変更", canvasOp("update", type, id, patch));
  $("selection-name").textContent = type === "reference" ? translate("参照") : type === "guide" ? translate("ガイド") : item.kind === "ink" ? translate("ペン") : translate("付箋");
  if (type === "guide") {
    const block = section(translate("ガイド"));
    block.append(field(translate("位置"), bindValue(control(item.position, "number"), value => change({ position: Number(value) }))));
    target.append(block);
  } else if (type === "reference") {
    frameControls(target, item, change);
    target.append(button(translate("参照元を開く  ↗"), () => openReference(item)),
      button(translate("参照 ID をコピー"), () => copyText(item.referenceID)));
  } else {
    if (item.kind === "stickyNote") {
      const note = section(translate("付箋"));
      const input = bindValue(control(item.text, "textarea"), text => change({ text }));
      input.setAttribute("aria-label", translate("付箋の内容"));
      note.append(input, field(translate("文字サイズ"), bindValue(control(item.fontSize || 16, "number"), value => change({ fontSize: Number(value) }))));
      for (const [name, label, fallback] of [["backgroundColor", translate("背景"), "#ffe88a"], ["textColor", translate("文字色"), "#231f14"]]) {
        note.append(field(label, bindValue(control(item[name] || fallback, "color"), color => change({ [name]: color }))));
      }
      target.append(note);
    }
    frameControls(target, item.frame, frame => change({ frame }));
    const reference = ["ogref", "annotation", segment, groupKey, id].join(":");
    const copy = button(translate("参照 ID をコピー"), () => copyText(reference));
    copy.title = reference;
    target.append(copy);
  }
  target.append(button(translate("削除"), deleteMark));
}
function deleteMark() {
  if (!selectedMark) return;
  const { type, id } = selectedMark;
  return edit("キャンバス項目を削除", canvasOp("delete", type, id), () => { selectedMark = null; });
}
async function addGuide() {
  const values = await ask(translate("ガイドを追加"), [["orientation", translate("向き"), "vertical", "text", [["vertical", translate("縦")], ["horizontal", translate("横")]]],
    ["position", translate("位置"), 0, "number"]]);
  if (values) return addMark("guide", values);
}
async function guideMenu({ id, orientation, position }) {
  if (!id) {
    const title = orientation === "vertical" ? translate("ここに垂直ガイドを追加") : translate("ここに水平ガイドを追加");
    if (Number.isFinite(position) && await choose(translate("ルーラー"), [["create", title]], position + " px")) {
      return addMark("guide", { orientation, position });
    }
    return;
  }
  const guide = markOf({ type: "guide", id });
  if (!guide) return;
  const action = await choose(translate("ガイド"), [["position", translate("位置を変更…")], ["delete", translate("ガイドを削除")]], guide.position + " px");
  if (action === "delete") return edit("ガイドを削除", canvasOp("delete", "guide", id));
  if (action === "position") {
    const axis = guide.orientation === "vertical" ? "X" : "Y";
    const value = await ask(translate("位置を変更"), [["position", axis, guide.position, "number"]]);
    if (value) return edit("ガイドの位置を変更", canvasOp("update", "guide", id, value));
  }
}
function chooseMark(type, id) {
  selectedMark = id ? { type, id } : null;
  selection = [];
  if (panel) panel.selected = [];
  syncSelection();
  renderLayers(true);
  renderInspector(false);
}
function addMark(type, item) {
  if (type === "guide" && !preferences.guides) setAid("guides", true);
  return edit("キャンバス項目を追加", canvasOp("add", type, null, item), result => {
    selectedMark = { type, id: result.id };
    selection = [];
  });
}
async function receiveMeasurement(data) {
  const input = documentKeys.get(data.instance);
  if (!input || input.revision !== data.measurement.revision || data.generation !== generation) return;
  const prior = metrics.get(data.instance);
  metrics.set(data.instance, data.measurement);
  if (data.instance === activeInstance) {
    if (JSON.stringify(prior?.media || []) !== JSON.stringify(data.measurement.media)) await inspect({ preserve: true });
    else updateMeasurement();
  }
}
async function hitSelection(data) {
  const view = cardViews().find(view => view.instance === data.instance);
  if (!view || data.generation !== generation) return;
  if (activeInstance !== data.instance || !panel) await selectCard(view.card, [], { instance: data.instance });
  const layer = layerByHit(data.hit);
  if (layer?.locked) return;
  await selectLayer(layer?.id, data.flags);
  if (data.menu && layer) return layerMenu();
  if (data.direct && engine === "system" && layer) {
    const node = panel?.selected[0];
    if (panel?.selected.length === 1 && typeof node.text === "string" && node.capabilities.includes("edit-text")) {
      const target = await directTextTarget(node, data.hit);
      if (data.instance !== activeInstance || !selection.includes(node.key) ||
          documentKeys.get(activeInstance)?.revision !== data.revision) return;
      directText = { ...target, key: node.key, instance: data.instance, revision: data.revision };
      canvas({ kind: "text", instance: data.instance, key: node.key, text: target.text, label: target.label, revision: data.revision });
    }
  }
}
function changeMark(data) {
  const operations = [];
  for (const patch of data.patches || []) {
    if (patch.type === "card") {
      const card = cards().find(c => c.internalID === patch.id);
      if (card) operations.push(updateCard(card, patch.value));
    } else if (["guide", "reference", "annotation"].includes(patch.type) && markOf(patch)) {
      operations.push(canvasOp(patch.remove ? "delete" : "update", patch.type, patch.id, patch.value));
    }
  }
  if (operations.length) return edit("キャンバスを変更", operations);
}
async function handleCanvas(data) {
  if (!session || !data || (data.window && data.window !== session.window)) return;
  if (data.generation != null && data.generation !== generation) return;
  switch (data.kind) {
    case "need": return requestPage(data);
    case "measurement": return receiveMeasurement(data);
    case "render":
      if (activeInstance === data.instance || !data.action || ["hit", "wheel"].includes(data.action.type)) enqueueRender({ instance: data.instance, generation: data.generation, action: data.action, scroll: data.scroll, measureOnly: data.measureOnly });
      break;
    case "pen-mode":
      if (!focusKey && !interacting && ["pen", "eraser"].includes(tool)) setTool(tool === "pen" ? "eraser" : "pen");
      break;
    case "busy": dragging = !!data.value; if (!dragging) finishSwitch(); break;
    case "hit": return hitSelection(data);
    case "activate": return selectCard(data.card, [], { instance: data.instance });
    case "guide-menu": return guideMenu(data);
    case "place-reference":
      if (group() && Number.isFinite(data.x) && Number.isFinite(data.y)) return referenceDialog({ x: data.x, y: data.y });
      break;
    case "card-menu": {
      const card = cards().find(item => item.internalID === data.instance);
      if (card) return cardMenu(card);
      break;
    }
    case "commit-text": {
      const target = directText;
      directText = null;
      if (target && target.key === data.key && target.instance === data.instance && target.revision === data.revision &&
          data.revision === documentKeys.get(activeInstance)?.revision && engine === "system" &&
          data.instance === activeInstance && selection.includes(data.key)) return target.save(data.text);
      throw Error(translate("編集対象が変わりました。もう一度テキストを選択してください。"));
    }
    case "transform": {
      const keys = selectedKeys();
      if (engine !== "system" || data.instance !== activeInstance || !keys.length ||
          data.revision !== documentKeys.get(activeInstance)?.revision || keys.length !== data.changes.length ||
          !keys.every((key, i) => key.layout &&
            (key.id ? key.id === data.changes[i].key.id : key.path === data.changes[i].key.path))) {
        canvas({ kind: "preview", changes: [] });
        return;
      }
      try {
        const operation = styleEdit(panel.selected, data.changes.map(change => change.values));
        if (operation.edits.length) await edit(data.resizing ? translate("要素のサイズを変更") : translate("要素を移動"), operation);
      } finally {
        canvas({ kind: "preview", changes: [] });
      }
      break;
    }
    case "erase": return edit("線の一部を消去", canvasOp("erase", null, null, data.value));
    case "add": return addMark(data.type, data.value);
    case "mark": {
      const reference = data.type === "reference" && placedReference(data.id);
      if (reference && activeInstance !== data.id) {
        await selectCard(reference.referenceID.split(":")[3], [], { instance: data.id });
      }
      return chooseMark(data.type, data.id);
    }
    case "patch": return changeMark(data);
    case "pose": $("zoom").textContent = Math.round(data.zoom * 100) + "%"; break;
    case "coordinates": $("coordinates").textContent = data.value; break;
    case "problem": throw Error(data.message);
    case "shortcut": return shortcut(data.key, data);
    case "dismiss": return modalClose ? closeDialog() : closePopup();
    case "escape": return escapeMode();
    case "link": {
      const target = cards().find(c => c.path === data.path);
      if (target) return selectCard(target.internalID, [], { center: true });
      status(translate("リンク先は現在のキャンバスにありません。"));
      break;
    }
  }
}
