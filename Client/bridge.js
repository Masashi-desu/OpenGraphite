// Bundled into the two signed top-level documents, never the page being edited.
const host = (() => {
  const mac = window.webkit?.messageHandlers?.openGraphite;
  const win = window.chrome?.webview;
  const pending = new Map();
  const messages = [];
  let sequence = 0, listener;

  function receive(packet) {
    if (typeof packet === "string") packet = JSON.parse(packet);
    if (packet.event) {
      if (listener) listener(packet.event, packet.data);
      else messages.push(packet);
      return;
    }
    const task = pending.get(packet.id);
    if (!task) return;
    pending.delete(packet.id);
    const result = packet.reply;
    if (result?.ok) task.resolve(result.data);
    else task.reject(Object.assign(new Error(result?.error || "処理を完了できません。"), { result: result?.result }));
  }
  function send(request, id = 0) {
    if (!mac && !win) throw Error("OpenGraphite のホストに接続できません。");
    (mac || win).postMessage(JSON.stringify({ id, request }));
  }
  function call(op, data = {}) {
    return new Promise((resolve, reject) => {
      const id = ++sequence;
      pending.set(id, { resolve, reject });
      try { send({ ...data, op }, id); } catch (error) { pending.delete(id); reject(error); }
    });
  }
  function start(handler) {
    listener = handler;
    for (const message of messages.splice(0)) receive(message);
  }
  win?.addEventListener("message", event => receive(event.data));
  Object.defineProperty(window, "OGHost", { value: Object.freeze({ receive }) });
  return Object.freeze({ call, send, start });
})();
const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));
const finite = (n, fallback = 0) => Number.isFinite(n) ? n : fallback;
function element(tag, attrs = {}, text) {
  const item = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs)) {
    if (value !== undefined && value !== null) item.setAttribute(name, value);
  }
  if (text !== undefined) item.textContent = String(text);
  return item;
}
const px = n => finite(n) + "px";
const nextFrame = () => new Promise(resolve => requestAnimationFrame(resolve));
const fieldTarget = node => !!node?.closest?.("input, textarea, select, [contenteditable=true]");
function keyInfo(event) {
  return { shift: event.shiftKey, command: event.metaKey || event.ctrlKey, alt: event.altKey };
}
function debounce(callback, delay) {
  let timer;
  return (...args) => { clearTimeout(timer); timer = setTimeout(() => callback(...args), delay); };
}
