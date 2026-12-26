// All handles and gestures live above the project frame. A document can report
// geometry for a current hit request, but cannot originate an editing command.
const notes = byID("notes"), sketch = byID("sketch");
let picked = new Set(), lastHit = 0, pendingHit, spaceKey = false, lastTap, hovering;
const snap = (value, free) => {
  const step = !free && model.grid ? model.gridSize : 0.1;
  return Math.round(Math.round(value / step) * step * 1000) / 1000;
};
const under = element => sheetFor(element.closest?.(".sheet")?.dataset.instance);
function applyTools(next) {
  Object.assign(model, next);
  space.dataset.tool = model.tool;
  space.classList.toggle("interact", model.interacting);
  space.classList.toggle("drawing", !model.interacting && ["note", "pen", "eraser", "lasso"].includes(model.tool));
  for (const sheet of sheets.values()) updateSheetState(sheet);
  drawViewport();
}
function drawAnnotations() {
  notes.hidden = !!model.focus;
  if (!model.selectedMark || !picked.has(model.selectedMark)) picked = new Set(model.selectedMark ? [model.selectedMark] : []);
  const marks = OGMarks.ordered(model.marks).map(item => {
    const el = OGMarks.create(item);
    el.dataset.annotation = item.internalID;
    el.classList.toggle("selected", picked.has(item.internalID));
    if (picked.size === 1 && picked.has(item.internalID)) handles(el, "mark-handle");
    return el;
  });
  notes.replaceChildren(...marks);
}
function pickAnnotations(ids) {
  picked = new Set(ids);
  model.selectedMark = ids[0];
  drawAnnotations();
  notify({ kind: "mark", type: "annotation", id: ids[0] });
}
function requestHit(sheet, event, direct = false, menu = false) {
  const ticket = ++lastHit, instance = sheet.view.instance;
  const pos = sheetPoint(sheet, point(event));
  pendingHit = { sheet, ticket, flags: keyInfo(event), direct, menu, revision: sheet.input?.revision };
  if (sheet.port) sheet.port.postMessage({ kind: "hit", ticket, direct, ...pos });
  else if (sheet.input && model.engine !== "system")
    notify({ kind: "render", instance, action: { type: "hit", ticket, ...pos } });
  else finishHit(sheet, ticket, itemAt(sheet, point(event)));
}
function finishHit(sheet, ticket, data) {
  if (pendingHit?.sheet !== sheet || pendingHit.ticket !== ticket || pendingHit.revision !== sheet.input?.revision) return;
  const { flags, direct, menu } = pendingHit;
  pendingHit = null;
  const hit = data && { id: String(data.id || ""), path: String(data.path || ""), name: String(data.name || ""), tag: String(data.tag || "") };
  if (direct && hit) {
    hit.text = data.text;
    hit.binding = data.binding;
  }
  notify({ kind: "hit", instance: sheet.view.instance, revision: sheet.input?.revision, flags, direct, menu, hit });
}
function handleTap(sheet, event) {
  if (model.interacting && sheet === activeSheet() && model.engine !== "system") {
    return notify({ kind: "render", instance: sheet.view.instance, action: { type: "click", ...sheetPoint(sheet, point(event)) } });
  }
  if (sheet.view.target && !sheet.input) return notify({ kind: "mark", type: "reference", id: sheet.view.instance });
  requestHit(sheet, event, doubleTap(sheet, event));
}
function doubleTap(target, event) {
  const time = performance.now(), x = event.clientX, y = event.clientY;
  const double = lastTap && time - lastTap.time < 430 && lastTap.target === target && Math.hypot(x - lastTap.x, y - lastTap.y) < 5;
  lastTap = double ? null : { time, x, y, target };
  return !!double;
}
function beginEdit({ instance, key, text, label, revision }) {
  const sheet = sheetFor(instance);
  if (!sheet || sheet !== activeSheet() || model.engine !== "system" || model.selection.length !== 1 || sheet.input?.revision !== revision) return;
  const node = nodeFor(sheet, model.selection[0]);
  if (!node) return;
  startTextEditor(text, worldRect(sheet, node.rect), node.styles || {}, label, value =>
    notify({ kind: "commit-text", instance, key, revision, text: value }));
}
function beginNote(item) {
  const { style } = OGMarks.create(item);
  startTextEditor(item.text || "", item.frame, { font: style.font, padding: style.padding, background: style.background,
    color: style.color, "border-radius": style.borderRadius }, "付箋の内容", value =>
    notify({ kind: "patch", patches: [{ type: "annotation", id: item.internalID, value: { text: value } }] }));
}
function startTextEditor(text, frame, style, label, commit) {
  endEdit(true);
  const textarea = element("textarea", { class: "direct", "aria-label": label, spellcheck: "false" });
  sizeBox(textarea, { ...frame, width: Math.max(40, frame.width), height: Math.max(28, frame.height) });
  for (const property of ["font", "background", "color", "border-radius", "font-family", "font-weight", "font-size", "font-style", "line-height", "letter-spacing", "text-align", "padding"]) {
    if (style[property]) textarea.style.setProperty(property, style[property]);
  }
  textarea.value = text;
  textarea.onblur = () => endEdit(false);
  textarea.onkeydown = event => {
    event.stopPropagation();
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Escape" || event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      endEdit(event.key === "Escape");
    }
  };
  editing = { textarea, commit, text };
  world.append(textarea);
  drawOutlines();
  notify({ kind: "busy", value: true });
  textarea.focus({ preventScroll: true });
  textarea.select();
}
function endEdit(cancel) {
  if (!editing) return;
  const { textarea, commit, text } = editing;
  editing = null;
  textarea.onblur = null;
  textarea.remove();
  if (!cancel && text !== textarea.value) commit(textarea.value);
  notify({ kind: "busy", value: false });
  drawOutlines();
}

function strokePoint(event) {
  const p = point(event), pen = event.pointerType === "pen";
  p.pressure = pen ? clamp(finite(event.pressure, 1), 0, 1) : 1;
  if (pen) { p.tiltX = clamp(finite(event.tiltX) / 90, -1, 1); p.tiltY = clamp(finite(event.tiltY) / 90, -1, 1); }
  return p;
}
function extendStroke(g, event) {
  const events = event.getCoalescedEvents?.() || [];
  for (const input of events.length ? events : [event]) {
    const previous = g.path.at(-1), p = strokePoint(input);
    if (previous && Math.hypot(p.x - previous.x, p.y - previous.y) < 0.35 / pose.zoom &&
        (g.type !== "pen" || Math.abs(p.pressure - previous.pressure) < 0.01)) continue;
    g.path.push(p);
    if (g.type === "pen") OGMarks.drawStroke(sketch, { ...g.stroke, points: previous ? [previous, p] : [p] });
    else if (g.type === "eraser") {
      const from = previous || p;
      sketch.append(svgNode("line", { x1: from.x, y1: from.y, x2: p.x, y2: p.y,
        "stroke-width": g.radius * 2, "stroke-linecap": "round", stroke: "var(--canvas)" }));
    } else {
      g.lasso.setAttribute("points", g.lasso.getAttribute("points") + " " + p.x + "," + p.y);
    }
  }
}
function addInk(g) {
  const padding = g.stroke.lineWidth * 0.75;
  let x = Infinity, y = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const p of g.path) {
    x = Math.min(x, p.x - padding); y = Math.min(y, p.y - padding);
    maxX = Math.max(maxX, p.x + padding); maxY = Math.max(maxY, p.y + padding);
  }
  const frame = { x, y, width: Math.max(1, maxX - x), height: Math.max(1, maxY - y) };
  const points = g.path.map(p => ({ ...p, x: p.x - x, y: p.y - y }));
  notify({ kind: "add", type: "annotation", value: { kind: "ink", frame, strokes: [{ ...g.stroke, points }] } });
}
function startStroke(g, event) {
  g.path = [];
  if (g.type === "pen") g.stroke = { lineWidth: model.penWidth, color: model.penColor, inputDevice: event.pointerType };
  else if (g.type === "eraser") g.radius = 4 / pose.zoom;
  else {
    g.lasso = svgNode("polygon", { points: "", fill: "var(--accent)", "fill-opacity": 0.14, stroke: "var(--accent)",
      "stroke-width": 1 / pose.zoom, "stroke-dasharray": 4 / pose.zoom });
    sketch.append(g.lasso);
  }
  extendStroke(g, event);
}
function endStroke(g) {
  if (g.type === "pen") return addInk(g);
  if (g.type === "eraser") return notify({ kind: "erase", value: { points: g.path, radius: g.radius } });
  const picked = lassoSelect(g.path, model.marks);
  pickAnnotations(picked.map(item => item.internalID));
}


// Save once on pointer-up. Pointer capture and preview transforms are local,
// so neither pan nor pen samples need an IPC round trip per pointer movement.
function startGesture(event) {
  if (!model || drawing || event.button === 2 || fieldTarget(event.target)) return;
  if (editing) endEdit(false);
  const edge = event.target.closest(".node-handle")?.dataset.edge;
  const sheet = edge ? activeSheet() : under(event.target);
  const g = { id: event.pointerId, start: point(event), x: event.clientX, y: event.clientY, sheet, moved: false };
  const mark = event.target.closest("[data-annotation]")?.dataset.annotation;
  const guide = event.target.closest("[data-guide]")?.dataset.guide;
  if (spaceKey || event.button === 1 || model.tool === "hand") g.type = "pan";
  else if (!model.focus && !model.interacting && (guide || (model.ruler && (g.x < 21 || g.y < 21)))) {
    if (!model.showGuides) return;
    g.type = "guide";
    g.guide = model.guides.find(item => item.internalID === guide);
    g.orientation = g.guide?.orientation || (g.y < 21 ? "vertical" : "horizontal");
    g.line = element("div", { class: "guide " + g.orientation });
    space.append(g.line);
    if (g.guide) notify({ kind: "mark", type: "guide", id: guide });
  } else if (!model.focus && !model.interacting && event.button === 5) g.type = "eraser";
  else if (!model.focus && !model.interacting && model.tool !== "pointer") g.type = model.tool;
  else if (mark && !model.interacting) {
    g.type = "mark";
    g.edge = event.target.closest(".mark-handle")?.dataset.edge;
    if (event.shiftKey && !g.edge) pickAnnotations(picked.has(mark) ? [...picked].filter(id => id !== mark) : [...picked, mark]);
    else if (!picked.has(mark)) pickAnnotations([mark]);
    g.marks = model.marks.filter(a => picked.has(a.internalID));
  } else if (sheet && (event.target.closest("header") || event.target.closest(".sheet-handle"))) {
    g.edge = event.target.closest(".sheet-handle")?.dataset.edge;
    g.type = g.edge ? "resize" : "move";
    g.frame = sheet.box;
    const { card, instance, target } = sheet.view;
    if (target) notify({ kind: "mark", type: "reference", id: instance });
    else if (sheet !== activeSheet() || model.selection.length) notify({ kind: "activate", card, instance });
  } else if (sheet || edge) {
    g.type = "tap";
    g.edge = edge;
    const layout = layoutSelection(sheet);
    if (layout && (edge || layout.movable && contains(worldRect(sheet, layout.bounds), g.start))) {
      g.layout = layout;
      g.revision = sheet.input?.revision;
    }
  } else g.type = "pan";
  event.preventDefault();
  space.focus({ preventScroll: true });
  if (event.isTrusted) space.setPointerCapture(event.pointerId);
  g.pose = { ...pose };
  drawing = g;
  if (["pen", "eraser", "lasso"].includes(g.type)) startStroke(g, event);
  space.classList.toggle("dragging", ["pan", "move", "mark"].includes(g.type));
  notify({ kind: "busy", value: true });
}
function moveGesture(event) {
  if (!model) return;
  const g = drawing, p = point(event);
  if (!g) return hover(event, p);
  if (g.id !== event.pointerId) return;
  const dx = event.clientX - g.x, dy = event.clientY - g.y;
  g.moved ||= Math.hypot(dx, dy) > 2.5;
  if (g.path) return extendStroke(g, event);
  if (!g.moved) return;
  const delta = { x: dx / pose.zoom, y: dy / pose.zoom };
  if (event.shiftKey && ["move", "mark", "tap"].includes(g.type)) delta[Math.abs(dx) < Math.abs(dy) ? "x" : "y"] = 0;
  const shifted = frame => ({ x: snap(frame.x + delta.x, event.altKey), y: snap(frame.y + delta.y, event.altKey) });
  switch (g.type) {
    case "pan":
      pose.x = g.pose.x + dx;
      pose.y = g.pose.y + dy;
      drawViewport();
      break;
    case "move":
    case "resize": {
      const rounded = value => Math.round(snap(value, event.altKey));
      const frame = g.type === "move" ? moveFrame(g.frame, delta, rounded) :
        resizeFrame(g.frame, g.edge, delta, rounded, 32);
      const patch = Object.fromEntries(["x", "y", "width", "height"].filter(k => frame[k] !== g.frame[k]).map(k => [k, frame[k]]));
      g.patches = [{ type: g.sheet.view.target ? "reference" : "card", id: g.sheet.view.instance, value: patch }];
      sizeBox(g.sheet.card, frame);
      if (g.type === "resize") {
        g.sheet.title.lastElementChild.textContent = Math.round(frame.width) + " × " + Math.round(frame.height);
        if (g.sheet.view.target) updateContent(g.sheet, frame);
        else if (g.sheet.port) sizeBox(g.sheet.content, { x: 0, y: 0, width: frame.width, height: frame.height });
      }
      outlines.replaceChildren();
      break;
    }
    case "mark":
      g.patches = g.marks.map(mark => {
        const frame = g.edge ? resizeFrame(mark.frame, g.edge, delta, n => snap(n, event.altKey), 8) : shifted(mark.frame);
        const target = Array.from(notes.children).find(el => el.dataset.annotation === mark.internalID);
        if (target) {
          sizeBox(target, { ...mark.frame, ...frame });
          if (g.edge) target.querySelector("svg")?.setAttribute("preserveAspectRatio", "none");
        }
        return { type: "annotation", id: mark.internalID, value: { frame } };
      });
      break;
    case "guide": {
      const vertical = g.orientation === "vertical";
      g.position = snap(vertical ? p.x : p.y, event.altKey);
      g.line.style[vertical ? "left" : "top"] = px((vertical ? pose.x : pose.y) + pose.zoom * g.position);
      break;
    }
    case "tap":
      if (g.layout) {
        const scale = g.sheet.offset.scale;
        g.changes = transformedValues(g.layout, g.edge, { x: delta.x / scale, y: delta.y / scale },
          value => snap(value, event.altKey));
        previewStyles(g.changes.flatMap(({ key, values }) =>
          Object.entries(values).map(([property, value]) => ({ key, property, value }))));
      }
      break;
  }
}
function finishGesture(event, cancel = false) {
  const g = drawing;
  if (!g || (event && event.pointerId !== g.id)) return;
  drawing = null;
  g.line?.remove();
  space.classList.remove("dragging");
  try {
    if (cancel) {
      if (g.type === "pan") pose = g.pose;
      if (g.changes) previewStyles([]);
      drawAnnotations();
      drawViewport();
      return;
    }
    if (g.path) {
      if (event && (event.clientX !== g.x || event.clientY !== g.y || g.moved)) extendStroke(g, event);
      return endStroke(g);
    }
    if (g.patches?.length) return notify({ kind: "patch", patches: g.patches });
    if (g.type === "guide" && g.moved) {
      const remove = model.ruler && (g.orientation === "vertical" ? event.clientY < 21 : event.clientX < 21);
      const value = { orientation: g.orientation, position: g.position };
      if (g.guide) notify({ kind: "patch", patches: [{ type: "guide", id: g.guide.internalID, value, remove }] });
      else if (!remove) notify({ kind: "add", type: "guide", value });
    } else if (g.type === "note") {
      const frame = { x: snap(g.start.x), y: snap(g.start.y), width: 218, height: 148 };
      notify({ kind: "add", type: "annotation", value: { kind: "stickyNote", text: "メモ", frame, backgroundColor: "#FFE88A", textColor: "#231F14" } });
    } else if (g.type === "mark" && !g.moved && !g.edge && !event.shiftKey && g.marks.length === 1) {
      const item = g.marks[0];
      if (item.kind === "stickyNote" && doubleTap(item.internalID, event)) beginNote(item);
    } else if (g.type === "tap") {
      if (g.changes) notify({ kind: "transform", instance: g.sheet.view.instance, revision: g.revision,
        resizing: !!g.edge, changes: g.changes });
      else if (!g.moved && !g.edge) handleTap(g.sheet, event);
    } else if (!g.moved && g.type === "pan" && model.tool === "pointer" && !spaceKey) pickAnnotations([]);
  } finally {
    sketch.replaceChildren();
    if (g.frame) updateContent(g.sheet);
    drawOutlines();
    notify({ kind: "busy", value: !!editing });
  }
}
const showCoordinates = debounce(() => { byID("coordinates").hidden = true; }, 1800);
const optionalHover = debounce((sheet, pos) => {
  if (sheet === activeSheet() && model.interacting && model.engine !== "system")
    notify({ kind: "render", instance: sheet.view.instance, action: { type: "hover", ...pos } });
}, 90);
function hover(event, p) {
  if (hovering) return;
  hovering = requestAnimationFrame(() => {
    hovering = 0;
    if (drawing || editing || !model) return;
    const sheet = under(event.target);
    if (model.ruler) {
      const current = byID("coordinates");
      current.hidden = false;
      current.textContent = Math.round(p.x) + " · " + Math.round(p.y);
      showCoordinates();
    }
    outlines.querySelector(".hover")?.remove();
    if (!sheet || model.tool !== "pointer" || spaceKey) return;
    if (model.interacting) { if (model.engine !== "system") optionalHover(sheet, sheetPoint(sheet, p)); return; }
    const item = itemAt(sheet, p);
    if (item) outline(sheet, item.rect, true);
  });
}
function previewStyles(changes) {
  const sheet = activeSheet();
  sheet?.port?.postMessage({ kind: "state", selection: model.selection, preview: changes, interactive: model.interacting });
}


// macOS can report a tablet point through either mouse subtypes or independent
// events. The native window consumes these contacts once. Both platforms use
// the same sampling, world coordinates, eraser, cancellation and save path.
function tabletEvent(data) {
  if (!model || !data) return;
  if (data.phase === "cancel") {
    if (drawing?.id === -1) finishGesture(null, true);
    return;
  }
  if (space.inert || model.focus || model.interacting || !["pen", "eraser"].includes(model.tool)) return;
  if (data.phase === "mode") return notify({ kind: "pen-mode" });
  const event = {
    pointerId: -1, pointerType: "pen", button: data.eraser ? 5 : 0, target: space,
    clientX: data.x, clientY: data.y, pressure: data.pressure,
    tiltX: data.tiltX * 90, tiltY: data.tiltY * 90, preventDefault() {}
  };
  if (data.phase === "down") startGesture(event);
  else if (drawing?.id === -1) {
    if (data.phase === "move") moveGesture(event);
    if (data.phase === "up") finishGesture(event);
  }
}
