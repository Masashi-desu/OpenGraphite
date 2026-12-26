// One drawing contract for the interactive canvas and ogkiln screenshot canvas.
(() => {
  "use strict";
  const ns = "http://www.w3.org/2000/svg";
  const svg = (tag, attributes) => {
    const el = document.createElementNS(ns, tag);
    for (const [name, value] of Object.entries(attributes)) el.setAttribute(name, value);
    return el;
  };
  const color = (value, fallback) => /^#[\da-f]{6}(?:[\da-f]{2})?$/i.test(value) ? value : fallback;
  const line = (width, pressure = 1) => Math.max(0.5, Math.min(256, width) *
    (0.35 + Math.min(1, Math.max(0, pressure)) * 1.15));
  const lineWidth = (stroke, a, b) => line(stroke.lineWidth || 2, ((a.pressure ?? 1) + (b.pressure ?? 1)) / 2);
  function drawStroke(target, stroke) {
    const points = stroke.points || [];
    const ink = color(stroke.color, "#e94f42");
    for (let n = 0; n < points.length; n++) {
      const a = points[Math.max(0, n - 1)], b = points[n];
      const width = lineWidth(stroke, a, b);
      if (n) target.append(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, stroke: ink,
        "stroke-width": width, "stroke-linecap": "round" }));
      else if (points.length === 1) target.append(svg("circle", { cx: b.x, cy: b.y, r: width / 2, fill: ink }));
    }
  }
  // Keep notes legible above ink without mutating the project array or
  // changing the paint order of items within the same layer.
  function ordered(items) {
    return [...items.filter(item => item.kind === "ink"), ...items.filter(item => item.kind === "stickyNote")];
  }
  function create(item, offsetX = 0, offsetY = 0) {
    const { x, y, width, height } = item.frame;
    const element = document.createElement("div");
    element.className = "annotation";
    Object.assign(element.style, { position: "absolute", left: (x - offsetX) + "px", top: (y - offsetY) + "px",
      width: width + "px", height: height + "px", boxSizing: "border-box" });
    if (item.kind === "ink") {
      element.classList.add("ink");
      const shape = svg("svg", { width: "100%", height: "100%", viewBox: "0 0 " + width + " " + height, overflow: "visible" });
      for (const stroke of item.strokes || []) drawStroke(shape, stroke);
      element.append(shape);
    } else {
      Object.assign(element.style, { background: color(item.backgroundColor, "#ffe88a"),
        color: color(item.textColor, "#231f14"), padding: "14px", overflow: "hidden", borderRadius: "6px",
        font: "500 " + Math.min(128, Math.max(8, item.fontSize || 16)) + "px/1.45 system-ui,sans-serif",
        whiteSpace: "pre-wrap", overflowWrap: "anywhere", boxShadow: "0 2px 6px #1616161a" });
      const body = document.createElement("div");
      body.className = "note-body";
      body.textContent = item.text || "";
      element.append(body);
    }
    return element;
  }
  // The source viewport keeps its media conditions. Only its visible crop
  // is scaled to fit inside the reference placement.
  function referenceFrame(frame, rect, scroll) {
    if (!rect?.width || !rect?.height) return { x: 0, y: 0, scale: 1, width: frame.width, height: frame.height };
    const scale = Math.min(1, frame.width / rect.width, frame.height / rect.height);
    return { scale, x: (scroll.x - rect.x) * scale, y: (scroll.y - rect.y) * scale,
      width: rect.width * scale, height: rect.height * scale };
  }
  window.OGMarks = Object.freeze({ create, drawStroke, lineWidth, ordered, referenceFrame });
})();
