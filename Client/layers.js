function layerTitle(item) {
  return item.name || item.htmlID || item.component || (item.text && !item.children ? item.text.trim() : "") || item.tag;
}
function layerByHit(hit) {
  if (!hit || !panel) return;
  if (hit.id) {
    const stable = panel.layers.filter(item => item.id === hit.id && item.tag === hit.tag);
    if (stable.length === 1) return stable[0];
    if (stable.length) return;
  }
  let path = hit.path;
  const source = panel.layers;
  while (path) {
    const matches = source.filter(item => item.domPath === path);
    if (matches.length === 1) return matches[0];
    const end = path.lastIndexOf(" > ");
    path = end < 0 ? "" : path.slice(0, end);
  }
}
async function openMaster(component) {
  const { components } = await host.call("query", { command: "component list" });
  const matches = components.filter(item => item.component === component);
  if (!matches.length) throw Error("Components に登録されたマスターがありません。");
  const master = matches.length === 1 ? matches[0].master : await choose(translate("マスターを開く"),
    matches.map(item => [item.master, item.path + " · " + item.master]));
  if (!master) return;
  const collection = session.project.collections.find(g => g.components.some(c => c.internalID === master));
  if (!collection || collection.isSidebarHidden) throw Error("Components の一覧でコレクションを再表示してください。");
  await changeGroup("components", collection.internalID, master);
  const layer = panel?.layers.find(layer => layer.tag !== "og-instance" && layer.component === component);
  if (layer) await selectLayer(layer.id, {}, { reveal: true });
}
function renderLayers(preserve = false) {
  const container = $("layers"), scrollTop = preserve ? container.scrollTop : 0;
  const search = $("find").value.trim().toLocaleLowerCase();
  const items = panel?.layers || [];
  const content = document.createDocumentFragment();
  let hiddenDepth = Infinity, focus;
  for (const item of items) {
    if (item.depth > hiddenDepth && !search) continue;
    hiddenDepth = Infinity;
    const name = layerTitle(item);
    if (search && ![name, item.tag, item.text, item.id, item.htmlID].some(v => v?.toLocaleLowerCase().includes(search))) continue;
    const active = selection.includes(item.id), expanded = !collapsed.has(item.id);
    const row = button("", event => selectLayer(item.id, keyInfo(event), { reveal: true }), "item");
    row.dataset.node = item.id;
    row.setAttribute("role", "treeitem");
    row.setAttribute("aria-level", item.depth + 1);
    row.setAttribute("aria-selected", active);
    row.setAttribute("aria-label", name);
    row.title = `<${item.tag}> ${item.domPath}`;
    row.style.paddingLeft = px(5 + Math.min(item.depth, 10) * 12);
    const line = instance("layer-template");
    const disclosure = slot(line, "disclosure", item.children ? expanded ? "▾" : "▸" : " ");
    if (item.children) {
      disclosure.onclick = event => {
        event.stopPropagation();
        if (expanded) collapsed.add(item.id); else collapsed.delete(item.id);
        renderLayers(true);
      };
      row.setAttribute("aria-expanded", expanded);
      if (!expanded) hiddenDepth = item.depth;
    }
    if (item.component || item.tag === "img" || item.tag === "a" || /^h[1-6]$|^p$/.test(item.tag)) {
      slot(line, "icon", item.component ? "◇" : item.tag === "img" ? "▧" : item.tag === "a" ? "↗" : "T");
    }
    slot(line, "name", name);
    slot(line, "state", item.locked ? "●" : item.hidden ? "◌" : "");
    row.append(line);
    row.draggable = !item.locked;
    row.ondragstart = event => {
      dragging = true;
      event.dataTransfer.setData("application/x-opengraphite-layer", item.id);
      event.dataTransfer.effectAllowed = "copyMove";
    };
    row.ondragend = () => { dragging = false; finishSwitch(); };
    row.ondragover = event => {
      if (event.dataTransfer.types.includes("application/x-opengraphite-layer")) {
        event.preventDefault();
        row.dataset.drop = dropPosition(event, row);
      }
    };
    row.ondragleave = () => { delete row.dataset.drop; };
    row.ondrop = guarded(event => {
      event.preventDefault();
      delete row.dataset.drop;
      const id = event.dataTransfer.getData("application/x-opengraphite-layer");
      if (!id || id === item.id || !items.find(i => i.id === id)) return;
      const copy = event.altKey;
      const options = { id, target: item.id, position: dropPosition(event, row) };
      if (copy) options["id-prefix"] = "copy-" + smallID().slice(0, 5);
      return edit(copy ? translate("レイヤーを複製") : translate("レイヤーを移動"), nodeOp(copy ? "copy" : "move", options), selectResult);
    });
    row.oncontextmenu = guarded(async event => {
      event.preventDefault();
      if (!selection.includes(item.id)) await selectLayer(item.id);
      await layerMenu();
    });
    row.onkeydown = guarded(event => {
      if (["ArrowDown", "ArrowUp"].includes(event.key)) {
        event.preventDefault();
        const offset = event.key === "ArrowDown" ? 1 : -1;
        const neighbour = Array.from(container.children)[Array.from(container.children).indexOf(row) + offset];
        if (neighbour) neighbour.focus();
      } else if (item.children && ["ArrowRight", "ArrowLeft"].includes(event.key)) {
        event.preventDefault();
        if ((event.key === "ArrowRight") !== expanded) disclosure.click();
      }
    });
    if (active) focus = row;
    content.append(row);
  }
  container.replaceChildren(content);
  container.scrollTop = scrollTop;
  if (!preserve && focus) focus.scrollIntoView({ block: "nearest" });
}
function dropPosition(event, row) {
  const r = row.getBoundingClientRect();
  const point = (event.clientY - r.y) / r.height;
  return point < 0.28 ? "before" : point > 0.72 ? "after" : "append";
}
function selectResult(result) {
  const node = result.insertedNodes?.[0] || result.node;
  const key = result.instance || (node?.referenceStability === "stable" ? node.internalID : node?.reference);
  selection = key ? [key] : [];
}
async function insertElement() {
  if (!panel) return;
  const target = panel.selected[0];
  const choices = [["frame", translate("フレーム")], ["text", translate("テキスト")], ["link", translate("リンク")], ["button", translate("ボタン")],
    ["image", translate("画像")], ["component", translate("コンポーネント…")], ["icon", translate("アイコン…")], ["html", translate("HTML を挿入…")]];
  const action = await choose(translate("要素を追加"), choices, target ? layerTitle({ name: target.id, tag: target.tagName }) : "body");
  if (!action) return;
  const id = target?.key || panel.body;
  if (!id) throw Error(translate("挿入する場所を選択してください。"));
  const position = !target || target.capabilities.includes("receive-children") ? "append" : "after";
  if (action === "component") {
    const { components } = await host.call("query", { command: "component list" });
    if (!components.length) throw Error(translate("Components で部品を作成してください。"));
    const entry = await choose(translate("部品を配置"), components.map(item => [item, item.component + " · " + item.path]));
    if (!entry) return;
    return edit("コンポーネントを配置", nodeOp("component insert", { id, position, master: entry.master, component: entry.component }), selectResult);
  }
  if (action === "icon") {
    const data = await ask(translate("アイコンを挿入"), [["name", "Lucide", "star"]], translate("挿入"));
    if (data) return edit("アイコンを挿入", nodeOp("icon insert", { id, position, name: data.name }), selectResult);
    return;
  }
  const key = smallID();
  const identity = `data-og-id="${action}-${key.slice(0, 5)}" data-og-internal-id="${key}"`;
  let html;
  switch (action) {
    case "frame": html = `<div ${identity} style="display: flex; flex-direction: column; gap: 12px; padding: 24px;"></div>`; break;
    case "text": html = `<p ${identity}>テキスト</p>`; break;
    case "button": html = `<button type="button" ${identity}>ボタン</button>`; break;
    case "link": html = `<a href="#" ${identity}>リンク</a>`; break;
    case "image": {
      const data = await ask(translate("画像を挿入"), [["src", translate("画像パス"), "assets/"], ["alt", translate("代替テキスト"), ""]], translate("挿入"));
      if (!data) return;
      html = `<img ${identity} src="${escapeHTML(data.src)}" alt="${escapeHTML(data.alt)}">`;
      break;
    }
    case "html": {
      const data = await ask(translate("HTML を挿入"), [["html", "HTML", "", "textarea"]], translate("挿入"));
      if (!data) return;
      html = data.html;
    }
  }
  return edit("要素を追加", nodeOp("html insert", { id, html, position }), selectResult);
}

function attributeOp(node, name, value) {
  return nodeOp(value === null ? "attr remove" : "attr set", { id: node.key, name, ...(value !== null && { value }) });
}
async function adopt(node) {
  const options = { scope: "node", reference: node.reference };
  const proposal = await host.call("query", { command: "node adopt", card: cardKey, options });
  if (!proposal.changed) return;
  const confirmed = await ask(translate("安定した参照 ID を付ける"), [], translate("ID を追加"),
    proposal.diff?.unifiedDiff || proposal.diff?.patch || translate("この要素の開始タグに編集用の ID を追加します。"));
  if (!confirmed) return;
  const op = nodeOp("adopt", { ...options, reference: proposal.targetReference });
  return edit("参照 ID を追加", { ...op, apply: true }, result => { selection = result.adoptedReferences.slice(0, 1); });
}
async function openReference(item) {
  const [, kind, group, card, node] = item.referenceID.split(":");
  await changeGroup(kind === "component-node" ? "components" : "pages", group, card);
  await selectLayer(node, {}, { reveal: true });
}
async function referenceDialog(position) {
  const data = await ask(translate("参照 ID から配置"), [["reference", translate("参照 ID"), ""]], translate("配置"),
    "Pages または Components のレイヤーからコピーした参照 ID を貼り付けてください。");
  if (data) return placeReference(data.reference.trim(), null, position);
}
function addReference(node) {
  if (node.referenceStability !== "stable") return adopt(node);
  const frame = currentMetrics()?.selected?.find(item => item.id === node.internalID)?.rect;
  return placeReference(node.reference, frame);
}
function placeReference(referenceID, frame, position) {
  const frames = cardViews().map(view => view.frame);
  const reference = { referenceID, x: position?.x ?? frames.reduce((max, item) => Math.max(max, item.x + item.width + 48), 0),
    y: position?.y ?? activeCard()?.canvas.y ?? 0, width: Math.max(80, Math.ceil(frame?.width || 320)),
    height: Math.max(48, Math.ceil(frame?.height || 180)) };
  return edit("参照を配置", canvasOp("add", "reference", null, reference), result => {
    const [, , , card, node] = referenceID.split(":");
    setActiveCard(card, [node], result.id);
    return { keepPosition: !!position };
  });
}
async function layerMenu() {
  const node = panel?.selected[0];
  if (!node) return;
  const action = await choose(translate("レイヤー"), [
    ["rename", translate("名前を変更…")], ["add", translate("要素を追加…")], ["copy", translate("複製")],
    ["group", translate("グループ化")], node.capabilities.includes("ungroup") && ["ungroup", translate("グループ解除")],
    ["focus", focusKey ? translate("フォーカスを解除") : translate("フォーカス")],
    ["hidden", node.hidden ? translate("表示") : translate("非表示")], ["lock", node.locked ? translate("ロック解除") : translate("ロック")],
    node.referenceStability === "stable" ? ["reference", translate("キャンバスに参照を配置")] : ["adopt", translate("安定した参照 ID を付ける…")],
    ["source", translate("HTML を編集…")], ["delete", translate("削除")]
  ], node.id || node.tagName);
  const id = node.key;
  if (node.locked && ![null, "lock", "focus", "reference"].includes(action)) throw Error(translate("先にロックを解除してください。"));
  switch (action) {
    case "rename": {
      const data = await ask(translate("名前を変更"), [["value", translate("表示 ID"), node.id || ""]]);
      if (data) return edit("レイヤー名を変更", nodeOp("rename", { id, value: data.value }), selectResult);
      break;
    }
    case "copy": return edit("複製", nodeOp("copy", { id, target: id, position: "after", "id-prefix": "copy-" + smallID().slice(0, 4) }), selectResult);
    case "group": return edit("グループ化", nodeOp("group", { id, member: selection.filter(key => key !== id) }), selectResult);
    case "ungroup": return edit("グループ解除", nodeOp("ungroup", { id }), () => { selection = []; });
    case "hidden": return edit("表示を変更", attributeOp(node, "hidden", node.hidden ? null : ""), selectResult);
    case "lock": return edit("ロックを変更", attributeOp(node, "data-og-locked", node.locked ? null : "true"), selectResult);
    case "add": return insertElement();
    case "focus": return toggleFocus();
    case "reference": return addReference(node);
    case "adopt": return adopt(node);
    case "source": {
      const { source } = await host.call("source", { card: cardKey, id });
      const data = await ask(translate("HTML を編集"), [["html", translate("要素"), source, "textarea"]], translate("保存"));
      if (data && data.html !== source) return edit("HTML を編集", nodeOp("html replace", { id, html: data.html }), selectResult);
      break;
    }
    case "delete": return deleteSelection();
  }
}
function deleteSelection() {
  if (selectedMark) return deleteMark();
  if (!selection.length || panel?.selected.some(node => node.locked)) return;
  const independent = panel.selected.filter(node => !panel.selected.some(parent =>
    node.locator.domPath.startsWith(parent.locator.domPath + " > ")));
  const operations = independent.reverse().map(node => nodeOp("delete", { id: node.key }));
  return edit("レイヤーを削除", operations, () => { selection = []; });
}
