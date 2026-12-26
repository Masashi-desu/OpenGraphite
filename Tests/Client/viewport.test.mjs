import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const script = readFileSync(new URL("../../Client/viewport.js", import.meta.url), "utf8");

// Keep the actual canvas transforms so both axes, including rotated text,
// are asserted in physical pixels independently of the drawing code.
function ruler({ x, y, zoom }, scale) {
  const labels = [], stack = [];
  let matrix;
  const ctx = {
    setTransform(...values) { matrix = values; },
    transform(a, b, c, d, e, f) {
      const [A, B, C, D, E, F] = matrix;
      matrix = [A*a+C*b, B*a+D*b, A*c+C*d, B*c+D*d, A*e+C*f+E, B*e+D*f+F];
    },
    save() { stack.push(matrix); },
    restore() { matrix = stack.pop(); },
    clearRect() {}, fillRect() {},
    fillText(value, left, top) {
      const [a, b, c, d, e, f] = matrix;
      labels.push({ value: Number(value), x: a*left+c*top+e, y: b*left+d*top+f });
    }
  };
  const canvas = { style: {}, getContext: () => ctx };
  const environment = {
    document: { getElementById: () => canvas },
    window: { addEventListener() {} },
    devicePixelRatio: scale, innerWidth: 879, innerHeight: 721,
    getComputedStyle: () => ({ getPropertyValue() {} }),
    px: value => value + "px", initial: { x, y, zoom }
  };
  runInNewContext(script + "\nmodel = {ruler: true}; pose = initial; paintAids()", environment);
  assert.equal(stack.length, 0);
  assert.equal(canvas.width, Math.round(environment.innerWidth * scale));
  assert.equal(canvas.height, Math.round(environment.innerHeight * scale));
  return labels;
}

test("左右・上下へ移動しても両軸の数値が大目盛りを指す", () => {
  for (const scale of [1, 1.25, 1.5, 2]) {
    for (const zoom of [0.015, 0.625, 1, 2, 12]) {
      const pose = { x: 302.6, y: 178.2, zoom };
      const labels = ruler(pose, scale);
      const top = labels.filter(l => l.y < 21 * scale), left = labels.filter(l => l.x < 21 * scale);
      assert.ok(top.length > 3 && left.length > 3);
      for (const l of top) assert.equal(l.x, scale * Math.round(pose.x + zoom*l.value));
      for (const l of left) assert.equal(l.y, scale * Math.round(pose.y + zoom*l.value));
    }
  }
});
