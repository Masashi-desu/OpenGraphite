// Shared by the sandboxed System sheet and the two headless browsers.
// This file has no editor/host capability. It only measures the current document
// and accepts temporary presentation changes through a private MessagePort.
(() => {
  "use strict";
  const script = document.currentScript;
  const config = JSON.parse(script.dataset.configuration);
  script.remove();
  const { card, revision, target, media = [], theme } = config;
  const root = document.documentElement;
  const fields = { ...config.context?.fieldMocks };
  if (config.language) fields.selectedLanguage = config.language;
  const placementMocks = config.context?.placementMocks || {};
  const fallback = { lang: root.lang, dir: root.dir };
  const { ogLangSource: langSource = "literal", ogLangField: langField = "",
          ogDirSource: dirSource = "literal", ogDirField: dirField = "" } = root.dataset;
  const binding = (source, key, value) => source === "binding" && Object.hasOwn(fields, key) ? String(fields[key]) : value;
  const lang = config.language || binding(langSource, langField, root.lang);
  const rtl = /^(ar|arc|dv|fa|ha|he|khw|ks|ku|ps|ur|yi)(?:[-_]|$)/i;
  const dir = dirSource === "auto" && lang ? (rtl.test(lang) ? "rtl" : "ltr") : binding(dirSource, dirField, root.dir);
  const context = {
    fields: Object.freeze(fields), placementMocks: Object.freeze(placementMocks),
    document: Object.freeze({ lang, locale: lang, langSource, langField, langFallback: fallback.lang,
      dir, dirSource, dirField, dirFallback: fallback.dir }),
  };
  for (const [key, value] of Object.entries(fields)) {
    if (/^[A-Za-z_$][\w$]*$/.test(key) && !(key in context) && key !== "prototype") context[key] = value;
  }
  window.__OPENGRAPHITE_PREVIEW_CONTEXT__ = Object.freeze(context);
  if (lang) root.lang = lang;
  if (dir) root.dir = dir;
  if (["light", "dark"].includes(theme)) {
    root.style.colorScheme = theme;
    root.dataset.theme = theme;
  }

  let ready = false, connected = false, receivedState = false, interactive = false;
  let selection = [], preview = [], focusEffects = [], initialState;
  let send = () => {};
  const diagnostics = new Set();
  const warn = message => { if (diagnostics.size < 10) diagnostics.add(String(message).slice(0, 256)); };
  const runtime = () => window.OpenGraphiteRuntime;
  const schedule = callback => document.hidden ? setTimeout(callback, 12) : requestAnimationFrame(callback);
  const frame = () => new Promise(schedule);
  const authored = new WeakMap();
  const placementSources = new WeakMap();
  let placementCopies = new WeakMap();
  function authoredPath(el) {
    // A declarative template may be cloned into an open shadow root after
    // DOMContentLoaded. Resolve its path on first inspection as well.
    if (authored.has(el)) return authored.get(el);
    const path = el.getAttribute(config.locator);
    if (path) {
      authored.set(el, path);
      el.removeAttribute(config.locator);
    }
    return path;
  }
  const marker = el => el && !authoredPath(el) ? el.getAttribute("data-og-internal-id")?.trim() || "" : "";
  const displayName = el => el?.getAttribute("data-og-id") || runtime()?.hostIDFor(el) || "";
  const visual = el => runtime()?.generatedRootFor(el) || el;
  const timeout = ms => new Promise(resolve => setTimeout(resolve, ms));
  // document.images and document.styleSheets exclude resources inside a
  // component's shadow tree, even when they affect the first measured frame.
  async function waitForLayoutResources(resize) {
    const pending = [];
    function collect(root) {
      for (const el of root.querySelectorAll("*")) {
        if (el.shadowRoot) collect(el.shadowRoot);
        // Metadata and seek handlers may resize a video after the first
        // measurement without changing the dimensions of the document body.
        if (el instanceof HTMLVideoElement) resize?.observe(el);
        if (el instanceof HTMLImageElement && el.loading !== "lazy") pending.push(el.decode());
        if (el instanceof HTMLLinkElement && el.relList.contains("stylesheet") && !el.disabled && !el.sheet) {
          pending.push(new Promise(resolve => {
            el.addEventListener("load", resolve, { once: true });
            el.addEventListener("error", resolve, { once: true });
          }));
        }
      }
    }
    collect(document);
    await Promise.allSettled(pending);
    await document.fonts.ready;
  }
  const measuredStyles = ("display position visibility opacity z-index overflow overflow-x overflow-y " +
    "width height min-width min-height max-width max-height box-sizing left top right bottom inset " +
    "margin margin-top margin-left margin-right margin-bottom padding padding-top padding-bottom padding-left padding-right " +
    "border border-color border-width border-style border-radius box-shadow background background-color background-image " +
    "color font font-family font-size font-weight font-style line-height letter-spacing white-space text-align text-decoration " +
    "writing-mode flex-direction align-items justify-content gap row-gap column-gap flex-wrap flex-grow flex-shrink flex-basis " +
    "grid-template-columns grid-template-rows align-self object-fit aspect-ratio transform scale content-visibility " +
    "stroke-width mask-image -webkit-mask-image animation animation-name animation-duration animation-delay " +
    "animation-timing-function animation-iteration-count animation-direction animation-fill-mode animation-play-state " +
    "animation-timeline animation-range scroll-timeline view-timeline timeline-scope").split(" ");

  // Generated nodes represent their source placement. In a component master the
  // shadow contents correspond to the template, so that its own layers remain selectable.
  function source(element) {
    element = placementSources.get(element) || element;
    const rt = runtime();
    const visited = new Set();
    while (rt?.isGenerated(element)) {
      if (visited.has(element)) break;
      visited.add(element);
      const host = rt.instanceFor(element);
      if (!host || host.localName !== "og-instance") break;
      element = host;
    }
    return element;
  }
  function domPath(el) {
    const path = authoredPath(el);
    if (path) return path;
    const parts = [];
    while (el?.nodeType === 1) {
      let index = 1;
      for (let prev = el.previousElementSibling; prev; prev = prev.previousElementSibling) {
        if (prev.localName === el.localName && !runtime()?.isGenerated(prev)) index++;
      }
      parts.unshift(el.localName.toLowerCase() + ":nth-of-type(" + index + ")");
      if (el.parentElement) el = el.parentElement;
      else {
        const host = el.getRootNode()?.host;
        if (host) parts.unshift("template:nth-of-type(1)");
        el = host;
      }
    }
    return parts.join(" > ");
  }
  function rect(el) {
    const b = visual(el).getBoundingClientRect();
    return { x: b.left + scrollX, y: b.top + scrollY, width: b.width, height: b.height };
  }
  function identify(el) {
    if (!el || el === document.body || el === root) return null;
    el = source(el);
    return { id: marker(el), path: domPath(el), tag: el.localName, name: displayName(el), rect: rect(el) };
  }
  function atPoint(x, y) {
    let item = document.elementFromPoint(x, y);
    while (item?.shadowRoot?.elementFromPoint) {
      const inner = item.shadowRoot.elementFromPoint(x, y);
      if (!inner || inner === item) break;
      item = inner;
    }
    return item;
  }
  function hit(x, y, direct = false) {
    const el = atPoint(x, y);
    const item = identify(el);
    if (item && direct) {
      const node = source(el);
      if (node.hasAttribute("data-i18n-key")) {
        const binding = window.OpenGraphiteI18n?.sourceFor?.(node);
        const plain = Array.from(node.childNodes).every(n => n.nodeType === Node.TEXT_NODE);
        item.text = plain ? node.textContent : null;
        if (binding) item.binding = { ...binding };
      }
    }
    return item;
  }

  // Pan in the surface under the pointer, including overflow containers
  // inside components. Keep a scroll chain inside the page at its edges.
  function wheel({ x, y, dx, dy }) {
    let el = atPoint(x, y);
    while (el && el !== document.scrollingElement) {
      const style = getComputedStyle(el);
      for (const axis of ["X", "Y"]) {
        const horizontal = axis === "X";
        const delta = horizontal ? dx : dy, property = horizontal ? "scrollLeft" : "scrollTop";
        if (!delta || !/^(auto|scroll|overlay)$/.test(style["overflow" + axis])) continue;
        const before = el[property];
        el.scrollBy({ [horizontal ? "left" : "top"]: delta, behavior: "instant" });
        if (before !== el[property] || /^(contain|none)$/.test(style["overscrollBehavior" + axis])) {
          if (horizontal) dx = 0; else dy = 0;
        }
      }
      if (!dx && !dy) break;
      el = el.assignedSlot || el.parentElement || el.getRootNode()?.host;
    }
    if (dx || dy) scrollBy({ left: dx, top: dy, behavior: "instant" });
    update();
  }
  function restoreScroll(scroll) {
    if (!scroll) return;
    const set = (el, p) => el.scrollTo({ left: Number(p.x) || 0, top: Number(p.y) || 0, behavior: "instant" });
    set(window, scroll);
    if (!scroll.containers?.length) return;
    const all = elements();
    for (const item of scroll.containers) {
      const [el] = targets([item.key], all);
      if (el) set(visual(el), item);
    }
  }
  function elements() {
    const all = runtime()?.elementsForInspection() || document.body?.querySelectorAll("*") || [];
    return Array.from(all).filter(el => el !== document.body && !/^(script|style|link|meta|template|title)$/.test(el.localName));
  }
  function match(el, key) {
    return typeof key === "string" ? (marker(el) === key || displayName(el) === key || domPath(el) === key)
      : (key?.id ? marker(el) === key.id : domPath(el) === key?.path);
  }
  function targets(keys, all = elements()) {
    const result = [];
    for (const key of keys) {
      const found = all.filter(el => source(el) === el && match(el, key));
      if (found.length === 1) result.push(found[0]);
    }
    return result;
  }
  function details(el) {
    const item = identify(el);
    if (!item) return null;
    const style = getComputedStyle(visual(el));
    item.styles = Object.fromEntries(measuredStyles.map(name => [name, style.getPropertyValue(name)]));
    return item;
  }
  function fontStatus() {
    const families = new Map();
    for (const face of document.fonts) {
      if (face.status === "unloaded") continue;
      const info = families.get(face.family) || { family: face.family, loaded: 0, pending: 0, failed: 0 };
      if (face.status === "loaded") info.loaded++;
      else if (face.status === "loading") info.pending++;
      else {
        info.failed++;
        warn(face.family + " を読み込めません。代替書体で表示しています。");
      }
      families.set(face.family, info);
    }
    return [...families.values()];
  }
  function collapsed(el) {
    // Some engines report layout boxes for the body of a closed <details>.
    // Only its first summary and that summary's descendants are painted.
    let details = el.parentElement?.closest("details:not([open])");
    while (details) {
      if (!details.querySelector(":scope > summary")?.contains(el)) return true;
      details = details.parentElement?.closest("details:not([open])");
    }
    return false;
  }
  function snapshot(keys = selection, watchMotion = false) {
    const all = elements(), nodes = [], links = [], containers = [];
    const seen = new Set();
    for (const el of all) {
      if (collapsed(el)) continue;
      if (el.localName === "a" && el.hasAttribute("href") && el.getClientRects().length &&
          getComputedStyle(el).visibility === "visible") {
        const href = el.getAttribute("href");
        let path = "";
        try {
          const address = new URL(href, document.baseURI);
          if (address.origin === location.origin) path = decodeURIComponent(address.pathname.split("/").slice(3).join("/"));
        } catch { /* Malformed links stay visible as diagnostics. */ }
        links.push({ href, path, rect: rect(el), id: marker(source(el)) });
      }
      if (source(el) !== el || seen.has(el)) continue;
      seen.add(el);
      const item = identify(el);
      if (!item || (!item.rect.width && !item.rect.height)) continue;
      const rendered = visual(el);
      if (rendered.scrollTop || rendered.scrollLeft) {
        containers.push({ key: item.id ? { id: item.id } : { path: item.path }, x: rendered.scrollLeft, y: rendered.scrollTop });
      }
      const style = getComputedStyle(rendered);
      if (style.visibility !== "visible" || style.pointerEvents === "none") continue;
      nodes.push(item);
    }
    const selected = targets(keys, all).map(details).filter(Boolean);
    const body = document.body;
    const moving = watchMotion && (
      document.getAnimations().some(a => a.playState === "running" && a.playbackRate !== 0) ||
      all.some(el => el.localName === "video" && !el.paused && !el.ended && !el.error && el.playbackRate !== 0)
    );
    return { card, revision, selected, nodes, links, ...(watchMotion && { moving }), scroll: { x: scrollX, y: scrollY, containers },
      viewport: { width: innerWidth, height: innerHeight, scale: devicePixelRatio },
      size: { width: Math.max(root.scrollWidth, body?.scrollWidth || 0, innerWidth),
        height: Math.max(root.scrollHeight, body?.scrollHeight || 0, innerHeight) },
      media: media.filter(query => matchMedia(query).matches),
      language: root.lang, dir: root.dir, fonts: fontStatus(), diagnostics: [...diagnostics] };
  }


  // Session-only effects preserve the layout, inline style and source identity.
  function focus(key) {
    focusEffects.forEach(animation => animation.cancel());
    focusEffects = [];
    if (!key || key.page) return;
    const [node] = targets([key]);
    if (!node) return;
    const show = (el, visibility) => {
      const animation = el.animate([{ visibility }, { visibility }], { duration: 86400000, fill: "both" });
      animation.pause();
      animation.currentTime = 0;
      focusEffects.push(animation);
    };
    let ancestor = visual(node);
    show(ancestor, "visible");
    while (ancestor && ancestor !== document.body) {
      for (const sibling of ancestor.parentNode?.children || []) if (sibling !== ancestor) show(sibling, "hidden");
      ancestor = ancestor.parentElement || ancestor.getRootNode()?.host;
    }
  }
  function temporary(changes) {
    for (const undo of preview.reverse()) undo();
    preview = [];
    for (const change of changes || []) {
      const [source] = targets([change.key]);
      if (!source) continue;
      const master = visual(source);
      for (const el of [master, ...(placementCopies.get(master) || [])]) {
        const original = el.getAttribute("style");
        preview.push(() => original === null ? el.removeAttribute("style") : el.setAttribute("style", original));
        el.style.setProperty(change.property, change.value, "important");
      }
    }
  }
  let scheduled = false;
  function update() {
    if (!connected || !receivedState || !ready || scheduled) return;
    scheduled = true;
    schedule(() => {
      scheduled = false;
      send({ kind: "measurement", data: snapshot() });
    });
  }
  function receive({ data }) {
    if (data.kind === "state") {
      // The MessageChannel is available in <head>. Defer the initial
      // selection, focus and nested scroll until the layout has settled.
      if (!ready) { initialState = { ...initialState, ...data }; return; }
      receivedState = true;
      selection = data.selection || [];
      interactive = !!data.interactive;
      if (data.scroll) restoreScroll(data.scroll);
      if (data.focus !== undefined) focus(data.focus);
      if (data.preview) temporary(data.preview);
      update();
    } else if (data.kind === "scroll") {
      wheel(data);
    } else if (data.kind === "hit") {
      send({ kind: "hit", ticket: data.ticket, data: hit(data.x, data.y, data.direct) });
    }
  }
  if (parent !== window) {
    const channel = new MessageChannel();
    send = channel.port1.postMessage.bind(channel.port1);
    channel.port1.onmessage = receive;
    parent.postMessage({ kind: "og-document", card, revision }, "*", [channel.port2]);
    connected = true;
    window.addEventListener("scroll", update, { passive: true, capture: true });
    window.addEventListener("resize", update);
    document.addEventListener("keydown", event => {
      if (interactive && event.isTrusted && event.key === "Escape" && !event.isComposing) send({ kind: "leave" });
    }, true);
  }
  document.addEventListener("click", event => {
    const anchor = event.composedPath().find(node => node.localName === "a");
    if (!anchor) return;
    const href = anchor.getAttribute("href") || "";
    if (href.startsWith("#")) return;
    event.preventDefault();
    if (event.isTrusted && interactive) send({ kind: "link", href });
  }, true);

  let componentsReady;
  const components = new Promise(resolve => { componentsReady = resolve; });
  function previewFields(host) {
    const id = marker(host);
    const key = id && Object.hasOwn(placementMocks, id) ? id : displayName(host);
    return { ...fields, ...(key && Object.hasOwn(placementMocks, key) ? placementMocks[key] : {}) };
  }

  // The live master already contains the expanded templates and resolved URLs.
  // cloneNode alone loses open shadow trees. Map hits back to the original
  // elements, keeping just one set of editable nodes in the measurements.
  function copyForPlacement(node) {
    const copy = node.cloneNode(false);
    if (node.nodeType !== Node.ELEMENT_NODE) return copy;
    placementSources.set(copy, node);
    if (!placementCopies.has(node)) placementCopies.set(node, []);
    placementCopies.get(node).push(copy);
    const copyChildren = (from, to) => {
      for (const child of from.childNodes) {
        if (child.localName !== "script" && child.localName !== "template") {
          to.append(copyForPlacement(child));
        }
      }
    };
    copyChildren(node, copy);
    if (node.shadowRoot) {
      const shadow = copy.shadowRoot || copy.attachShadow({ mode: "open" });
      shadow.replaceChildren();
      copyChildren(node.shadowRoot, shadow);
    }
    return copy;
  }
  function renderPlacements() {
    if (!config.component) return;
    placementCopies = new WeakMap();
    const placements = document.querySelectorAll("og-placement");
    if (!placements.length) return;
    const origins = new Map();
    // Use the same source nodes as the inspector, including the editable
    // contents of a master's open shadow tree. Never index generated copies.
    for (const element of elements()) {
      if (!element.hasAttribute("data-og-internal-id") || source(element) !== element) continue;
      const id = marker(element);
      if (id) origins.set(id, origins.has(id) ? null : element);
    }
    for (const host of placements) {
      const origin = origins.get(host.getAttribute("data-og-source-node-internal-id"));
      if (host.getAttribute("data-og-source-component-internal-id") !== card ||
          !origin || origin.contains(host) || origin.closest("og-placement") || origin.querySelector("og-placement")) {
        warn(displayName(host) + " 同じコンポーネント内の参照先を確認してください。");
        continue;
      }
      // A private, non-clonable shadow root keeps copies out of serialization,
      // document selectors and the source ID namespace.
      const shadow = host.shadowRoot || host.attachShadow({ mode: "open" });
      const styles = origin.getRootNode().querySelectorAll('style,link[rel~="stylesheet"]');
      const copy = copyForPlacement(origin);
      runtime()?.applyPreviewState(copy, previewFields(host));
      shadow.replaceChildren(...Array.from(styles, style => style.cloneNode(true)), copy);
    }
  }
  document.addEventListener("opengraphite:components-ready", () => {
    for (const host of document.querySelectorAll("og-instance")) {
      const rendered = visual(host);
      if (host === rendered) {
        if (runtime()?.componentError(host)) warn(displayName(host) + " " + runtime().componentError(host));
        continue;
      }
      runtime()?.applyPreviewState(rendered, previewFields(host));
    }
    renderPlacements();
    componentsReady();
    update();
  });
  document.addEventListener("opengraphite:components-error", event => { warn(event.detail); componentsReady(); });
  window.addEventListener("error", event => {
    const resource = event.target?.getAttribute?.("src") || event.target?.getAttribute?.("href");
    if (resource || event.message) warn(resource || event.message);
  }, true);
  document.addEventListener("DOMContentLoaded", async () => {
    if (config.locator) document.querySelectorAll("[" + config.locator + "]").forEach(authoredPath);
    if (runtime()) await Promise.race([components, timeout(2500)]);
    else renderPlacements();
    const translations = window.OpenGraphiteI18n?.ready;
    if (translations) await Promise.race([translations, timeout(1800)]);
    const resize = connected ? new ResizeObserver(update) : null;
    await Promise.race([waitForLayoutResources(resize), timeout(1800)]);
    if (target) {
      focus(target);
      const [node] = targets([target]);
      if (node) visual(node).scrollIntoView({ block: "start", inline: "start", behavior: "instant" });
    }
    // A live sheet measures on the next update after the parent's selection
    // and scroll state are applied. Only standalone captures need a paint
    // barrier here; waiting twice also delays the first editable frame.
    if (!connected) await Promise.race([frame().then(frame), timeout(120)]);
    ready = true;
    if (connected) {
      resize.observe(document.body);
      document.fonts.addEventListener("loadingdone", update);
      if (initialState) { receive({ data: initialState }); initialState = undefined; }
      // Otherwise the first parent state will trigger the measurement.
    }
  }, { once: true });
  Object.defineProperty(window, "OGMeasure", { value: Object.freeze({
    get ready() { return ready; }, snapshot, hit, temporary, focus, restoreScroll,
  }) });
})();
