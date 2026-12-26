// Tests exercise the same sources that are bundled for WKWebView and WebView2.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const source = ["bridge", "marks", "geometry"].map(name =>
  readFileSync(new URL("../../Client/" + name + ".js", import.meta.url), "utf8")).join("\n");
const geometry = runInNewContext("const window = globalThis;\n" + source +
  "\n({cropRect, focusPose, resizeFrame, moveFrame, transformedValues, lassoSelect, union, ...OGMarks})");
const local = object => JSON.parse(JSON.stringify(object));
const rect = (x, y, width, height) => ({ x, y, width, height });
const delta = (x, y) => ({ x, y });
const page = rect(0, 0, 480, 320), box = rect(50, 20, 120, 90);
const resize = (handle, x, y) => local(geometry.resizeFrame(box, handle, delta(x, y), Math.round, 8, page));

test("辺と四隅は反対側の辺を固定し、ページ境界と最小寸法を守る", () => {
  assert.deepEqual(resize("w", -12, 20), rect(38, 20, 132, 90));
  assert.deepEqual(resize("nw", -60, -60), rect(0, 0, 170, 110));
  assert.deepEqual(resize("n", 35, 200), rect(50, 102, 120, 8));
  assert.deepEqual(resize("ne", 500, 9), rect(50, 29, 430, 81));
  assert.deepEqual(resize("e", 12.7, 30), rect(50, 20, 133, 90));
  assert.deepEqual(resize("se", 999, 999), rect(50, 20, 430, 300));
  assert.deepEqual(resize("s", 23, -200), rect(50, 20, 120, 8));
  assert.deepEqual(resize("sw", 18, 5), rect(68, 20, 102, 95));
  assert.deepEqual(local(geometry.moveFrame(box, delta(-100, 500), Math.round, page)), rect(0, 230, 120, 90));
});
test("複数選択では個別の CSS の位置、寸法、アンカー、余白を考慮する", () => {
  const items = [
    { key: { horizontal: "left", vertical: "top" }, styles: { left: "10px", top: "20px" },
      width: 30, height: 16, rect: rect(10, 20, 40, 20), movable: true },
    { key: { horizontal: "right", vertical: "bottom" }, styles: { right: "350px", bottom: "240px" },
      width: 40, height: 20, rect: rect(90, 60, 40, 20), movable: true }
  ];
  const layout = { items, limits: page, bounds: geometry.union(items.map(item => item.rect)) };
  const values = (handle, x, y) => local(geometry.transformedValues(layout, handle, delta(x, y), Math.round)).map(e => e.values);
  assert.deepEqual(values("se", 120, 60), [
    { width: "70px", height: "36px" }, { width: "80px", height: "40px", right: "230px", bottom: "180px" }
  ]);
  assert.deepEqual(values("", -20, 0), [{ left: "0px" }, { right: "360px" }]);
  assert.deepEqual(values("n", 0, -12), [{ top: "8px", height: "20px" }, { height: "24px" }]);
});
test("参照の寸法は縦横比とスクロールを考慮し、原寸を超えない", () => {
  assert.deepEqual(local(geometry.referenceFrame(rect(0, 0, 60, 80), box, delta(16, 14))),
    { scale: .5, x: -17, y: -3, width: 60, height: 45 });
  assert.deepEqual(local(geometry.referenceFrame(rect(0, 0, 240, 180), box, delta(0, 0))),
    { scale: 1, x: -50, y: -20, width: 120, height: 90 });
  assert.equal(geometry.referenceFrame(rect(0, 0, 300, 18), box, delta(0, 0)).scale, .2);
});

const square = (x, y, n) => [delta(x, y), delta(x+n, y), delta(x+n, y+n), delta(x, y+n)];
const note = { kind: "stickyNote", frame: rect(10, 10, 100, 100) };
const pen = points => ({kind: "ink", frame: rect(2, 2, 200, 200), strokes: [{ lineWidth: 8, points }]});
const ink = pen([{x: 0, y: 0, pressure: 0}, {x: 200, y: 0, pressure: 1}]);
test("なげわは付箋の境界、内部、囲み、自己交差の領域を扱う", () => {
  for (const p of [square(9, 9, 3), square(15, 25, 5), square(-8, -8, 125),
    [delta(0, 0), delta(140, 140), delta(0, 140), delta(140, 0)]]) {
    assert.equal(geometry.lassoSelect(p, [note])[0], note);
  }
  assert.equal(geometry.lassoSelect([delta(0, 0), delta(50, 50), delta(80, 80)], [note]).length, 0);
});
test("なげわは筆圧を平均した線幅、単一点、線分の交差だけを拾う", () => {
  assert.equal(geometry.lassoSelect(square(99, 1, 3), [ink]).length, 1);
  assert.equal(geometry.lassoSelect(square(99, 5.6, 2), [ink]).length, 1);
  assert.equal(geometry.lassoSelect(square(99, 5.8, 2), [ink]).length, 0);
  assert.equal(geometry.lassoSelect(square(50, 45, 3), [ink]).length, 0);
  const point = pen([delta(48, 48)]);
  const result = geometry.lassoSelect(square(49, 49, 3), [note, point, ink]);
  assert.deepEqual(local(result), [note, point]);
});

test("Focus は交差する矩形だけを使い、小さい軸を中央に保つ", () => {
  assert.deepEqual(local(geometry.cropRect(page, rect(-12, 50, 100, 300))), rect(0, 50, 88, 270));
  for (const invalid of [rect(480, 10, 10, 10), rect(1, 1, NaN, 1), rect(1, 2, 2, 0)])
    assert.equal(geometry.cropRect(page, invalid), undefined);
  for (const [x, y, zoom, expected] of [
    [999, -999, 1.5, { x: -75, y: -35, zoom: 1.5 }],
    [999, -999, 1, { x: -20, y: 0, zoom: 1 }],
    [-999, 999, 2, { x: -160, y: -40, zoom: 2 }],
    [999, 999, 4, { x: -200, y: -80, zoom: 4 }],
    [-999, -999, 4, { x: -500, y: -310, zoom: 4 }]
  ]) assert.deepEqual(local(geometry.focusPose({ x, y, zoom }, box, 180, 130)), expected);
});

test("キャンバスと撮影は手書きの上に付箋を描き、同種の重なり順と原稿を保つ", () => {
  const marks = ["stickyNote", "ink", "ink", "stickyNote"].map((kind, id) => ({ kind, id }));
  const ids = array => Array.from(array, item => item.id);
  assert.deepEqual(ids(geometry.ordered(marks)), [1, 2, 0, 3]);
  assert.deepEqual(ids(marks), [0, 1, 2, 3]);
});
