"use strict";
// Invoked only with a verified Playwright driver. JSON lines travel exclusively
// over our inherited pipes. Project code never receives the driver connection.
const { createInterface } = require("node:readline");
const { join } = require("node:path");
const [driver, engine, executablePath, revision] = process.argv.slice(1);
const playwright = require(join(driver, "package"));
const driverVersion = require(join(driver, "package", "package.json")).version;
const pages = new Map();
let browser;

const respond = message => process.stdout.write(JSON.stringify(message) + "\n");
const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, Number(n) || 0));
const pixelLimit = 64 * 1024 * 1024;
const describeError = error => String(error.message)
  .replace(/http:\/\/127\.0\.0\.1:\d+\/[a-f0-9]{32}\/[a-f0-9]{64}\//g, "").slice(0, 2048);

async function start() {
  const options = { executablePath, headless: true, timeout: 18000 };
  if (engine === "chromium") {
    Object.assign(options, { channel: "chromium", chromiumSandbox: true });
  }
  browser = await playwright[engine].launch(options);
  browser.once("disconnected", () => { if (browser) process.exit(3); });
  return { engine: browser.browserType().name(), version: browser.version(), driver: driverVersion, build: revision };
}

async function pageFor(request) {
  const { url, width, height, scale, instance, theme, language } = request;
  const key = instance || request.card;
  const parsed = new URL(url);
  const prefix = parsed.origin + parsed.pathname.split("/").slice(0, 3).join("/") + "/";
  if (parsed.protocol !== "http:" || parsed.hostname !== "127.0.0.1" ||
      !/^\/[a-f0-9]{32}\/[a-f0-9]{64}\//.test(parsed.pathname)) throw Error("無効なプレビュー URL です。");
  if (width < 1 || height < 1 || width > 32767 || height > 32767 ||
      scale < 0.5 || scale > 4 || width * height * scale * scale > pixelLimit) {
    throw Error("プレビューのピクセル数が上限を超えています。");
  }
  let entry = pages.get(key);
  if (entry) {
    pages.delete(key);
    if (entry.url === url && !entry.page.isClosed() && !entry.crashed) {
      pages.set(key, entry);
      return entry;
    }
    await entry.context.close();
  }
  if (pages.size >= 3) {
    const [oldest, unused] = pages.entries().next().value;
    pages.delete(oldest);
    await unused.context.close();
  }
  const context = await browser.newContext({
    viewport: { width, height }, deviceScaleFactor: scale, serviceWorkers: "block",
    acceptDownloads: false, permissions: [], locale: language || undefined,
    colorScheme: theme === "dark" ? "dark" : theme === "light" ? "light" : "no-preference",
  });
  try {
    await context.route("**/*", route => {
      const r = route.request();
      const target = r.url();
      if (request.webFonts && r.resourceType() === "font" && r.method() === "GET" &&
          /^https:\/\/fonts\.gstatic\.com\/s\/[a-zA-Z0-9_-]+\/v\d+\/[a-zA-Z0-9_-]+\.woff2$/.test(target)) return route.continue();
      const ok = target.startsWith(prefix) && ["GET", "HEAD"].includes(r.method()) &&
        (!r.isNavigationRequest() || target.split("#")[0] === url);
      return ok ? route.continue() : route.abort();
    });
    await context.routeWebSocket(/.*/, socket => socket.close());
    const page = await context.newPage();
    page.setDefaultTimeout(6000);
    const diagnostics = new Set();
    const warn = msg => { if (diagnostics.size < 12) diagnostics.add(String(msg).slice(0, 240)); };
    entry = { url, page, context, diagnostics, crashed: false };
    page.on("crash", () => { entry.crashed = true; });
    page.on("popup", popup => { void popup.close().catch(() => {}); });
    page.on("dialog", dialog => { void dialog.dismiss().catch(() => {}); });
    page.on("pageerror", error => warn(error.message));
    page.on("response", r => { if (r.status() >= 400) warn(r.status() + " " + r.url().replace(prefix, "")); });
    page.on("requestfailed", r => warn(r.failure()?.errorText + " " + r.url().replace(prefix, "")));
    const response = await page.goto(url, { waitUntil: "domcontentloaded", timeout: 12000 });
    if (!response?.ok()) throw Error("プレビューの文書が更新されました。");
    await page.waitForFunction(() => window.OGMeasure?.ready === true);
    if (request.initialScroll && !request.scroll) {
      await page.evaluate(p => window.OGMeasure.restoreScroll(p), request.initialScroll);
    }
    pages.set(key, entry);
    return entry;
  } catch (error) {
    await context.close();
    throw error;
  }
}

async function render(request) {
  const entry = await pageFor(request);
  try {
    return await draw(request, entry);
  } finally {
    // An overview needs pixels and geometry for neighbouring cards, but no
    // resident browser tab per card. Never evict the active interactive page.
    if (request.transient) {
      pages.delete(request.instance || request.card);
      await entry.context.close();
    }
  }
}

async function draw(request, { page, diagnostics }) {
  const { width, height, action, selection = [], scroll, fullPage, scale } = request;
  if (request.focus !== undefined && !request.target) await page.evaluate(key => window.OGMeasure.focus(key), request.focus);
  if (scroll) await page.evaluate(p => window.OGMeasure.restoreScroll(p), scroll);
  if (action) {
    const x = clamp(action.x, 0, width - 1), y = clamp(action.y, 0, height - 1);
    switch (action.type) {
      case "hover": await page.mouse.move(x, y); break;
      case "click": await page.mouse.click(x, y); break;
      case "wheel":
        await page.mouse.move(x, y);
        await page.mouse.wheel(clamp(action.dx, -4000, 4000), clamp(action.dy, -4000, 4000));
        break;
      case "type": await page.keyboard.insertText(String(action.text).slice(0, 8192)); break;
      case "key":
        if (["Tab", "Enter", "Escape", "Backspace", "Delete", "ArrowUp", "ArrowDown", "ArrowRight", "ArrowLeft", "Space"].includes(action.key))
          await page.keyboard.press(action.key);
        break;
      case "hit":
        return { hitTicket: action.ticket, hit: await page.evaluate(([x, y]) => window.OGMeasure.hit(x, y), [x, y]) };
    }
  }
  const measurement = await page.evaluate(async ({ keys, watchMotion }) => {
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    return window.OGMeasure.snapshot(keys, watchMotion);
  }, { keys: selection, watchMotion: !!request.watchMotion });
  if (measurement.revision !== request.revision) throw Error("描画結果の文書が一致しません。");
  const result = { measurement, diagnostics: [...diagnostics] };
  if (!request.measureOnly) {
    if (fullPage && (measurement.size.width * measurement.size.height * scale * scale > pixelLimit ||
        Math.max(measurement.size.width, measurement.size.height) * scale > 32767)) {
      throw Error("ページ全体のピクセル数が上限を超えています。");
    }
    result.overview = !!request.overview && scale > 1 && !fullPage;
    const png = await page.screenshot({ type: "png", fullPage: !!fullPage,
      scale: result.overview ? "css" : "device", timeout: 8000 });
    result.image = png.toString("base64");
  }
  return result;
}

async function close() {
  const closing = browser;
  browser = null;
  await closing?.close();
}
async function main() {
  const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
  for await (const line of input) {
    try {
      const request = JSON.parse(line);
      if (request.op === "stop") break;
      const data = request.op === "start" ? await start() : await render(request);
      respond({ ok: true, data });
    } catch (error) {
      respond({ ok: false, error: describeError(error) });
    }
  }
  await close();
}
process.on("SIGTERM", () => { void close().finally(() => process.exit(0)); });
main().catch(error => { respond({ ok: false, error: String(error.message) }); process.exitCode = 1; });
