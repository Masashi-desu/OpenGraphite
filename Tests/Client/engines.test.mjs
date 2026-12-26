import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const source = readFileSync(new URL("../../Client/engines.js", import.meta.url), "utf8");

function harness() {
  const controls = new Map(), calls = [], events = [], output = [], errors = [];
  const get = id => {
    if (!controls.has(id)) {
      const attributes = new Map();
      controls.set(id, {
        setAttribute: (key, value) => attributes.set(key, String(value)),
        getAttribute: key => attributes.get(key),
        querySelector: () => ({})
      });
    }
    return controls.get(id);
  };
  const metrics = new Map(), documents = new Map();
  const host = {
    async call(command, data) {
      calls.push({ command, data });
      if (command === "engine.events") return events.shift();
    }
  };
  const timers = new Set();
  const context = {
    screenID: "editor", document: { hidden: false },
    $: get, session: { revision: 4, window: "one" }, host, documentKeys: documents, metrics,
    systemVersion: "WKWebView test", clearMeasurements() { metrics.clear(); documents.clear(); },
    translate: s => s, report: error => errors.push(error.message),
    setTimeout(f, ms) { const id = { f, ms }; timers.add(id); return id; },
    clearTimeout(id) { timers.delete(id); }, guarded: f => f, locked: () => false,
    closePopup() {}, syncCanvas() {}, canvas: message => output.push(message),
    activeInstance: "a", interacting: false, focusKey: null, selectedKeys: () => [], queueMicrotask
  };
  const operations = runInNewContext(source + '\n' +
    'packs = ["webkit", "chromium"].map(engine => ({engine, installed: true}));\n' +
    '({switchEngine, readEvents, enqueueRender, scheduleMotion, updateEngineLabel, state: () => ({engine, readyEngine, generation})})', context);
  async function push(value) { events.push(value); await operations.readEvents(); }
  function tick() {
    const samples = [...timers].filter(t => t.ms === 90);
    for (const sample of samples) { timers.delete(sample); sample.f(); }
    return samples.length;
  }
  return { ...operations, push, get, calls, output, errors, metrics, documents, host, context, tick };
}

test("連続切替の後に遅れて届いた開始通知・画像・停止通知を無視する", async () => {
  // コンディション：二度切り替えてから最初の要求の結果を届ける（Given）
  const h = harness();
  await h.switchEngine("webkit");
  await h.switchEngine("chromium");
  const late = { engine: "webkit", generation: 1, instance: "a", revision: "one" };
  // 検証内容：開始前、開始後、システムに戻った後に通知を混ぜる（When）
  await h.push({ ...late, event: "started" });
  assert.equal(h.state().readyEngine, false);
  await h.push({ event: "started", engine: "chromium", generation: 2, actual: { version: "displayed", build: "1" } });
  h.documents.set("a", { revision: "one" });
  await h.push({ ...late, event: "rendered", hitTicket: 1 });
  await h.push({ ...late, event: "stopped" });
  // 期待値：後の選択だけを使用し、システムへ戻ると残留結果を破棄する（Then）
  assert.equal(h.get("chromium").getAttribute("aria-checked"), "true");
  assert.match(h.get("engine-picker").title, /displayed/);
  await h.switchEngine("system");
  await h.push({ event: "stopped", generation: 2, engine: "chromium" });
  assert.equal(h.get("system").getAttribute("aria-checked"), "true");
  assert.equal(h.documents.size + h.output.length + h.errors.length, 0);
  assert.ok(h.calls.some(call => call.command === "engine.stop"));
});

test("制御プロセスの終了後に古い測定値を消し、同じエンジンで再試行できる", async () => {
  // コンディション：起動済みのエンジンに計測結果と描画待ちが残る（Given）
  const h = harness();
  await h.switchEngine("webkit");
  const current = { engine: "webkit", generation: 1 };
  await h.push({ ...current, event: "started", actual: { version: "version", build: "2" } });
  h.metrics.set("a", { width: 100 });
  h.documents.set("a", { revision: 5 });
  h.enqueueRender({ instance: "a", generation: 1 });
  // 検証内容：プロセス終了を通知し、操作パネルも再表示する（When）
  await h.push({ ...current, event: "stopped", error: "切断" });
  h.updateEngineLabel();
  // 期待値：前の寸法を使わず、停止理由を表示し、再選択で新たに起動する（Then）
  assert.equal(h.metrics.size + h.documents.size, 0);
  assert.equal(h.get("engine-picker").getAttribute("aria-busy"), "false");
  assert.equal(h.get("webkit").getAttribute("aria-checked"), "false");
  assert.match(h.get("engine-picker").title, /切断/);
  assert.equal(h.output.at(-1).kind, "failed");
  await h.switchEngine("webkit");
  await h.push({ ...current, event: "started", generation: 2, actual: { version: "new", build: "3" } });
  assert.equal(h.get("webkit").getAttribute("aria-checked"), "true");
  assert.match(h.get("engine-picker").title, /new/);
});

test("最初の起動命令が拒否されても起動中表示を解除する", async () => {
  // コンディション：読み込み前にホストが命令の受け付けを拒否する（Given）
  const h = harness();
  h.host.call = async () => { throw Error("起動エラー"); };
  // 検証内容：失敗通知が届かない状態で起動する（When）
  await h.switchEngine("chromium");
  // 期待値：停止を直ちに表示し、代替エンジンの結果として報告しない（Then）
  assert.equal(h.get("engine-picker").getAttribute("aria-busy"), "false");
  assert.match(h.errors[0], /Chromium.*起動エラー/);
  assert.equal(h.get("system").getAttribute("aria-checked"), "false");
  assert.equal(h.output.at(-1).kind, "failed");
});


test("動画の再描画は操作中の配置の応答後だけ予約し、切替や入力を優先する", async () => {
  // コンディション：動きのあるページを表示し、タイマーを独立して進められるようにする（Given）
  const h = harness();
  const engine = { engine: "webkit", generation: 1 };
  const item = { ...engine, instance: "a", revision: "doc" };
  const renders = () => h.calls.filter(v => v.command === "engine.render").map(v => v.data);
  const reply = (moving = true) => h.push({ ...item, event: "rendered", ticket: renders().at(-1).ticket, measurement: { moving } });
  await h.switchEngine("webkit");
  await h.push({ ...engine, event: "started", actual: { version: "27" } });
  h.documents.set("a", { revision: "doc" });
  h.enqueueRender(item);
  await reply();
  assert.equal(h.tick(), 0);
  // 検証内容：連続した応答、ウィンドウの非表示、クリック、停止とエンジン変更を実行する（When）
  h.context.interacting = true;
  h.enqueueRender(item);
  assert.equal(h.tick(), 0);
  await reply();
  assert.equal(h.tick(), 1);
  assert.equal(h.tick(), 0);
  await reply();
  h.context.document.hidden = true;
  h.tick();
  h.context.document.hidden = false;
  h.scheduleMotion();
  h.enqueueRender({ ...item, action: {type:"click", x:20, y:30} });
  h.tick();
  await reply(false);
  assert.equal(h.tick(), 0);
  h.enqueueRender(item);
  await reply();
  await h.switchEngine("system");
  // 期待値：同時に一枚だけ生成し、手動入力を飛ばさず、通常表示へ戻ると停止する（Then）
  assert.equal(h.tick(), 0);
  assert.deepEqual(renders().map(v => v.action?.type || (v.watchMotion ? "motion" : "still")),
    ["still", "motion", "motion", "click", "motion"]);
});
