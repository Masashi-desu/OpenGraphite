import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const script = readFileSync(new URL("../../public/assets/scrollbars.js", import.meta.url), "utf8");

// Keep native scroll dimensions independent of the overlay's geometry.
function fixture() {
  const bars = new Set();
  function box(width, height, contentWidth, contentHeight) {
    return Object.assign(new EventTarget(), {
      clientWidth: width, clientHeight: height, scrollWidth: contentWidth, scrollHeight: contentHeight,
      clientLeft: 0, clientTop: 0, scrollTop: 0, scrollLeft: 0,
      style: { removeProperty() { delete this.scrollbarWidth; } },
      getBoundingClientRect: () => ({ left: 20, top: 40 }),
      closest: () => null, matches: () => false
    });
  }
  const root = box(800, 600, 800, 1200);
  const code = box(500, 80, 1000, 80);
  const menu = box(240, 200, 240, 800);
  const contrast = new EventTarget();
  const document = Object.assign(new EventTarget(), {
    scrollingElement: root,
    body: { append(bar) { bars.add(bar); bar.parentNode = this; bar.isConnected = true; } },
    fonts: { ready: Promise.resolve() },
    getElementById: () => null,
    querySelectorAll: selector => selector.includes("pre") ? [menu, code] : [],
    createElement: () => Object.assign(new EventTarget(), {
      style: {}, classList: Object.assign(new Set(), { remove: Set.prototype.delete }),
      setAttribute() {}, setPointerCapture() {},
      remove() { bars.delete(this); this.parentNode = null; this.isConnected = false; }
    })
  });
  class ResizeObserver { observe() {} disconnect() {} }
  const window = Object.assign(new EventTarget(), { ResizeObserver, PointerEvent: Event });
  runInNewContext(script, {
    document, window, ResizeObserver, scrollX: 0, scrollY: 0,
    CSS: { supports: () => true }, getComputedStyle: () => ({ getPropertyValue: () => "4px" }),
    matchMedia: () => contrast
  });
  document.dispatchEvent(new Event("DOMContentLoaded"));
  return { window, document, root, code, menu, bars, contrast };
}

test("ページと領域の縦横に必要なつまみだけを表示し、強制カラーでは標準表示に戻す", () => {
  // Given a long page, a narrow code sample and a menu with more items than fit.
  const { window, bars, root, code, menu, contrast } = fixture();
  assert.equal(bars.size, 3);
  assert.equal([...bars].filter(t => t.className.includes("horizontal")).length, 1);
  // When the code fits and the results have been filtered down to a few rows.
  code.scrollWidth = code.clientWidth;
  menu.scrollHeight = menu.clientHeight;
  window.dispatchEvent(new Event("resize"));
  // Then the viewport thumb remains until the system takes over.
  assert.equal(bars.size, 1);
  assert.equal(root.style.scrollbarWidth, "none");
  contrast.matches = true;
  contrast.dispatchEvent(new Event("change"));
  assert.equal(bars.size, 0);
  for (const surface of [root, menu, code]) assert.equal(surface.style.scrollbarWidth, undefined);
});

test("つまみのドラッグとホイールが対象の領域だけを動かし、拡大操作は奪わない", () => {
  // Given one overlay for each nested scroll direction.
  const { bars, root, menu, code } = fixture();
  const horizontal = [...bars].find(bar => bar.className.includes("horizontal"));
  const vertical = [...bars].find(bar => bar.className.includes("vertical") && !bar.classList.has("viewport"));
  // When dragging across half the horizontal travel and wheeling over the menu grip.
  const travel = code.clientWidth - 2 * (parseFloat(horizontal.style.left) - 20) - parseFloat(horizontal.style.width);
  horizontal.dispatchEvent(Object.assign(new Event("pointerdown"), { button: 0, isPrimary: true, pointerId: 1, clientX: 24 }));
  horizontal.dispatchEvent(Object.assign(new Event("pointermove"), { pointerId: 1, clientX: 24 + travel / 2 }));
  horizontal.dispatchEvent(new Event("lostpointercapture"));
  horizontal.dispatchEvent(Object.assign(new Event("pointermove"), { pointerId: 1, clientX: 24 }));
  const wheel = ctrlKey => Object.assign(new Event("wheel", { cancelable: true }), { deltaY: 120, ctrlKey });
  const scroll = wheel(false), zoom = wheel(true);
  vertical.dispatchEvent(scroll);
  vertical.dispatchEvent(zoom);
  // Then the code is halfway across, the menu handled one wheel event and the page stayed put.
  assert.equal(code.scrollLeft, 250);
  assert.ok(!horizontal.classList.has("dragging"));
  assert.equal(menu.scrollTop, 120);
  assert.equal(root.scrollTop, 0);
  assert.ok(scroll.defaultPrevented);
  assert.ok(!zoom.defaultPrevented);
});

test("折りたたみ欄の中身に寸法が残る場合も、閉じている間はつまみを出さない", () => {
  // Given a code block that still reports its full size in a closed disclosure.
  const { document, code, bars } = fixture();
  const visible = () => [...bars].some(bar => bar.className.includes("horizontal"));
  code.closest = selector => selector.startsWith("details") ? {} : null;
  // When the disclosure closes without a resize notification.
  document.dispatchEvent(new Event("toggle"));
  // Then only opening it again restores the horizontal scrollbar.
  assert.equal(visible(), false);
  code.closest = () => null;
  document.dispatchEvent(new Event("toggle"));
  assert.equal(visible(), true);
});
