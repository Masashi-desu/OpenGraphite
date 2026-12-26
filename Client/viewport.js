const byID = id => document.getElementById(id);
const space = byID("space"), world = byID("world"), deck = byID("sheets"), outlines = byID("outlines");
const sheets = new Map();
let model = null, pose = { x: 0, y: 0, zoom: 1 }, drawing = null, editing = null;
let drawTimer, busyTimer, lastZoom, needsCenter = false;
const activeSheet = () => sheets.get(model?.active);
const sheetBoxes = () => Array.from(sheets.values(), s => s.box);
const notify = data => host.send({ op: "host.notify", data: { window: model?.window, generation: model?.generation, ...data } });
const point = event => ({ x: (event.clientX - pose.x) / pose.zoom, y: (event.clientY - pose.y) / pose.zoom });
const client = p => ({ x: pose.x + p.x * pose.zoom, y: pose.y + p.y * pose.zoom });
function moveTo(frame, fit, maximum = 1) {
  if (innerWidth < 10 || innerHeight < 10) { needsCenter = true; return; }
  needsCenter = false;
  if (fit) pose.zoom = clamp(Math.min((innerWidth - 72) / frame.width, (innerHeight - 104) / frame.height), 0.015, maximum);
  pose.x = innerWidth / 2 - (frame.x + frame.width / 2) * pose.zoom;
  pose.y = innerHeight / 2 - (frame.y + frame.height / 2) * pose.zoom + 7;
  drawViewport();
}
function focusedFrame() {
  const sheet = activeSheet();
  if (!model?.focus || !sheet) return;
  const frame = sheet.box;
  if (model.focus.page) return frame;
  const node = nodeFor(sheet, model.focus);
  return (node && cropRect(frame, worldRect(sheet, node.rect))) || frame;
}
function centerActive() {
  moveTo(focusedFrame() || activeSheet()?.box || union(sheetBoxes()), true);
}
function zoomAt(zoom, x = innerWidth / 2, y = innerHeight / 2) {
  const next = clamp(zoom, 0.015, 12);
  pose.x = x - (x - pose.x) * next / pose.zoom;
  pose.y = y - (y - pose.y) * next / pose.zoom;
  pose.zoom = next;
  drawViewport();
}
function zoomCommand(key) {
  if (key === "fit") {
    if (model.focus) return centerActive();
    return moveTo(union([...sheetBoxes(), ...model.marks.map(m => m.frame)]), true, 2);
  }
  zoomAt(key === "zoom" ? 1 : pose.zoom * (key === "zoom-in" ? 1.25 : 0.8));
}
function svgNode(tag, attrs) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  return node;
}
function drawFlow() {
  const flow = byID("flow");
  flow.replaceChildren();
  if (model.mode !== "flow" || model.focus) {
    flow.dataset.links = "0";
    return;
  }
  let count = 0;
  for (const source of sheets.values()) {
    if (source.view.target) continue;
    for (const link of source.measurement?.links || []) {
      const destination = Array.from(sheets.values()).find(other => !other.view.target &&
        other.view.instance !== source.view.instance && pathMatch(other.view.path, link.path));
      if (!destination) continue;
      const f = destination.view.frame, origin = worldRect(source, link.rect);
      const goesRight = f.x > origin.x;
      const x = goesRight ? origin.x + origin.width : origin.x;
      const y = origin.y + origin.height / 2;
      const tx = f.x + (goesRight ? 0 : f.width), ty = f.y + Math.min(85, f.height / 2);
      const shift = (goesRight ? 1 : -1) * Math.max(48, Math.abs(x - tx) * 0.45);
      flow.append(svgNode("path", { d: `M${x},${y} C${x + shift},${y} ${tx - shift},${ty} ${tx},${ty}` }),
        svgNode("circle", { cx: tx, cy: ty }));
      count++;
    }
  }
  flow.dataset.links = count;
}
function pathMatch(relative, path) {
  const root = model.root.replace(/^\.\//, "").replace(/\/$/, "");
  return !!path && [relative, root + "/" + relative].includes(path);
}
function paintAids() {
  const canvas = byID("aids"), ruler = model.ruler && !model.focus;
  const grid = model.grid && !model.focus;
  const dots = byID("grid");
  dots.hidden = !grid;
  if (grid) {
    let step = model.gridSize * pose.zoom;
    while (step < 8) step *= 2;
    dots.style.backgroundSize = px(step) + " " + px(step);
    dots.style.backgroundPosition = px(pose.x % step - step / 2) + " " + px(pose.y % step - step / 2);
  }
  canvas.hidden = !ruler;
  if (!ruler) {
    if (canvas.width) canvas.width = 0;
    return;
  }
  const d = devicePixelRatio;
  if (canvas.width !== Math.round(innerWidth * d) || canvas.height !== Math.round(innerHeight * d)) {
    canvas.width = Math.round(innerWidth * d); canvas.height = Math.round(innerHeight * d);
    canvas.style.width = px(innerWidth); canvas.style.height = px(innerHeight);
  }
  const c = canvas.getContext("2d"), styles = getComputedStyle(document.documentElement);
  c.setTransform(d, 0, 0, d, 0, 0);
  c.clearRect(0, 0, innerWidth, 21);
  c.clearRect(0, 21, 21, innerHeight - 21);
  c.fillStyle = styles.getPropertyValue("--panel");
  c.fillRect(0, 0, innerWidth, 21);
  c.fillRect(0, 0, 21, innerHeight);
  c.fillStyle = styles.getPropertyValue("--subtle");
  c.font = "10px system-ui";
  c.textAlign = "center";
  const unit = 10 ** Math.floor(Math.log10(40 / pose.zoom));
  const gap = [1, 2, 5, 10].map(i => i * unit).find(step => step * pose.zoom >= 40);
  for (const axis of [0, 1]) {
    c.save();
    const start = axis ? pose.y : pose.x;
    const limit = axis ? innerHeight : innerWidth;
    if (axis) c.transform(0, 1, 1, 0, 0, 0);
    for (let i = Math.floor(-start / pose.zoom / gap * 5); ; i++) {
      const pos = Math.round(start + i * gap / 5 * pose.zoom);
      if (pos > limit) break;
      if (pos < 21) continue;
      const height = i % 5 === 0 ? 9 : 4;
      c.fillRect(pos, 21 - height, 0.7, height);
      if (i % 5 === 0) {
        c.save();
        // Reflect around the tick after swapping axes. The gutter is perpendicular to the tick.
        if (axis) c.transform(-1, 0, 0, 1, 2 * pos, 0);
        c.fillText(String(Math.round(i * gap / 5)), pos, 11);
        c.restore();
      }
    }
    c.restore();
  }
}
function drawGuides() {
  const el = byID("guides");
  el.replaceChildren();
  if (model.focus || !model.showGuides) return;
  for (const guide of model.guides) {
    const line = element("div", { class: "guide " + guide.orientation + (model.ruler ? " marked" : ""), "data-guide": guide.internalID });
    const vertical = guide.orientation === "vertical";
    line.style[vertical ? "left" : "top"] = px((vertical ? pose.x : pose.y) + pose.zoom * guide.position);
    line.title = Math.round(guide.position) + " px";
    el.append(line);
  }
}
function drawViewport() {
  if (!model) return;
  if (drawTimer) return;
  drawTimer = true;
  const render = () => {
    drawTimer = 0;
    const focus = focusedFrame();
    if (focus) {
      pose = focusPose(pose, focus, innerWidth, innerHeight);
      const sheet = activeSheet(), frame = sheet.box;
      const area = [focus.y - frame.y, frame.x + frame.width - focus.x - focus.width,
        frame.y + frame.height - focus.y - focus.height, focus.x - frame.x];
      sheet.card.style.clipPath = area.some(n => n > 0) ? "inset(" + area.map(px).join(" ") + ")" : "";
    }
    const { x, y, zoom } = pose;
    world.style.transform = `translate3d(${x}px,${y}px,0) scale(${zoom})`;
    // The SVG paths live under world, so panning carries them as a unit.
    // The inverse zoom also keeps their endpoints and titles at screen size.
    if (zoom !== lastZoom) {
      lastZoom = zoom;
      space.style.setProperty("--inverse", 1 / zoom);
      for (const s of sheets.values()) s.title.style.width = px(s.box.width * zoom);
    }
    drawOutlines();
    drawGuides();
    paintAids();
    notify({ kind: "pose", x, y, zoom });
    scheduleLoad();
  };
  // Detached / occluded WebViews pause rAF and clamp nested timers. Coalesce
  // pending changes in the same turn so the next visible frame is current.
  if (document.hidden) queueMicrotask(render);
  else requestAnimationFrame(render);
}
window.addEventListener("resize", () => { if (needsCenter) centerActive(); else drawViewport(); });
