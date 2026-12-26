let latestFrame = "", frameUpdate, previewSettingsChanged = false;
function savePreferences() {
  host.call("preferences", { value: preferences }).catch(report);
}
function applyPreferences() {
  displayLanguage(preferences.language);
  for (const name of ["ruler", "guides", "grid"]) $("show-" + name).checked = !!preferences[name];
  $("web-fonts").checked = !!preferences.webFonts;
  $("theme").value = preferences.theme || "system";
  $("language").value = preferences.language || "ja";
  host.send({ op: "host.appearance", theme: preferences.theme || "system" });
  for (const [key, property] of [["left", "--sidebar-width"], ["right", "--inspector-width"]]) {
    if (preferences[key]) $("columns").style.setProperty(property, px(preferences[key]));
  }
  updateEngineLabel();
  if (session) renderInspector(true);
}
function showScreen(id) {
  closeDialog();
  closePopup();
  screenID = id;
  if (id === "editor") scheduleMotion();
  for (const main of ["welcome", "editor", "settings-page"]) $(main).hidden = id !== main;
  document.body.classList.toggle("editing", id === "editor");
  window.scrollTo(0, 0);
  updateFrame();
}
function showHome(home) {
  const items = home.recent || [];
  $("recent-empty").hidden = !!items.length;
  $("recent-projects").replaceChildren(...items.map(({ name, path }) => {
    const row = button("", () => open("recent", { path }), "plain");
    row.title = path;
    row.append(element("strong", { class: "truncate" }, name), element("small", {}, path));
    return row;
  }));
  showScreen("welcome");
}
async function home() {
  await commitChain;
  await resetEngine();
  clearDocument();
  checkingDesign = false;
  session = null;
  host.send({ op: "host.title", title: "OpenGraphite" });
  showHome(await host.call("close"));
}
async function open(op, args) {
  await commitChain;
  const state = await host.call(op, args);
  if (state) await opened(state);
}
async function openSettings() {
  showScreen("settings-page");
  $("system-version").textContent = systemVersion;
  listPacks(await host.call("engine.list"));
}
function invalidatePreviewSettings() {
  if (!session) return;
  clearMeasurements();
  if (screenID === "editor") syncCanvas({ refresh: true });
  else previewSettingsChanged = true;
}
function back() {
  if (session) {
    showScreen("editor");
    syncCanvas({ refresh: previewSettingsChanged });
    previewSettingsChanged = false;
  }
  else showScreen("welcome");
}
function closePopup() {
  $("history").hidden = $("engine-menu").hidden = true;
  $("engine-picker").setAttribute("aria-expanded", "false");
  pressed("toggle-history", false);
  updateFrame();
}
function popup(name) {
  const show = $(name).hidden;
  closePopup();
  $(name).hidden = !show;
  $("engine-picker").setAttribute("aria-expanded", !$("engine-menu").hidden);
  pressed("toggle-history", !$("history").hidden);
  updateFrame();
}
function updateFrame() {
  if (frameUpdate) cancelAnimationFrame(frameUpdate);
  const place = () => {
    const r = $("canvas").getBoundingClientRect();
    const visible = screenID === "editor" && r.width > 0 && r.height > 0;
    const rectangle = { op: "host.frame", visible, x: Math.round(r.x), y: Math.round(r.y), width: Math.floor(r.width), height: Math.floor(r.height) };
    const modal = !$("overlay").hidden;
    const popup = modal ? $("overlay").querySelector(".sheet") :
      [$("history"), $("engine-menu")].find(item => !item.hidden);
    const cover = popup || (!$("status").hidden && $("status"));
    if (visible && cover) {
      const b = cover.getBoundingClientRect();
      if (b.left < r.right && b.right > r.left && b.top < r.bottom && b.bottom > r.top) {
        rectangle.exclude = { x: Math.floor(b.left - rectangle.x), y: Math.floor(b.top - rectangle.y),
          right: Math.ceil(b.right - rectangle.x), bottom: Math.ceil(b.bottom - rectangle.y),
          radius: parseFloat(getComputedStyle(cover).borderTopLeftRadius) || 0 };
      }
    }
    const key = JSON.stringify([rectangle, !!popup, modal]);
    if (latestFrame !== key) {
      latestFrame = key;
      host.send(rectangle);
      if (visible && session) canvas({ kind: "shield", blocked: !!popup, modal });
    }
  };
  place();
  frameUpdate = requestAnimationFrame(place);
}
function bindDivider(side, name, prop) {
  const bar = $(side + "-divider"), panel = document.querySelector(name);
  const update = value => {
    preferences[side] = clamp(value, 190, Math.max(210, innerWidth * 0.4));
    $("columns").style.setProperty(prop, px(preferences[side]));
    bar.setAttribute("aria-valuenow", Math.round(preferences[side]));
    updateFrame();
  };
  const sign = side === "right" ? -1 : 1;
  bar.onpointerdown = event => {
    event.preventDefault();
    bar.setPointerCapture(event.pointerId);
    dragging = true;
    const start = event.clientX, width = panel.offsetWidth;
    bar.onpointermove = current => update(width + sign * (current.clientX - start));
    bar.onpointerup = bar.onpointercancel = () => {
      bar.onpointermove = bar.onpointerup = bar.onpointercancel = null;
      dragging = false;
      savePreferences();
      finishSwitch();
    };
  };
  bar.ondblclick = () => { delete preferences[side]; $("columns").style.removeProperty(prop); savePreferences(); };
  bar.onkeydown = event => {
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      update(panel.offsetWidth + sign * (event.key === "ArrowLeft" ? -8 : 8));
      savePreferences();
    }
  };
  on("toggle-" + (side === "left" ? "sidebar" : "inspector"), () => {
    const hidden = panel.getBoundingClientRect().width > 0;
    panel.hidden = bar.hidden = hidden;
    panel.classList.toggle("force", !hidden);
    pressed("toggle-" + (side === "left" ? "sidebar" : "inspector"), !hidden);
    updateFrame();
  });
}
function escapeMode() {
  if (modalClose) return closeDialog();
  if (!$("engine-menu").hidden || !$("history").hidden) return closePopup();
  if (screenID === "settings-page") return back();
  if (!session) return;
  if (interacting) toggleInteraction();
  else if (focusKey) toggleFocus();
  else if (tool !== "pointer") setTool("pointer");
  else if (selectedMark) chooseMark(null, null);
  else return selectLayer(null);
}
function shortcut(key, flags = {}) {
  if (key === "Escape") return escapeMode();
  if (modalClose || composing) return;
  const lower = key.toLowerCase();
  if (flags.command) {
    if (lower === "o") return $(flags.shift ? "sample" : "open-project").click();
    if (lower === "n") return $("new-project").click();
    if (!session) return;
    if (lower === "z" || lower === "y") return $(flags.shift || lower === "y" ? "redo" : "undo").click();
    if (lower === "0") return $("fit").click();
    if (lower === "r") return poll(true);
    if (lower === "+" || lower === "=") return $("zoom-in").click();
    if (lower === "-") return $("zoom-out").click();
    if (lower === "b" && flags.shift) return previewDesign();
    if (lower === "c" && selection.length) return $("copy-reference").click();
    if (lower === "g" && selection.length) return edit("グループ化", nodeOp(flags.shift ? "ungroup" : "group",
      { id: selection[0], member: selection.slice(1) }), selectResult);
    return;
  }
  if (!session || screenID !== "editor") return;
  if (lower === "i") return toggleInteraction();
  if (lower === "f") return toggleFocus();
  if (key === "Delete" || key === "Backspace") return deleteSelection();
  const tools = { v: "pointer", h: "hand", n: "note", p: "pen", e: "eraser", l: "lasso" };
  if (tools[lower]) setTool(tools[lower]);
}
function command(key) {
  if (key === "settings") return openSettings();
  if (key === "reload") return poll(true);
  if (key === "check") return previewDesign();
  if (fieldTarget(deepFocus()) && ["undo", "redo"].includes(key)) {
    document.execCommand(key);
    return;
  }
  if (["new-project", "open-project", "sample", "design"].includes(key) || session) controls.get(key)?.click();
}
function events(name, payload) {
  if (name === "canvas") return handleCanvas(payload);
  if (name === "checkClosed") { checkingDesign = false; return; }
  if (name === "command") return command(payload);
  if (name === "opened") {
    const reply = JSON.parse(payload);
    if (!reply.ok) throw Error(reply.error);
    return opened(reply.data);
  }
  if (name === "error") report(payload);
}


document.addEventListener("visibilitychange", scheduleMotion);
async function startApp() {
  collectLabels(document);
  const info = await host.call("home");
  appVersion = info.version;
  systemVersion = info.system || "WebView";
  preferences = { grid: false, ruler: true, guides: true, ...info.preferences };
  on("new-project", () => open("host.pickCreate"));
  on("open-project", () => open("host.pickOpen"));
  on("sample", () => open("example", { example: "sample" }));
  on("design", () => open("example", { example: "design" }));
  on("home", home);
  on("settings", openSettings);
  on("welcome-settings", openSettings);
  on("back", back);
  on("close-sheet", closeDialog);
  on("overlay", event => { if (event.target === $("overlay")) closeDialog(); });
  on("web-fonts", () => {
    preferences.webFonts = $("web-fonts").checked;
    savePreferences();
    invalidatePreviewSettings();
  }, "change");
  for (const key of ["theme", "language"]) on(key, () => {
    preferences[key] = $(key).value;
    applyPreferences();
    savePreferences();
    if (key === "theme") invalidatePreviewSettings();
  }, "change");
  bindDivider("left", "og-sidebar", "--sidebar-width");
  bindDivider("right", "og-inspector", "--inspector-width");
  bindProjects();
  bindEditor();
  bindInspector();
  bindEngines();
  document.addEventListener("compositionstart", () => { composing = true; }, true);
  document.addEventListener("compositionend", () => { composing = false; finishSwitch(); }, true);
  document.addEventListener("pointerdown", event => {
    const path = event.composedPath();
    if (!["history", "toggle-history", "engine-menu", "engine-picker"].some(id => path.includes($(id))) &&
        (!$("history").hidden || !$("engine-menu").hidden)) closePopup();
  }, true);
  document.addEventListener("keydown", guarded(event => {
    if (event.isComposing || event.defaultPrevented) return;
    if (modalClose && event.key === "Tab") {
      const group = Array.from($("overlay").querySelectorAll("button, input, textarea, select")).filter(n => !n.disabled);
      const index = group.indexOf(deepFocus());
      if (index < 0 || index === (event.shiftKey ? 0 : group.length - 1)) {
        event.preventDefault();
        group[event.shiftKey ? group.length - 1 : 0]?.focus();
      }
      return;
    }
    if (event.key !== "Escape" && fieldTarget(event.composedPath()[0])) return;
    if (event.key === "Backspace" || event.key === "Delete" || event.key === "Escape" ||
        ((event.metaKey || event.ctrlKey) && "zgy=0+-rno".includes(event.key.toLowerCase()))) event.preventDefault();
    if (!$("engine-menu").hidden && ["ArrowUp", "ArrowDown"].includes(event.key)) {
      const buttons = Array.from($("engine-menu").querySelectorAll("button"));
      buttons[(buttons.indexOf(deepFocus()) + (event.key === "ArrowUp" ? -1 : 1) + buttons.length) % buttons.length].focus();
      return;
    }
    return shortcut(event.key, keyInfo(event));
  }));
  window.addEventListener("resize", updateFrame);
  const observer = new ResizeObserver(updateFrame);
  for (const item of [$("canvas"), $("overlay").querySelector(".sheet"), $("history"), $("engine-menu"), $("status")])
    observer.observe(item);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", invalidatePreviewSettings);
  setInterval(() => poll(), 1150);
  applyPreferences();
  showHome(info);
  listPacks(await host.call("engine.list"));
  host.start(guarded(events));
  document.body.dataset.ready = "true";
}
startApp().catch(error => {
  const target = document.getElementById("welcome-error");
  if (target) { target.hidden = false; target.textContent = String(error); }
  console.error(error);
});
