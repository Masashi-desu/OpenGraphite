// All point/size operations use CSS pixels. Callers convert pointer deltas once,
// at the boundary between the viewport and the page.
const contains = (frame, p) => frame && p.x >= frame.x && p.x <= frame.x + frame.width && p.y >= frame.y && p.y <= frame.y + frame.height;
function union(rectangles) {
  if (!rectangles.length) return { x: 0, y: 0, width: 640, height: 480 };
  const left = Math.min(...rectangles.map(r => r.x)), top = Math.min(...rectangles.map(r => r.y));
  const right = Math.max(...rectangles.map(r => r.x + r.width)), bottom = Math.max(...rectangles.map(r => r.y + r.height));
  return { x: left, y: top, width: Math.max(1, right - left), height: Math.max(1, bottom - top) };
}
function cropRect(outer, inner) {
  const x = Math.max(outer.x, inner.x), y = Math.max(outer.y, inner.y);
  const width = Math.min(outer.x + outer.width, inner.x + inner.width) - x;
  const height = Math.min(outer.y + outer.height, inner.y + inner.height) - y;
  if (width > 0 && height > 0 && [x, y, width, height].every(Number.isFinite)) return { x, y, width, height };
}
// A focused document scrolls only on axes where it exceeds the viewport.
function focusPose(pose, frame, width, height) {
  const next = { ...pose };
  const align = (offset, start, size, viewport) => {
    const origin = -start * pose.zoom, extra = viewport - size * pose.zoom;
    return extra >= 0 ? origin + extra / 2 : clamp(offset, origin + extra, origin);
  };
  next.x = align(pose.x, frame.x, frame.width, width);
  next.y = align(pose.y, frame.y, frame.height, height);
  return next;
}
const directions = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
function resizeFrame(frame, handle, delta, quantize, minimum, limits) {
  const next = { ...frame };
  for (const [axis, size, near, far] of [["x", "width", "w", "e"], ["y", "height", "n", "s"]]) {
    const start = frame[axis], end = start + frame[size], offset = delta[axis];
    const lower = Math.min(start, limits?.[axis] ?? -1e6);
    const upper = Math.max(end, limits ? limits[axis] + limits[size] : start + 32767);
    if (handle.includes(near)) {
      next[axis] = clamp(quantize(start + offset), Math.max(lower, end - 32767), end - Math.min(minimum, frame[size]));
      next[size] = end - next[axis];
    } else if (handle.includes(far)) {
      next[size] = clamp(quantize(frame[size] + offset), Math.min(minimum, frame[size]), Math.min(32767, upper - start));
    }
  }
  return next;
}
function moveFrame(frame, delta, quantize, limits) {
  const next = { ...frame };
  for (const [axis, size] of [["x", "width"], ["y", "height"]]) {
    next[axis] = quantize(frame[axis] + delta[axis]);
    if (limits) next[axis] = clamp(next[axis], Math.min(frame[axis], limits[axis]),
      Math.max(frame[axis], limits[axis] + limits[size] - frame[size]));
  }
  return next;
}
function layoutSelection(sheet) {
  if (!sheet?.port || model.engine !== "system" || model.interacting || model.tool !== "pointer" ||
      !model.selection.length || sheet !== activeSheet()) return;
  const items = [];
  for (const key of model.selection) {
    const node = nodeFor(sheet, key);
    if (!key.layout || !node?.styles || !node.rect.width || !node.rect.height) return;
    const { styles, rect, path } = node;
    if (styles.transform !== "none" || styles.display === "contents" || styles.display === "inline") return;
    const movable = key.draggable && ["absolute", "fixed"].includes(styles.position) &&
      [styles[key.horizontal], styles[key.vertical]].every(value => /^-?[\d.]+px$/.test(value));
    if (items.some(other => path.startsWith(other.path + " > ") || other.path.startsWith(path + " > "))) return;
    const width = parseFloat(styles.width), height = parseFloat(styles.height);
    if (!Number.isFinite(width) || !Number.isFinite(height)) return;
    items.push({ key, rect, path, styles, width, height, movable });
  }
  const movable = items.every(item => item.movable);
  if (items.length > 1 && !movable) return;
  const bounds = union(items.map(item => item.rect));
  return { items, bounds, limits: { x: 0, y: 0, ...sheet.measurement.size }, movable };
}
function transformedValues(layout, handle, delta, quantize) {
  const { items, bounds, limits } = layout;
  const target = handle ? resizeFrame(bounds, handle, delta, quantize, 4, limits) :
    moveFrame(bounds, delta, quantize, limits);
  const css = n => px(Number(n.toFixed(3)));
  return items.map(({ key, styles, rect, width, height, movable }) => {
    const values = {};
    for (const [axis, size, base, from] of [["x", "width", width, key.horizontal], ["y", "height", height, key.vertical]]) {
      const factor = target[size] / bounds[size];
      const length = rect[size] * factor;
      const position = target[axis] + (rect[axis] - bounds[axis]) * factor;
      // Computed width/height may be content-box. Preserve the padding
      // and border contribution when mapping a new measured border box.
      if (Math.abs(length - rect[size]) > 0.001) values[size] = css(Math.max(1, base + length - rect[size]));
      if (movable) {
        const change = from === "right" || from === "bottom" ?
          rect[axis] + rect[size] - position - length : position - rect[axis];
        if (Math.abs(change) > 0.001) values[from] = css(parseFloat(styles[from]) + change);
      }
    }
    return { key, values };
  });
}

function insidePolygon(p, vertices) {
  let inside = false;
  for (let i = 0, j = vertices.length - 1; i < vertices.length; j = i++) {
    const a = vertices[i], b = vertices[j];
    if ((a.y > p.y) !== (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) inside = !inside;
  }
  return inside;
}
const turn = (a, b, p) => (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
function distanceSquared(a, b, p) {
  const x = b.x - a.x, y = b.y - a.y;
  const t = clamp(((p.x - a.x) * x + (p.y - a.y) * y) / (x * x + y * y || 1), 0, 1);
  return (p.x - a.x - t * x) ** 2 + (p.y - a.y - t * y) ** 2;
}
function segmentsNear(a, b, c, d, radius) {
  if (turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0) return true;
  const limit = radius * radius;
  return distanceSquared(a, b, c) <= limit || distanceSquared(a, b, d) <= limit ||
    distanceSquared(c, d, a) <= limit || distanceSquared(c, d, b) <= limit;
}
function lassoSelect(path, marks) {
  const second = path.find(p => p.x !== path[0].x || p.y !== path[0].y);
  if (path.length < 3 || !second || !path.some(p => Math.abs(turn(path[0], second, p)) > 1e-6)) return [];
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const p of path) {
    left = Math.min(left, p.x); right = Math.max(right, p.x);
    top = Math.min(top, p.y); bottom = Math.max(bottom, p.y);
  }
  const hits = (a, b, radius = 0) => {
    if (Math.max(a.x, b.x) + radius < left || Math.min(a.x, b.x) - radius > right ||
        Math.max(a.y, b.y) + radius < top || Math.min(a.y, b.y) - radius > bottom) return false;
    return insidePolygon(a, path) || insidePolygon(b, path) ||
      path.some((p, index) => segmentsNear(a, b, p, path[(index + 1) % path.length], radius));
  };
  return marks.filter(item => {
    const { x, y, width, height } = item.frame;
    if (item.kind === "ink") {
      const point = p => ({ x: x + p.x, y: y + p.y });
      return item.strokes.some(stroke => stroke.points.some((b, index) => {
        const a = stroke.points[Math.max(0, index - 1)];
        if (!index && stroke.points.length > 1) return false;
        return hits(point(a), point(b), OGMarks.lineWidth(stroke, a, b) / 2);
      }));
    }
    const corners = [{ x, y }, { x: x + width, y }, { x: x + width, y: y + height }, { x, y: y + height }];
    return contains(item.frame, path[0]) || corners.some((p, index) => hits(p, corners[(index + 1) % 4]));
  });
}
