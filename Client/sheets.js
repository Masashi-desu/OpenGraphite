// One sheet per placement, including object references. Pan/zoom only affects
// the compositor. The CSS viewport always remains the authored page size.
let scheduledLoad, auxiliary, beforeFocus;
function sheetFor(instance) { return sheets.get(instance); }
function message(text, error = false) {
  const area = byID("message");
  area.classList.toggle("error", error);
  area.hidden = !text;
  area.textContent = text;
}
function sizeBox(el, frame) {
  Object.assign(el.style, { left: px(frame.x), top: px(frame.y), width: px(frame.width), height: px(frame.height) });
}
function handles(container, kind, edges = directions) {
  for (const edge of edges) {
    const grip = element("span", { class: "grip " + kind, "data-edge": edge, "aria-hidden": "true" });
    grip.style.left = edge.includes("w") ? "0%" : edge.includes("e") ? "100%" : "50%";
    grip.style.top = edge.includes("n") ? "0%" : edge.includes("s") ? "100%" : "50%";
    grip.style.cursor = edge + "-resize";
    container.append(grip);
  }
}
function createSheet(view) {
  const card = element("section", { class: "sheet", "data-instance": view.instance, "aria-label": view.label });
  const body = element("div", { class: "sheet-body" });
  const title = element("header", { tabindex: "0", role: "button" });
  card.append(title, body);
  handles(card, "sheet-handle");
  deck.append(card);
  title.onkeydown = event => {
    if (event.key === "Enter" || event.key === " ") notify({ kind: "activate", card: view.card, instance: view.instance });
  };
  return { card, body, title, view, scroll: null, offset: { x: 0, y: 0, scale: 1 }, requested: false };
}
function placeholder(sheet, reason = "") {
  const blank = element("div", { class: "blank" });
  blank.append(element("span", {}, reason || sheet.view.label));
  sheet.body.replaceChildren(blank);
}
function detach(sheet, clear = false) {
  clearTimeout(sheet.timeout);
  sheet.port?.close();
  if (sheet.content?.tagName === "IMG") sheet.content.removeAttribute("src");
  sheet.port = sheet.content = sheet.input = null;
  sheet.overview = false;
  sheet.requested = false;
  sheet.selection = "";
  if (clear) { sheet.measurement = sheet.problem = null; delete sheet.card.dataset.revision; delete sheet.card.dataset.engine; }
  placeholder(sheet);
}
function applyModel(next) {
  const previous = model;
  const reset = !previous || previous.window !== next.window || previous.group !== next.group || next.reset;
  const switched = !previous || previous.generation !== next.generation;
  if (reset) {
    beforeFocus = undefined;
    picked.clear();
    pendingHit = null;
    if (drawing) finishGesture(null, true);
    for (const sheet of sheets.values()) detach(sheet, true);
    sheets.clear();
    deck.replaceChildren();
    auxiliary = null;
    endEdit(true);
  }
  model = next;
  if (reset || switched) message(next.ready ? "" : next.engine + " …");
  for (const [id, sheet] of sheets) {
    if (!next.views.some(view => view.instance === id)) {
      detach(sheet, true);
      sheet.card.remove();
      sheets.delete(id);
    }
  }
  for (const view of next.views) {
    const id = view.instance;
    let sheet = sheetFor(id);
    if (!sheet) { sheet = createSheet(view); sheets.set(id, sheet); placeholder(sheet); }
    const old = sheet.view;
    const signature = v => JSON.stringify([v.path, v.width, v.height, v.context, v.target, v.language]);
    const obsoleteRequest = previous?.revision !== next.revision && sheet.requested && !sheet.input;
    const stale = next.refresh || switched || obsoleteRequest || signature(old) !== signature(view) ||
      next.changed?.some(file => sheet.input?.dependencies?.includes(file));
    if (stale) { detach(sheet, true); if (id === auxiliary) auxiliary = null; }
    sheet.view = view;
    const { card, title } = sheet;
    card.hidden = !!next.focus && next.active !== id;
    card.classList.toggle("active", next.active === id);
    card.classList.toggle("focused", !!next.focus);
    if (!next.focus || next.active !== id) card.style.clipPath = "";
    title.replaceChildren(element("b", {}, view.label + (view.frame.name ? "  ·  " + view.frame.name : "")), element("span"));
    updateContent(sheet);
    updateSheetState(sheet);
  }
  if (next.ready) message(next.views.length || next.marks.length ? "" : "＋ からページや部品を追加できます");
  drawAnnotations();
  applyTools(next);
  if (next.focus && !previous?.focus) beforeFocus = { ...pose };
  if (previous?.focus && !next.focus && beforeFocus && previous.active === next.active) {
    pose = beforeFocus;
    beforeFocus = undefined;
    drawViewport();
  } else if (reset || next.center) {
    const sheet = activeSheet();
    if (sheet) sheet.centerOnLoad = (!!next.focus || !!sheet.view.target) && !sheet.measurement;
    centerActive();
  } else drawViewport();
  drawFlow();
  // Start the selected page as soon as the new revision is accepted. The
  // deferred pass coalesces visibility changes for neighbouring sheets.
  if (next.ready && activeSheet()) need(activeSheet());
  scheduleLoad();
}
function updateSheetState(sheet, initial = false) {
  if (!model) return;
  const active = sheet.view.instance === model.active;
  const keys = active ? model.selection : [];
  const focus = active ? model.focus : null;
  const value = JSON.stringify([keys, focus, model.interacting]);
  if (sheet.selection === value) return;
  if (sheet.port) {
    sheet.port.postMessage({ kind: "state", selection: keys, interactive: active && model.interacting,
      focus: sheet.view.target || focus, ...(initial && sheet.scroll ? { scroll: sheet.scroll } : {}) });
    sheet.selection = value;
  } else if (sheet.measurement && sheet.input && model.ready && model.engine !== "system" && active) {
    sheet.selection = value;
    notify({ kind: "render", instance: sheet.view.instance, measureOnly: !model.interacting && !focus && !sheet.focus, scroll: sheet.scroll });
  }
  sheet.focus = focus;
}
function selectObjects(next) {
  model.selection = next.selection;
  model.active = next.active;
  model.selectedMark = next.mark;
  for (const sheet of sheets.values()) {
    sheet.card.classList.toggle("active", sheet.view.instance === next.active);
    updateSheetState(sheet);
  }
  drawAnnotations();
  drawOutlines();
  scheduleLoad();
}
function inViewport(sheet, margin = 0) {
  if (sheet.card.hidden) return false;
  const r = sheet.box, p = client(r);
  return p.x + r.width * pose.zoom >= -margin && p.y + r.height * pose.zoom >= -margin &&
    p.x <= innerWidth + margin && p.y <= innerHeight + margin;
}
function scheduleLoad() {
  if (scheduledLoad || !model?.ready) return;
  scheduledLoad = setTimeout(loadVisible, 12);
}
function fitsCSSPixels(sheet) {
  return !sheet.view.target && pose.zoom * devicePixelRatio <= 1;
}
function need(sheet, measureOnly = false) {
  if (sheet.requested || sheet.problem || sheet.content) return;
  sheet.requested = true;
  placeholder(sheet, "…");
  notify({ kind: "need", instance: sheet.view.instance, revision: model.revision, scroll: sheet.scroll,
    overview: fitsCSSPixels(sheet), measureOnly });
  const generation = model.generation;
  sheet.timeout = setTimeout(() => {
    if (generation === model.generation && sheetFor(sheet.view.instance) === sheet && sheet.requested)
      issue(sheet, "プレビューを読み込めません。再読み込みしてください。");
  }, 32000);
}
function loadVisible() {
  scheduledLoad = 0;
  if (!model?.ready) return;
  const selected = activeSheet();
  const ordered = [...sheets.values()].sort((a, b) => (a === selected ? -1 : b === selected ? 1 : 0));
  let pending = ordered.filter(sheet => sheet.requested).length;
  const limit = model.engine === "system" ? 3 : 2;
  for (const sheet of ordered) {
    if (sheet === selected || inViewport(sheet, 32)) {
      if (pending < limit && !sheet.content && !sheet.requested && !sheet.problem) { need(sheet); pending++; }
      // Repaint on zoom only when more pixels can actually be seen. The
      // CSS viewport and deviceScaleFactor are identical at both resolutions.
      if (sheet.overview && sheet.content && !fitsCSSPixels(sheet) && !sheet.requested) {
        sheet.overview = false;
        notify({ kind: "render", instance: sheet.view.instance, scroll: sheet.scroll });
      }
    } else if (sheet.content && !sheet.requested && !inViewport(sheet, 240)) {
      detach(sheet);
    }
  }
  if (model.mode === "flow" && !model.focus && !auxiliary && pending < limit) {
    const source = ordered.find(s => !s.view.target && !s.measurement && !s.requested && !s.problem && !inViewport(s));
    if (source) { auxiliary = source.view.instance; need(source, true); }
  }
}
function issue(sheet, reason) {
  detach(sheet, true);
  sheet.problem = reason;
  placeholder(sheet, reason);
  if (sheet.view.instance === auxiliary) auxiliary = null;
  notify({ kind: "problem", message: sheet.view.label + " · " + reason });
  scheduleLoad();
}
function receiveInput({ instance, input, generation, revision }) {
  const sheet = sheetFor(instance);
  if (!sheet || model.generation !== generation || model.revision !== revision || sheet.view.card !== input.card) return;
  sheet.input = input;
  if (model.engine !== "system") return;
  const frame = element("iframe", { sandbox: "allow-scripts", title: sheet.view.label,
    referrerpolicy: "no-referrer", tabindex: "-1", src: input.url });
  sheet.content = frame;
  updateContent(sheet);
  sheet.body.replaceChildren(frame);
}
window.addEventListener("message", event => {
  if (!model || model.engine !== "system" || event.data?.kind !== "og-document" || !event.ports[0] || event.origin !== "null") return;
  const sheet = [...sheets.values()].find(s => s.content?.contentWindow === event.source);
  if (!sheet?.input || sheet.port || event.data.revision !== sheet.input.revision || event.data.card !== sheet.view.card) return;
  const channel = event.ports[0];
  sheet.port = channel;
  channel.onmessage = ({ data }) => {
    if (sheet.port !== channel || !sheet.input) return;
    if (data.kind === "measurement") measure(sheet, data.data);
    else if (data.kind === "leave" && model.interacting && activeSheet() === sheet) notify({ kind: "escape" });
    else if (data.kind === "hit") finishHit(sheet, data.ticket, data.data);
    else if (data.kind === "link" && model.interacting) {
      const link = sheet.measurement?.links?.find(link => link.href === data.href);
      const dest = model.views.find(view => pathMatch(view.path, link?.path));
      if (dest) notify({ kind: "link", path: dest.path });
    }
  };
  updateSheetState(sheet, true);
});
function receiveImage(data) {
  const sheet = sheetFor(data.instance);
  if (!sheet?.input || model.generation !== data.generation || data.actual?.engine !== model.engine ||
      sheet.input.revision !== data.revision) return;
  if (data.hitTicket) return finishHit(sheet, data.hitTicket, data.hit);
  if (data.image) {
    if (!sheet.content) {
      sheet.content = element("img", { alt: sheet.view.label, draggable: "false" });
      sheet.body.replaceChildren(sheet.content);
    }
    // Keep painting the current frame while the next one decodes.
    sheet.content.src = "data:image/png;base64," + data.image;
    sheet.overview = !!data.overview;
    updateContent(sheet);
  }
  if (data.measurement) {
    data.measurement.diagnostics = [...(data.measurement.diagnostics || []), ...(data.diagnostics || [])];
    measure(sheet, data.measurement);
  }
}


function measure(sheet, measurement) {
  if (!measurement || measurement.revision !== sheet.input?.revision || measurement.card !== sheet.view.card ||
      !Array.isArray(measurement.nodes) || !Array.isArray(measurement.selected) || !Array.isArray(measurement.links)) return;
  clearTimeout(sheet.timeout);
  const first = !sheet.measurement;
  sheet.measurement = measurement;
  sheet.requested = false;
  sheet.scroll = measurement.scroll;
  sheet.card.dataset.revision = measurement.revision;
  sheet.card.dataset.engine = model.engine;
  if (first && model.engine !== "system") updateSheetState(sheet);
  updateContent(sheet);
  if (first && sheet.centerOnLoad && sheet === activeSheet() && (model.focus || sheet.view.target)) {
    sheet.centerOnLoad = false;
    centerActive();
  }
  const { nodes, links, ...summary } = measurement;
  notify({ kind: "measurement", instance: sheet.view.instance, measurement: summary });
  if (sheet.view.instance === auxiliary) auxiliary = null;
  if (model.focus) drawViewport();
  drawFlow();
  drawOutlines();
  scheduleLoad();
}
function updateContent(sheet, frame = sheet.view.frame) {
  // A reference keeps its maximum size in the project. Its visible frame,
  // title, selection and hit region all follow the measured border box.
  const { content, view, measurement, title } = sheet;
  const target = view.target && nodeFor(sheet, { id: view.target });
  sheet.offset = OGMarks.referenceFrame(frame, target?.rect, measurement?.scroll);
  const { x, y, scale, width, height } = sheet.offset;
  sheet.box = view.target ? { x: frame.x, y: frame.y, width, height } : frame;
  sizeBox(sheet.card, sheet.box);
  const dimensions = Math.round(width) + " × " + Math.round(height);
  if (title.lastElementChild.textContent !== dimensions) {
    title.lastElementChild.textContent = dimensions;
    title.setAttribute("aria-label", view.label + " " + dimensions);
  }
  title.style.width = px(width * pose.zoom);
  if (!content) return;
  content.style.transform = scale === 1 ? "" : "scale(" + scale + ")";
  content.style.visibility = view.target && !target ? "hidden" : "";
  sizeBox(content, { x, y, width: view.width, height: view.height });
}
function nodeFor(sheet, key) {
  if (!sheet?.measurement || !key) return;
  const check = node => key.id ? node.id === key.id : node.path === key.path;
  const measured = sheet.measurement.selected.find(check);
  if (measured) return measured;
  const hits = sheet.measurement.nodes.filter(check);
  if (hits.length === 1) return hits[0];
}
function worldRect(sheet, rect) {
  const { frame } = sheet.view;
  const { x, y, scale } = sheet.offset;
  return { x: (rect.x - (sheet.scroll?.x || 0)) * scale + frame.x + x,
    y: (rect.y - (sheet.scroll?.y || 0)) * scale + frame.y + y, width: rect.width * scale, height: rect.height * scale };
}
function sheetPoint(sheet, p) {
  const { x, y, scale } = sheet.offset;
  return { x: (p.x - sheet.view.frame.x - x) / scale, y: (p.y - sheet.view.frame.y - y) / scale };
}
function itemAt(sheet, p) {
  const pos = sheetPoint(sheet, p);
  pos.x += sheet.scroll?.x || 0;
  pos.y += sheet.scroll?.y || 0;
  return sheet.measurement?.nodes.findLast(item => contains(item.rect, pos));
}
function outline(sheet, rect, hover = false, showSize = true) {
  const r = worldRect(sheet, rect);
  const frame = sheet.box;
  const crop = cropRect(focusedFrame() || frame, r);
  if (!crop) return;
  const { x: left, y: top, width, height } = crop;
  const node = element("div", { class: hover ? "outline hover" : "outline" });
  sizeBox(node, { ...client({ x: left, y: top }), width: width * pose.zoom, height: height * pose.zoom });
  if (!hover && showSize) node.append(element("em", {}, Math.round(rect.width * 10) / 10 + " × " + Math.round(rect.height * 10) / 10));
  outlines.append(node);
  if (left === r.x && top === r.y && width === r.width && height === r.height) return node;
}
function drawOutlines() {
  outlines.replaceChildren();
  const current = activeSheet();
  if (!current || !model.selection || editing || model.selectedMark) return;
  let box;
  const multi = model.selection.length > 1;
  for (const key of model.selection) {
    const node = nodeFor(current, key);
    if (node) box = outline(current, node.rect, false, !multi);
  }
  const layout = layoutSelection(current);
  if (layout && multi) {
    box = outline(current, layout.bounds);
    box?.classList.add("combined");
  }
  if (layout && box && !drawing) handles(box, "node-handle", layout.movable ? directions : ["e", "se", "s"]);
}
function reveal(sheet, keys) {
  if (!sheet || sheet.view.target) return;
  const items = keys.map(key => nodeFor(sheet, key)).filter(Boolean);
  if (!items.length) return;
  const rect = union(items.map(item => item.rect));
  const { width, height } = sheet.view;
  const scroll = { x: Math.max(0, rect.x - width / 2 + Math.min(rect.width, width) / 2),
    y: Math.max(0, rect.y - height / 2 + Math.min(rect.height, height) / 2) };
  const outside = rect.y < (sheet.scroll?.y || 0) || rect.y > (sheet.scroll?.y || 0) + height - 12 ||
    rect.x < (sheet.scroll?.x || 0) || rect.x > (sheet.scroll?.x || 0) + width - 12;
  if (outside) {
    if (sheet.port) sheet.port.postMessage({ kind: "state", selection: keys, scroll });
    else notify({ kind: "render", instance: sheet.view.instance, scroll });
  }
  if (!inViewport(sheet)) moveTo(sheet.box, false);
}
