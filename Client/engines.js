// The selected engine belongs to this window. Every result carries both a
// switch generation and a per-placement ticket. Old responses have no effect.
let engine = "system", requestedEngine = "system", generation = 0, readyEngine = true;
let pendingSwitch, engineError, actualEngine, packs = [], installing, eventBusy = false, eventTimer;
let ticket = 0, renderTask, motionTimer;
const needs = new Map(), activeTickets = new Map(), actions = [];
const engineName = key => key === "webkit" ? "WebKit" : key === "chromium" ? "Chromium" : translate("システム");
const engineInfo = key => packs.find(pack => pack.engine === key);
function updateEngineLabel() {
  const current = engineName(engine);
  const pending = !engineError && (requestedEngine !== engine || !readyEngine);
  const picker = $("engine-picker");
  $("engine-label").textContent = engineError ? engineName(requestedEngine) + " · " + translate("停止") : pending ? engineName(requestedEngine) + "…" : current;
  picker.setAttribute("aria-busy", pending);
  picker.title = engineError || (pending ? engineName(requestedEngine) + " を起動中" :
    engine === "system" ? systemVersion : current + " " + actualEngine?.version + " · " + actualEngine?.build);
  for (const name of ["system", "webkit", "chromium"]) {
    const row = $(name);
    const pack = engineInfo(name);
    row.setAttribute("aria-checked", name === engine && readyEngine && !pending);
    row.querySelector("small").textContent = name === "system" ? systemVersion.split(" ")[0] :
      pack?.installed ? "r" + pack.build : translate("未導入");
  }
}
function listPacks(info) {
  packs = info.packs;
  for (const pack of packs) {
    const key = pack.engine;
    const size = (pack.bytes / 1048576).toFixed(1) + " MiB";
    $(key + "-version").textContent = [pack.version, "r" + pack.build, "Playwright " + pack.driver,
      pack.installed ? translate("導入済み") : size].filter(Boolean).join(" · ");
    const installingHere = installing === key;
    $(key + "-install").hidden = installingHere;
    $(key + "-install").textContent = translate(pack.installed || pack.present ? "再インストール" : "追加");
    $(key + "-install").disabled = !!installing || !pack.supported;
    $(key + "-remove").disabled = !!installing;
    $(key + "-remove").hidden = !pack.present;
    $(key + "-cancel").hidden = !installingHere;
    if (!installingHere) $(key + "-info").textContent = pack.supported ? "" : "この環境では利用できません。";
  }
  $("licenses").textContent = [
    "Playwright · Apache-2.0 · Microsoft    /    Node.js · MIT and third-party notices",
    "WebKit · LGPL / BSD    /    Chrome for Testing · Google and third-party licenses",
    ...packs.map(p => [engineName(p.engine), p.location, p.source, p.sha256, p.driverSource].join("\n")),
    "制御ランタイムのライセンスは shared/playwright/driver/LICENSE と package/ThirdPartyNotices.txt にあります。"
  ].join("\n\n");
  updateEngineLabel();
}
async function installPack(key) {
  if (installing) return;
  if (engine === key || requestedEngine === key) await switchEngine("system");
  installing = key;
  listPacks({ packs });
  $(key + "-info").textContent = translate("準備中…");
  try { await host.call("engine.install", { engine: key }); scheduleEvents(); }
  catch (error) { installing = null; listPacks({ packs }); throw error; }
}
async function removePack(key) {
  if (engine === key || requestedEngine === key) await switchEngine("system");
  listPacks(await host.call("engine.remove", { engine: key }));
}
function scheduleEvents(delay = 30) {
  clearTimeout(eventTimer);
  if (installing || requestedEngine !== "system") eventTimer = setTimeout(guarded(readEvents), delay);
}
async function readEvents() {
  if (eventBusy) return;
  eventBusy = true;
  try {
    const message = await host.call("engine.events");
    if (!message) return;
    const key = message.engine;
    if (message.event === "progress") {
      const stage = message.stage === "verify" ? "起動と整合性を確認中…" :
        "ダウンロード中 " + Math.floor(message.received / message.total * 100) + "%";
      $(key + "-info").textContent = stage;
    } else if (message.event === "installed") {
      installing = null;
      listPacks(message.data || await host.call("engine.list"));
      if (message.error) $(key + "-info").textContent = message.error;
      else status(engineName(key) + " を追加しました。");
    } else if (message.generation === generation && key === requestedEngine) {
      if (message.event === "started") {
        actualEngine = message.actual;
        engine = key;
        readyEngine = true;
        updateEngineLabel();
        syncCanvas({ refresh: true });
        startRender();
      } else if (message.event === "rendered" || message.event === "renderFailed") {
        if (renderTask?.ticket === message.ticket) renderTask = null;
        if ((message.hitTicket || activeTickets.get(message.instance) === message.ticket) &&
            documentKeys.get(message.instance)?.revision === message.revision) {
          if (message.event === "renderFailed") {
            canvas({ kind: "unavailable", instance: message.instance, generation, message: message.error });
          } else {
            canvas({ kind: "image", ...message });
            if (message.measurement?.moving && message.instance === activeInstance) scheduleMotion();
          }
        }
        startRender();
      } else if (message.event === "stopped") {
        engineStopped(key, message.error);
        return;
      }
    }
  } finally {
    eventBusy = false;
    if (installing || requestedEngine !== "system" && !engineError)
      scheduleEvents(renderTask || !readyEngine ? 25 : installing ? 130 : 650);
  }
}
function engineStopped(key, reason) {
  readyEngine = false;
  engineError = engineName(key) + " を表示できません。 " + reason;
  clearRequests();
  clearMeasurements();
  updateEngineLabel();
  canvas({ kind: "failed", engine: key, message: reason, generation });
  report(Error(engineError));
}
function clearRequests() {
  clearTimeout(motionTimer);
  needs.clear();
  actions.length = 0;
  activeTickets.clear();
  renderTask = null;
}
async function resetEngine() {
  generation++;
  pendingSwitch = engineError = undefined;
  if (requestedEngine !== "system" || engine !== "system") await host.call("engine.stop");
  engine = requestedEngine = "system";
  readyEngine = true;
  actualEngine = null;
  clearRequests();
  updateEngineLabel();
}
function finishSwitch() {
  if (pendingSwitch && !locked()) {
    const key = pendingSwitch;
    pendingSwitch = null;
    guarded(switchEngine)(key);
  }
}
async function switchEngine(key) {
  closePopup();
  if (!session || !["system", "webkit", "chromium"].includes(key)) return;
  if (locked()) { pendingSwitch = key; return; }
  if (key === engine && requestedEngine === key && readyEngine) return;
  if (key !== "system" && !engineInfo(key)?.installed) {
    await openSettings();
    $(key + "-install").focus();
    return status(engineName(key) + " は未導入です。現在の表示は " + engineName(engine) + " です。");
  }
  generation++;
  readyEngine = false;
  engineError = undefined;
  requestedEngine = key;
  clearRequests();
  clearMeasurements();
  updateEngineLabel();
  syncCanvas({ refresh: true });
  const current = generation;
  try {
    if (key === "system") {
      await host.call("engine.stop");
      if (current !== generation) return;
      engine = "system";
      readyEngine = true;
      actualEngine = null;
      updateEngineLabel();
      syncCanvas({ refresh: true });
    } else {
      await host.call("engine.activate", { engine: key, generation });
      if (current === generation) scheduleEvents();
    }
  } catch (error) {
    if (current === generation) engineStopped(key, error.message);
  }
}


// The next frame can only be requested after a completed measurement. A
// click, scroll, edit or switch supersedes the pending sample for this sheet.
function scheduleMotion() {
  clearTimeout(motionTimer);
  const instance = activeInstance, prior = activeTickets.get(instance);
  const visible = () => interacting && screenID === "editor" && !document.hidden &&
    readyEngine && engine !== "system" && instance === activeInstance;
  if (!prior || !visible()) return;
  motionTimer = setTimeout(() => {
    if (visible() && activeTickets.get(instance) === prior && documentKeys.has(instance))
      enqueueRender({ instance, generation });
  }, 90);
}
function enqueueRender(request) {
  if (!readyEngine || engine === "system" || request.generation !== generation) return;
  const id = ++ticket;
  const { instance, action } = request;
  const input = documentKeys.get(instance);
  if (!input) return;
  const pending = { ...request, revision: input.revision, ticket: id };
  if (!action) {
    activeTickets.set(instance, id);
    needs.set(instance, pending);
  } else {
    // Preserve the order of clicks and typing. Only coalesce adjacent samples
    // for a single placement and a single version of its document.
    if (action.type !== "hit") activeTickets.set(instance, id);
    const last = actions.at(-1);
    if (last?.instance === instance && last.revision === input.revision && last.action.type === action.type) {
      if (action.type === "wheel") { action.dx += last.action.dx; action.dy += last.action.dy; actions.pop(); }
      if (action.type === "hover") actions.pop();
      if (action.type === "type" && last.action.text.length < 4000) { action.text = last.action.text + action.text; actions.pop(); }
    }
    actions.push(pending);
  }
  startRender();
}
function startRender() {
  if (renderTask || !readyEngine) return;
  const first = actions.shift() || needs.get(activeInstance) || needs.values().next().value;
  if (!first) return;
  if (!first.action) needs.delete(first.instance);
  const input = documentKeys.get(first.instance);
  if (!input || input.revision !== first.revision) { queueMicrotask(startRender); return; }
  renderTask = first;
  host.call("engine.render", {
    ...input, ...first, engine, generation,
    transient: first.instance !== activeInstance && !first.action,
    watchMotion: first.instance === activeInstance && interacting,
    focus: first.instance === activeInstance ? focusKey || null : null,
    initialScroll: metrics.get(first.instance)?.scroll,
    selection: first.instance === activeInstance ? selectedKeys() : []
  }).then(() => scheduleEvents(10)).catch(error => {
    if (renderTask === first) {
      renderTask = null;
      if (documentKeys.get(first.instance)?.revision === first.revision && activeTickets.get(first.instance) === first.ticket)
        canvas({ kind: "unavailable", instance: first.instance, generation, message: error.message });
      startRender();
    }
  });
}
async function requestPage(data) {
  if (data.generation !== generation || data.revision !== session?.revision || !readyEngine) return;
  const view = cardViews().find(entry => entry.instance === data.instance);
  if (!view) return;
  const ticketID = ++ticket;
  activeTickets.set(data.instance, ticketID);
  const current = () => activeTickets.get(data.instance) === ticketID && data.generation === generation &&
    data.revision === session?.revision && data.window === session?.window;
  const density = Math.min(devicePixelRatio, 2);
  const safeScale = view.width * view.height * density ** 2 <= 64 * 1024 * 1024 &&
    Math.max(view.width, view.height) * density <= 32767 ? density : 1;
  try {
    const input = await host.call("preview", {
      ...revision(), card: view.card, width: view.width, height: view.height, target: view.target,
      theme: matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
      scale: engine === "system" ? devicePixelRatio : safeScale,
      webFonts: !!preferences.webFonts, language: view.language
    });
    if (!current()) return;
    documentKeys.set(data.instance, { ...input, target: view.target });
    canvas({ kind: "input", instance: data.instance, revision: data.revision, generation, input });
    if (engine !== "system") enqueueRender({ instance: data.instance, generation, scroll: data.scroll,
      overview: !!data.overview, measureOnly: !!data.measureOnly });
  } catch (error) {
    // A revision that superseded a pending read has already scheduled a
    // replacement. Never attach its error to the new sheet.
    if (mutationPending) await commitChain;
    if (!current()) return;
    canvas({ kind: "unavailable", instance: data.instance, generation, message: error.message });
    report(error);
  }
}
function bindEngines() {
  on("engine-picker", () => popup("engine-menu"));
  on("engine-picker", event => {
    if (["Enter", " ", "ArrowDown"].includes(event.key)) {
      event.preventDefault();
      popup("engine-menu");
      $(engine).focus();
    }
  }, "keydown");
  on("manage", openSettings);
  for (const key of ["system", "webkit", "chromium"]) {
    on(key, () => switchEngine(key));
    if (key === "system") continue;
    on(key + "-install", () => installPack(key));
    on(key + "-remove", () => removePack(key));
    on(key + "-cancel", async () => {
      const info = await host.call("engine.cancel");
      installing = null;
      listPacks(info);
    });
  }
}
