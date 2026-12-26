function smallID() {
  return Array.from(crypto.getRandomValues(new Uint8Array(8)), n => n.toString(16).padStart(2, "0")).join("");
}
function uniqueID(base) {
  let id = base;
  for (let i = 2; allCards().some(card => card.id === id); i++) id = base + "-" + i;
  return id;
}
function groupTitle(item) { return item.title || item.id; }
function projectCommand(action, options, card = cardKey) {
  return { command: `project ${segment === "pages" ? "page" : "component"} ${action}`, card, options };
}
function layoutInput(card) {
  const frame = card.canvas || {};
  return [
    ["x", "X", frame.x, "number"], ["y", "Y", frame.y, "number"],
    ["width", "幅 (px)", frame.width || 1440, "number"], ["height", "高さ (px)", frame.height || 1200, "number"]
  ];
}
async function createGroup() {
  const data = await ask(segment === "pages" ? "チャプターを追加" : "コレクションを追加",
    [["title", translate("名前"), ""]], translate("追加"));
  if (data) return edit("グループを追加", canvasOp("newGroup", null, null, data), result => { groupKey = result.group; });
}
async function groupMenu() {
  const current = group();
  const hidden = groups().filter(g => g.isSidebarHidden);
  const action = await choose(groupTitle(current), [["rename", translate("名前を変更")], ["copy", translate("参照 ID をコピー")],
    groups().length - hidden.length > 1 && ["hide", "一覧から隠す"],
    hidden.length && ["restore", "非表示の一覧から戻す…"], ["delete", "空のグループを削除"]]);
  if (action === "copy") return copyText("ogref:" + (segment === "pages" ? "chapter" : "collection") + ":" + groupKey);
  if (action === "hide") return edit("グループを隠す", canvasOp("showGroup", null, null, { visible: false }));
  if (action === "restore") {
    const key = await choose(translate("一覧に戻す"), hidden.map(g => [g.internalID, groupTitle(g)]));
    if (key) return edit("グループを再表示", { ...canvasOp("showGroup", null, null, { visible: true }), group: key },
      () => { groupKey = key; });
  }
  if (action === "rename") {
    const value = await ask(translate("名前を変更"), [["title", translate("名前"), groupTitle(current)]]);
    if (value) await edit("グループ名を変更", canvasOp("renameGroup", null, null, value));
  } else if (action === "delete") {
    await edit("グループを削除", canvasOp("removeGroup"));
  }
}
async function createCard(duplicate = null) {
  const component = segment === "components", kind = component ? translate("コンポーネント") : translate("ページ");
  const actionName = component ? translate("コンポーネントを追加") : translate("ページを追加");
  const action = duplicate ? "add" : await choose(actionName, [
    ["create", translate("新規作成")], ["add", translate("既存の HTML を登録")], !component && activeCard() && ["duplicate", translate("選択中のページを別の幅で配置")]
  ]);
  if (!action) return;
  if (action === "duplicate") return createCard(activeCard());
  const id = uniqueID(duplicate?.id || (component ? "my-component" : "page"));
  const target = duplicate?.path || (component ? "_components/" : "") + id + ".html";
  const values = [
    ["id", translate("登録 ID"), id],
    ...(duplicate ? [] : [["path", translate("HTML パス"), target]]),
    ...(action === "create" ? [["title", translate("タイトル"), kind], ["lang", translate("言語"), "ja"]] : []),
    ["name", translate("配置名"), duplicate ? "Mobile" : "Desktop"],
    ["width", translate("幅"), duplicate ? 390 : component ? 720 : 1440, "number"],
    ["height", translate("高さ"), duplicate ? 844 : component ? 540 : 1200, "number"]
  ];
  const data = await ask(duplicate ? translate("別の幅で配置") : actionName, values, translate("追加"),
    duplicate ? target : `${session.project.htmlRoot}/ からの相対パスを指定します。`);
  if (!data) return;
  const key = data.id.trim();
  if (!key || !data.width || !data.height) throw Error(translate("登録 ID と正の寸法を入力してください。"));
  const options = {
    [component ? "component-id" : "page-id"]: key,
    [component ? "collection-id" : "chapter-id"]: groupKey || "main",
    path: duplicate ? target : data.path.trim(), name: data.name,
    x: cards().reduce((right, item) => Math.max(right, item.canvas.x + item.canvas.width + 96), 0), y: 0,
    width: data.width, height: data.height
  };
  if (action === "create") {
    Object.assign(options, { title: data.title.trim() || key, lang: data.lang });
  }
  const op = { ...projectCommand(action, options), allowDuplicate: !!duplicate };
  delete op.card;
  return edit(actionName, op, () => {
    setActiveCard(cards().find(c => c.id === key)?.internalID);
  });
}
function escapeHTML(text) {
  return String(text).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}
async function editPlacement(card) {
  const context = card.canvas.previewContext || {};
  const values = await ask(translate("配置とプレビュー"), [
    ["title", translate("表示名"), card.title || ""], ["name", translate("配置名"), card.canvas.name || ""],
    ...layoutInput(card),
    ["fieldMocks", translate("フィールド"), JSON.stringify(context.fieldMocks || {}, null, 2), "textarea"],
    ["placementMocks", translate("配置モック"), JSON.stringify(context.placementMocks || {}, null, 2), "textarea"]
  ], translate("保存"), "フィールドと配置モックは JSON で入力します。この配置だけに適用されます。");
  if (!values) return;
  values.fieldMocks = parseMap(values.fieldMocks);
  values.placementMocks = parseMap(values.placementMocks);
  return edit("配置を編集", updateCard(card, values));
}
async function cardMenu(card) {
  const action = await choose(pageName(card), [
    !card.isCanvasHidden && ["focus", focusKey && activeInstance === card.internalID ? translate("フォーカスを解除") : translate("ページにフォーカス")],
    ["layout", translate("配置とプレビュー…")], ["rename", translate("ファイル名を変更…")],
    segment === "pages" && ["duplicate", translate("別の幅で配置…")], ["hide", card.isCanvasHidden ? translate("キャンバスに表示") : translate("キャンバスから隠す")],
    ["copy", translate("参照 ID をコピー")], ["remove", translate("登録を解除…")],
    allCards().filter(item => item.path === card.path).length === 1 && ["delete", translate("完全に削除…")]], card.path);
  const key = card.internalID;
  switch (action) {
    case "focus":
      if (!focusKey || activeInstance !== key) await selectCard(key);
      return toggleFocus();
    case "layout": return editPlacement(card);
    case "duplicate": return createCard(card);
    case "hide": return edit("配置の表示を変更", updateCard(card, { isCanvasHidden: !card.isCanvasHidden }));
    case "copy": return copyText(`ogref:${segment === "pages" ? "page" : "component"}:${groupKey}:${key}`);
    case "rename": {
      const value = await ask(translate("ファイル名を変更"), [["path", translate("HTML パス"), card.path]], translate("変更"), translate("同名 CSS とプロジェクト内の参照も更新します。"));
      if (value) return edit("ファイル名を変更", projectCommand("rename", value, key));
      break;
    }
    case "delete":
      if (await ask(translate("完全に削除"), [], translate("ファイルを削除"), card.path + " と同名 CSS、登録、参照カードを削除します。"))
        return edit("ファイルを削除", { ...projectCommand("remove", {}, key), deleteFile: true });
      break;
    case "remove":
      if (await ask(translate("登録を解除"), [], translate("登録を解除"), card.path + " のファイルはそのまま残ります。"))
        return edit("登録を解除", projectCommand("remove", {}, key));
  }
}
function copyText(text) {
  if (!text) return;
  host.send({ op: "host.copy", text });
  status(translate("コピーしました。"));
}
function renderSidebar() {
  pressed("pages", segment === "pages");
  pressed("components", segment === "components");
  const choices = groups().filter(item => !item.isSidebarHidden || item.internalID === groupKey);
  $("group").replaceChildren(...choices.map(item => new Option(groupTitle(item), item.internalID)));
  $("group").value = groupKey || "";
  $("group").disabled = !group();
  $("group").title = translate("右クリックで名前、表示、参照 ID を操作");
  $("insert-element").disabled = !cardKey;
  $("cards").replaceChildren(...cards().map(card => {
    const item = button("", () => selectCard(card.internalID, [], { center: true }), "item");
    item.setAttribute("role", "listitem");
    item.dataset.card = card.internalID;
    item.setAttribute("aria-current", card.internalID === cardKey);
    item.title = card.path + " · " + card.canvas.width + " × " + card.canvas.height;
    const name = element("span", { class: "grow" }, pageName(card));
    const mark = element("span", { class: "muted", "aria-hidden": "true" }, card.isCanvasHidden ? "◌" : segment === "pages" ? "▤" : "◇");
    item.append(mark, name);
    if (card.canvas.name) item.append(element("small", { class: "muted" }, card.canvas.name));
    item.oncontextmenu = guarded(event => { event.preventDefault(); return cardMenu(card); });
    item.ondblclick = guarded(() => editPlacement(card));
    return item;
  }));
}
function bindProjects() {
  on("group", event => changeGroup(segment, event.target.value), "change");
  on("group", event => { event.preventDefault(); if (group()) return groupMenu(); }, "contextmenu");
  on("pages", () => changeGroup("pages"));
  on("components", () => changeGroup("components"));
  on("add-group", createGroup);
  on("add-card", () => createCard());
  on("insert-element", insertElement);
  on("find", () => renderLayers(), "input");
}
