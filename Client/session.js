let screenID = "welcome";
let preferences = {}, appVersion, systemVersion;
const previewLanguages = new Map();
let session, panel, segment = "pages", groupKey, cardKey, selection = [];
let selectedMark, activeInstance, mode = "normal", focusKey, tool = "pointer", interacting = false;
let directText;
let panelRequest = 0, composing = false, dragging = false, mutationPending = 0;
let commitChain = Promise.resolve(), polling = false;
const metrics = new Map();
const collapsed = new Set();
const documentKeys = new Map();
const canvas = data => host.send({ op: "host.canvas", data });
const groups = () => session?.project[segment === "pages" ? "chapters" : "collections"] || [];
const group = () => groups().find(item => item.internalID === groupKey);
const cards = () => group()?.[segment] || [];
const placedReference = id => group()?.references?.find(ref => ref.internalID === id);
function cardFor(key, instance) {
  const reference = placedReference(instance);
  if (reference && reference.referenceID.split(":")[3] === key) return allCards().find(c => c.internalID === key);
  return cards().find(c => c.internalID === key);
}
const activeCard = () => cardFor(cardKey, activeInstance);
const allCards = () => [...(session?.project.chapters || []).flatMap(g => g.pages),
  ...(session?.project.collections || []).flatMap(g => g.components)];
const pageName = card => card.title || card.path.split("/").pop();
const revision = () => ({ window: session.window, revision: session.revision });
const currentMetrics = () => metrics.get(activeInstance || cardKey);
const media = () => currentMetrics()?.media || [];
const locked = () => composing || dragging || mutationPending > 0;
const visibleGroup = () => groups().find(g => !g.isSidebarHidden) || groups()[0];

// A layout response can arrive after a selection change in the same document.
// Only show a browser measurement for the exact node the Inspector describes.
function selectedMeasurement() {
  const first = panel?.selected?.[0];
  if (!first) return;
  return currentMetrics()?.selected?.find(item => first.referenceStability === "stable"
    ? item.id === first.internalID : item.path === first.locator.domPath);
}
function clearMeasurements() {
  const appliedMedia = media();
  metrics.clear();
  documentKeys.clear();
  updateMeasurement();
  if (appliedMedia.length) guarded(inspect)({ preserve: true });
}
function selectedKeys() {
  return (panel?.selected || []).map(node => {
    const css = node.cssVariables;
    const anchor = (start, end) => (!css[start] || css[start] === "auto") && css[end] && css[end] !== "auto" ? end : start;
    const identity = node.referenceStability === "stable" ? { id: node.internalID } : { path: node.locator.domPath };
    return { ...identity, layout: !node.locked && !node.hasIncompleteCSSProvenance && node.capabilities.includes("edit-layout"),
      draggable: !node.locked && node.capabilities.includes("drag-position"),
      horizontal: anchor("left", "right"), vertical: anchor("top", "bottom") };
  });
}
// Moving between two placements of the same source also changes which
// viewport owns Focus, page input and Inspector measurements.
function setActiveCard(key, nodes = [], instance = key) {
  const changed = key !== cardKey || instance !== activeInstance;
  if (changed) {
    panelRequest++;
    panel = undefined;
    directText = focusKey = null;
    interacting = false;
  }
  cardKey = key;
  activeInstance = instance;
  selection = [...new Set(nodes)];
  selectedMark = null;
  return changed;
}
function normalized() {
  if (!group() || group().isSidebarHidden) groupKey = visibleGroup()?.internalID;
  const card = activeCard();
  if (!card) {
    const first = cards().find(c => !c.isCanvasHidden) || cards()[0];
    if (first || cardKey || activeInstance) setActiveCard(first?.internalID);
  } else if (!placedReference(activeInstance)) {
    if (activeInstance !== cardKey) setActiveCard(cardKey);
    if (card.isCanvasHidden) {
      focusKey = null;
      interacting = false;
    }
  }
}
function clearDocument() {
  directText = null;
  panelRequest++;
  panel = undefined;
  selection = [];
  selectedMark = null;
  focusKey = null;
  activeInstance = cardKey;
  interacting = false;
  metrics.clear();
  documentKeys.clear();
  clearRequests();
}
async function opened(data) {
  if (!data) return;
  await resetEngine();
  checkingDesign = false;
  host.send({ op: "host.endCheck" });
  session = data;
  previewLanguages.clear();
  segment = data.project.chapters?.length ? "pages" : "components";
  groupKey = cardKey = undefined;
  mode = "normal";
  tool = "pointer";
  collapsed.clear();
  clearDocument();
  normalized();
  clearError();
  host.send({ op: "host.title", title: session.project.name + " — OpenGraphite" });
  $("project-name").textContent = session.project.name;
  $("history").hidden = true;
  $("engine-menu").hidden = true;
  showScreen("editor");
  renderProject();
  syncCanvas({ reset: true });
  await inspect();
}

function renderProject() {
  normalized();
  renderSidebar();
  renderHistory();
  updateTools();
  $("project-name").textContent = session.project.name;
}
async function inspect({ preserve = false } = {}) {
  const sequence = ++panelRequest;
  if (!session || !cardKey) {
    panel = undefined;
    renderLayers();
    renderInspector();
    return;
  }
  const options = { card: cardKey, selection, media: media(), project: true };
  const result = await host.call("inspect", options);
  if (sequence !== panelRequest || cardKey !== result.card) return;
  panel = result;
  if (selection.length) selection = result.selected.map(node => node.key);
  renderLayers(preserve);
  renderInspector(preserve);
  syncSelection();
}
async function selectCard(key, nodes = [], options = {}) {
  const card = cardFor(key, options.instance);
  if (!card) return;
  const newInstance = setActiveCard(key, nodes, options.instance);
  renderSidebar();
  updateTools();
  if (newInstance || options.center) syncCanvas({ center: !!options.center });
  await inspect();
}
async function selectLayer(id, flags = {}, options = {}) {
  let keys = id ? [id] : [];
  if (id && flags.command) keys = selection.includes(id) ? selection.filter(k => k !== id) : [...selection, id];
  else if (id && flags.shift && selection.length && panel) {
    const order = panel.layers.map(item => item.id);
    const a = order.indexOf(selection[0]), b = order.indexOf(id);
    if (a >= 0 && b >= 0) keys = order.slice(Math.min(a, b), Math.max(a, b) + 1);
  }
  selectedMark = null;
  selection = keys;
  await inspect({ preserve: true });
  if (options.reveal) canvas({ kind: "reveal", instance: activeInstance, keys: selectedKeys() });
}
function changeGroup(nextSegment, key, target) {
  segment = nextSegment;
  groupKey = key;
  cardKey = undefined;
  clearDocument();
  if (target) activeInstance = cardKey = target;
  normalized();
  $("find").value = "";
  renderProject();
  syncCanvas({ reset: true });
  return inspect();
}

function recordAction(op, payload, next) {
  if (!session) return Promise.resolve();
  const scope = session.window;
  mutationPending++;
  const task = async () => {
    try {
      if (scope !== session?.window) throw Error("編集するプロジェクトが変わりました。");
      const request = typeof payload === "function" ? payload() : payload;
      if (!request) return;
      $("save-state").textContent = translate("保存中…");
      const state = await host.call(op, { ...request, ...revision() });
      if (scope !== session?.window) return;
      await accept(state, next);
      return state.result;
    } finally {
      mutationPending--;
      if (!locked()) finishSwitch();
    }
  };
  const result = commitChain.then(task);
  commitChain = result.catch(() => {});
  return result;
}
function edit(label, operations, next) {
  const batch = Array.isArray(operations) ? operations : [operations];
  const first = batch[0], selected = panel?.selected?.[0];
  const mark = first?.kind && first.id ? markOf(first) : first?.value;
  const layer = first?.command === "styles" || first?.command?.startsWith("node ");
  const kind = mark?.kind || first?.kind || (layer ? selected?.tagName : null) ||
    (first?.command?.startsWith("design-token") ? "token" : segment);
  const name = (layer && (selected?.id || selected?.attributes?.id || selected?.tagName)) ||
    mark?.text || first?.options?.name || first?.options?.path || activeCard()?.path || group()?.title || "";
  return recordAction("edit", { label, name, kind, operations: batch }, next);
}
function nodeOp(command, options, key = cardKey) { return { command: "node " + command, card: key, options }; }
function canvasOp(action, kind, id, value) { return { command: "canvas", action, segment, group: groupKey, kind, id, value }; }
function updateCard(card, value) { return canvasOp("updateCard", null, card.internalID, value); }

async function accept(data, next) {
  if (!data || data.window !== session?.window || data.revision < session.revision) return;
  const oldGroup = groupKey, oldInstance = activeInstance;
  session = data;
  const view = typeof next === "function" && next(data.result);
  normalized();
  if (selectedMark && !markOf(selectedMark)) selectedMark = null;
  const reset = oldGroup !== groupKey;
  if (reset) clearDocument();
  const dirty = data.changed || [];
  for (const [key, input] of documentKeys) {
    if (data.refresh || dirty.some(file => input.dependencies?.includes(file))) {
      metrics.delete(key);
      documentKeys.delete(key);
    }
  }
  clearError();
  updateMeasurement();
  renderProject();
  syncCanvas({ changed: dirty, reset, refresh: !!data.refresh, center: !view?.keepPosition && oldInstance !== activeInstance });
  await inspect({ preserve: true });
  if (data.external) status("外部の変更を読み込みました。");
  if (checkingDesign && !data.external) await previewDesign(true);
}
function seek(position, relative = false) {
  // An edit can still be queued when Undo is pressed. Resolve a relative
  // position only after every earlier save has completed.
  return recordAction("history", () => {
    const history = session.history;
    const cursor = relative ? history.cursor + position : position;
    if (cursor >= 0 && cursor <= history.entries.length && cursor !== history.cursor) return { cursor };
  });
}
function renderHistory() {
  const { entries, cursor } = session.history;
  $("undo").disabled = cursor === 0;
  $("redo").disabled = cursor === entries.length;
  const icons = { pages: "▤", components: "◇", "og-instance": "◇", stickyNote: "◩", ink: "✎", reference: "↗",
    guide: "┊", token: "◉", a: "↗", img: "▧", svg: "✧", p: "T" };
  const formatter = new Intl.DateTimeFormat(document.documentElement.lang, { timeStyle: "medium" });
  $("timeline").replaceChildren(...[{ label: translate("開いた時点") }, ...entries].map(({ label, name, kind, time }, index) => {
    const row = element("li");
    const item = button("", () => seek(index), "entry");
    item.setAttribute("aria-current", index === cursor);
    if (index > cursor) item.classList.add("undone");
    const group = element("span", { class: "grow" });
    group.append(element("span", {}, translate(label)));
    if (name) group.append(element("small", {}, name));
    item.append(element("span", { class: "operation", "aria-hidden": "true" }, index ? icons[kind] || "□" : "◷"), group);
    if (time) item.append(element("time", { datetime: new Date(time).toISOString() }, formatter.format(time)));
    item.title = [name, kind, label].filter(Boolean).join(" · ");
    row.append(item);
    return row;
  }).reverse());
}

async function poll(force = false) {
  if (!session || locked() || polling || modalClose || fieldTarget(deepFocus()) || screenID !== "editor") return;
  polling = true;
  try {
    const state = await host.call(force ? "reload" : "poll");
    if (state) await accept(state);
  } catch (error) {
    if (force || $("inspector-error").hidden) report(error);
  } finally { polling = false; }
}
function deepFocus() {
  let focus = document.activeElement;
  while (focus?.shadowRoot?.activeElement) focus = focus.shadowRoot.activeElement;
  return focus;
}
let checkingDesign = false;
async function previewDesign(rebuild = false) {
  if (!session) return;
  if (!rebuild && checkingDesign) {
    checkingDesign = false;
    status("デザイン確認の自動更新を停止しました。");
    return;
  }
  try {
    await host.call("host.check");
    checkingDesign = true;
    if (!rebuild) status("保存時にデザインの確認画面を更新します。");
  } catch (error) {
    report(Error("確認画面のビルドに失敗しました。 " + error.message));
  }
}
