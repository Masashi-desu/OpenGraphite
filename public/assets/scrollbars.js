// Keep each native scroll container, including keyboard focus and touch scrolling.
// Only the draggable thumb is drawn separately, outside the document flow.
document.addEventListener("DOMContentLoaded", () => {
  const viewport = document.scrollingElement;
  if (!viewport || !window.ResizeObserver || !window.PointerEvent ||
      !CSS.supports("scrollbar-width", "none")) return;

  const system = matchMedia("(forced-colors: active)");
  const surfaces = new Map();
  const grip = 12;
  const inset = 3;

  function thumbFor(surface, horizontal) {
    const thumb = document.createElement("div");
    thumb.className = "scroll-thumb " + (horizontal ? "horizontal" : "vertical");
    thumb.setAttribute("aria-hidden", "true");
    if (surface === viewport) thumb.classList.add("viewport");

    const offset = horizontal ? "scrollLeft" : "scrollTop";
    const pointer = horizontal ? "clientX" : "clientY";
    const translate = horizontal ? "translateX" : "translateY";
    let travel, range, start;
    function move() {
      const progress = Math.max(0, Math.min(1, surface[offset] / range));
      thumb.style.transform = translate + "(" + travel * progress + "px)";
    }
    thumb.addEventListener("pointerdown", event => {
      if (event.button !== 0 || !event.isPrimary) return;
      event.preventDefault();
      thumb.setPointerCapture(event.pointerId);
      thumb.classList.add("dragging");
      start = { id: event.pointerId, position: event[pointer], scroll: surface[offset] };
    });
    thumb.addEventListener("pointermove", event => {
      if (start?.id !== event.pointerId || !travel) return;
      surface[offset] = start.scroll + (event[pointer] - start.position) * range / travel;
    });
    function release() {
      start = null;
      thumb.classList.remove("dragging");
    }
    thumb.addEventListener("lostpointercapture", release);

    // The thumb sits outside its scroll container. Only route wheel input that
    // lands on this grip, leaving page scrolling and pinch-to-zoom native.
    if (surface !== viewport) thumb.addEventListener("wheel", event => {
      if (event.ctrlKey || !event.cancelable) return;
      const delta = horizontal ? event.deltaX || (event.shiftKey ? event.deltaY : 0) : event.deltaY;
      if (!delta) return;
      const page = horizontal ? surface.clientWidth : surface.clientHeight;
      const unit = event.deltaMode === 2 ? page : event.deltaMode === 1 ? 16 : 1;
      event.preventDefault();
      surface[offset] += delta * unit;
    }, { passive: false });

    function layout(parent, x, y, width, height, overflow, corner) {
      const size = horizontal ? width : height;
      const track = size - inset * 2 - (corner ? grip : 0);
      range = overflow;
      if (range <= 0 || track <= 0 || !width || !height) {
        if (start) release();
        thumb.remove();
        return;
      }
      const length = Math.max(Math.min(32, track / 2), track * size / (size + range));
      travel = track - length;
      // Slotted examples have space below the last line in their viewer.
      const below = horizontal && surface.matches("pre[data-code-viewer-code], .ds-atom-code-preview");
      thumb.style.left = x + (horizontal ? inset : width - grip) + "px";
      thumb.style.top = y + (horizontal ? height - (below ? 0 : grip) : inset) + "px";
      thumb.style.width = (horizontal ? length : grip) + "px";
      thumb.style.height = (horizontal ? grip : length) + "px";
      if (thumb.parentNode !== parent) parent.append(thumb);
      move();
    }
    return { layout, move, thumb };
  }

  function measure(surface) {
    // WebKit can report dimensions for the unpainted body of a closed disclosure.
    const hidden = surface.closest("details:not([open])");
    const width = hidden ? 0 : surface.clientWidth, height = hidden ? 0 : surface.clientHeight;
    const dx = surface.scrollWidth - width, dy = surface.scrollHeight - height;
    // A sticky menu owns its thumbs, so scrolling the page never repositions them.
    const menu = surface.closest(".reference-nav");
    const rect = surface.getBoundingClientRect();
    const origin = menu?.getBoundingClientRect();
    const left = surface === viewport ? 0 : rect.left + surface.clientLeft - (origin?.left ?? -scrollX);
    const top = surface === viewport ? 0 : rect.top + surface.clientTop - (origin?.top ?? -scrollY);
    return { surface, parent: menu || document.body, left, top, width, height, dx, dy };
  }

  function layout() {
    // Read every box before positioning any of the overlays.
    const boxes = Array.from(surfaces.keys(), measure);
    for (const { surface, parent, left, top, width, height, dx, dy } of boxes) {
      const { x, y } = surfaces.get(surface);
      x.layout(parent, left, top, width, height, dx, dy > 0);
      y.layout(parent, left, top, width, height, dy, dx > 0);
    }
  }

  const resize = new ResizeObserver(layout);
  function connect() {
    resize.disconnect();
    for (const [surface, { target, move, x, y }] of surfaces) {
      target.removeEventListener("scroll", move);
      surface.style.removeProperty("scrollbar-width");
      x.thumb.remove();
      y.thumb.remove();
    }
    surfaces.clear();
    if (system.matches || !getComputedStyle(viewport).getPropertyValue("--scrollbar-thumb-size")) return;
    const selector = "pre, code[tabindex], codetext, docs-navigation, .toc, .search-panel";
    const elements = [viewport, ...document.querySelectorAll(selector)];
    for (const host of document.querySelectorAll("code-viewer, doc-code-row")) {
      if (host.shadowRoot && !host.querySelector('[slot="code"]')) {
        elements.push(...host.shadowRoot.querySelectorAll(selector));
      }
    }
    for (const surface of elements) {
      const target = surface === viewport ? document : surface;
      const x = thumbFor(surface, true), y = thumbFor(surface, false);
      const move = () => {
        if (x.thumb.isConnected) x.move();
        if (y.thumb.isConnected) y.move();
      };
      surfaces.set(surface, { target, move, x, y });
      target.addEventListener("scroll", move, { passive: true });
      resize.observe(surface);
      surface.style.scrollbarWidth = "none";
    }
    resize.observe(document.body);
    // Filtering can change the scroll range without changing the panel's height.
    const results = document.getElementById("doc-results");
    if (results) resize.observe(results);
    layout();
  }

  system.addEventListener("change", connect);
  document.addEventListener("opengraphite:components-ready", connect);
  document.addEventListener("change", layout);
  document.addEventListener("toggle", layout, true);
  // A preview may add its companion stylesheet after the deferred scripts.
  window.addEventListener("load", () => { if (!surfaces.size) connect(); }, { once: true });
  window.addEventListener("resize", layout);
  document.fonts.ready.then(layout);
  connect();
});
