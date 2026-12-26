// Commands enter only through the native parent. Preview frames exclusively
// use the individual MessageChannels opened and checked in sheets.js.
function receivePanel(name, data) {
  if (name === "tablet") return tabletEvent(data);
  if (name !== "panel" || !data) return;
  if (data.kind === "shield") {
    const shield = byID("shield");
    shield.hidden = !data.blocked;
    shield.classList.toggle("modal", !!data.modal);
    space.inert = data.blocked;
    return;
  }
  if (data.kind === "model") return applyModel(data);
  if (!model || data.generation !== undefined && data.generation !== model.generation) return;
  switch (data.kind) {
    case "input": return receiveInput(data);
    case "image": return receiveImage(data);
    case "unavailable": {
      const sheet = sheetFor(data.instance);
      if (sheet) issue(sheet, data.message);
      break;
    }
    case "failed":
      model.ready = false;
      for (const sheet of sheets.values()) { detach(sheet, true); placeholder(sheet, data.engine + " · 停止"); }
      drawOutlines();
      drawFlow();
      return message(data.engine + " · " + data.message, true);
    case "tools": return applyTools(data);
    case "select": return selectObjects(data);
    case "zoom": return zoomCommand(data.value);
    case "preview": return previewStyles(data.changes);
    case "reveal": return reveal(sheetFor(data.instance), data.keys);
    case "text": return beginEdit(data);
  }
}
byID("shield").addEventListener("pointerdown", event => {
  event.preventDefault();
  notify({ kind: "dismiss" });
});
space.addEventListener("pointerdown", startGesture);
space.addEventListener("pointermove", moveGesture);
space.addEventListener("pointerup", event => finishGesture(event));
space.addEventListener("pointercancel", event => finishGesture(event, true));
space.addEventListener("lostpointercapture", event => finishGesture(event, true));
space.addEventListener("contextmenu", event => {
  if (!model || fieldTarget(event.target)) return;
  event.preventDefault();
  const guide = event.target.closest("[data-guide]");
  if (!model.focus && !model.interacting) {
    if (guide) return notify({ kind: "guide-menu", id: guide.dataset.guide });
    if (model.ruler && (event.clientX < 21 || event.clientY < 21)) {
      if (!model.showGuides) return;
      const vertical = event.clientY < 21, p = point(event);
      return notify({ kind: "guide-menu", orientation: vertical ? "vertical" : "horizontal",
        position: snap(vertical ? p.x : p.y, event.altKey) });
    }
  }
  const sheet = under(event.target);
  if (!sheet) {
    if (!model.focus && !model.interacting && !event.target.closest("[data-annotation],[data-guide]")) {
      const location = point(event);
      notify({ kind: "place-reference", x: Math.round(snap(location.x, event.altKey)), y: Math.round(snap(location.y, event.altKey)) });
    }
    return;
  }
  if (sheet.view.target) return notify({ kind: "mark", type: "reference", id: sheet.view.instance });
  if (event.target.closest("header")) notify({ kind: "card-menu", instance: sheet.view.instance });
  else requestHit(sheet, event, false, true);
});
space.addEventListener("wheel", event => {
  if (!model || fieldTarget(event.target)) return;
  event.preventDefault();
  if (drawing) return;
  const sheet = under(event.target);
  const factor = event.deltaMode === 1 ? 18 : event.deltaMode === 2 ? innerHeight : 1;
  let dx = event.deltaX * factor, dy = event.deltaY * factor;
  if (event.shiftKey && !dx) { dx = dy; dy = 0; }
  if (event.ctrlKey || event.metaKey) return zoomAt(pose.zoom * Math.exp(-dy * 0.009), event.clientX, event.clientY);
  if (sheet && !sheet.view.target && (!model.focus || model.interacting) && event.target.closest(".sheet-body") && !spaceKey && model.tool !== "hand") {
    const delta = { ...sheetPoint(sheet, point(event)), dx: dx / pose.zoom, dy: dy / pose.zoom };
    if (sheet.port) sheet.port.postMessage({ kind: "scroll", ...delta });
    else if (model.engine !== "system" && sheet.input) notify({ kind: "render", instance: sheet.view.instance,
      action: { type: "wheel", ...delta } });
    return;
  }
  pose.x -= dx;
  pose.y -= dy;
  drawViewport();
}, { passive: false });
let pinch;
space.addEventListener("gesturestart", event => { event.preventDefault(); pinch = pose.zoom; });
space.addEventListener("gesturechange", event => {
  event.preventDefault();
  if (model && !drawing && pinch) zoomAt(pinch * event.scale, event.clientX || innerWidth / 2, event.clientY || innerHeight / 2);
});
space.addEventListener("gestureend", () => { pinch = 0; });
window.addEventListener("keydown", event => {
  if (!model || fieldTarget(event.target) || event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    if (drawing) finishGesture(null, true);
    else notify({ kind: "escape" });
    return;
  }
  if (model.interacting && model.engine !== "system" && !event.metaKey && !event.ctrlKey) {
    event.preventDefault();
    const action = event.key.length === 1 ? { type: "type", text: event.key } : { type: "key", key: event.key };
    notify({ kind: "render", instance: model.active, action });
    return;
  }
  if (event.code === "Space" && !event.target.closest("header")) {
    event.preventDefault();
    spaceKey = true;
    space.classList.add("panning");
    return;
  }
  if (picked.size > 1 && ["Backspace", "Delete"].includes(event.key)) {
    event.preventDefault();
    notify({ kind: "patch", patches: [...picked].map(id => ({ type: "annotation", id, remove: true })) });
    return;
  }
  if (event.key !== "Tab" && !event.defaultPrevented) {
    event.preventDefault();
    notify({ kind: "shortcut", key: event.key, ...keyInfo(event) });
  }
});
function clearSpace() { spaceKey = false; space.classList.remove("panning"); }
window.addEventListener("keyup", event => { if (event.code === "Space") clearSpace(); });
window.addEventListener("blur", clearSpace);
window.addEventListener("error", event => {
  if (event.message) { message(event.message, true); if (model) notify({ kind: "problem", message: event.message }); }
});
host.start(receivePanel);
