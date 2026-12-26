#!/usr/bin/env node
// Optional frame benchmark. Playwright supplies a visible-to-the-engine
// rendering surface without opening a window. Replay the captured pixels
// and layout in the compiled canvas, so this measures panning, not IPC.
"use strict";
const { readFileSync, writeFileSync } = require("node:fs");
const { resolve, join } = require("node:path");
const { pathToFileURL } = require("node:url");
const assert = require("node:assert/strict");
const { webkit, chromium } = require("playwright-core");

async function measure(page, { views, frames, marks, guides }, mode) {
  return page.evaluate(async ({ views, frames, marks, guides, mode }) => {
    const world = document.getElementById("world"), space = document.getElementById("space");
    const flow = document.getElementById("flow");
    if (document.hidden) throw Error("The surface does not deliver visible animation frames");
    const send = data => window.OGHost.receive({ event: "panel", data });
    const active = views[0].instance;
    send({ kind: "model", ready: true, window: "bench", group: "tutorials", active, views,
      engine: "replay", generation: 1, revision: 0, root: "public", mode, marks, guides, reset: true,
      ruler: true, showGuides: true, grid: false, tool: "pointer", selection: [{ id: "tutobjframedemo" }] });
    send({ kind: "zoom", value: "fit" });
    for (const [index, frame] of frames.entries()) {
      const { card, instance } = views[index];
      send({ kind: "input", instance, input: { card, revision: frame.measurement.revision }, revision: 0, generation: 1 });
      send({ ...frame, kind: "image", actual: { engine: "replay" }, instance, generation: 1, revision: frame.measurement.revision });
    }
    const images = [...document.querySelectorAll(".sheet img")];
    await Promise.all(images.map(img => img.decode()));
    const raf = () => new Promise(requestAnimationFrame);
    await raf();
    if (images.length !== views.length || !document.querySelector(".outline") ||
        Number(flow.dataset.links) !== (mode === "flow" ? views.length - 1 : 0)) {
      throw Error("Unexpected pages, selection or links");
    }
    const arrow = flow.querySelector("circle");
    if (arrow && Math.abs(arrow.getBoundingClientRect().width - 8) > 0.25) throw Error("Flow endpoint size changed");
    const intervals = [], dispatch = [];
    let stamp = await raf();
    for (let i = 0; i < 100; ++i) {
      const before = world.getBoundingClientRect().left;
      const start = performance.now();
      space.dispatchEvent(new WheelEvent("wheel", { deltaX: i % 20 < 10 ? 2 : -2, bubbles: true, cancelable: true }));
      const time = await raf();
      if (world.getBoundingClientRect().left === before) throw Error("Frame did not contain the pan");
      if (i >= 10) {
        intervals.push(time - stamp);
        dispatch.push(performance.now() - start);
      }
      stamp = time;
    }
    if (arrow && arrow !== flow.querySelector("circle")) throw Error("Panning recreated the connectors");
    return { pages: views.length, mode, intervals, dispatch };
  }, { views, frames, marks, guides, mode });
}

function load(captures, source, count) {
  const pages = source.pages.slice(0, count);
  const views = pages.map(({ internalID, canvas, path }) => ({
    instance: internalID, card: internalID, path, label: path, width: canvas.width, height: canvas.height, frame: canvas
  }));
  const frames = pages.map(({ id, internalID }, i) => {
    const path = join(captures, "system", id + "-1180");
    const { measurement } = JSON.parse(readFileSync(path + ".json"));
    assert.equal(internalID, measurement.card);
    measurement.links = i ? [{ path: pages[0].path, rect: { x: 55, y: 85, width: 100, height: 25 } }] : [];
    return { measurement, image: readFileSync(path + ".png", "base64") };
  });
  return { frames, views, marks: count < 10 ? [] : source.annotations || [], guides: count < 10 ? [] : source.guides || [] };
}

function percentile(array, fraction) {
  return Number([...array].sort((a, b) => a - b)[Math.ceil(fraction * array.length) - 1].toFixed(2));
}

async function main() {
  const [, , client, captures, engine, executablePath] = process.argv;
  assert(client && captures && ["webkit", "chromium"].includes(engine),
    "Usage: benchmark_frames.cjs Client captures (webkit|chromium) [executable]");
  const project = JSON.parse(readFileSync(resolve(__dirname, "../SampleProject/OpenGraphiteSample.ogp")));
  const chapter = project.chapters.find(c => c.id === "tutorials");
  const type = engine === "webkit" ? webkit : chromium;
  const browser = await type.launch({ headless: true, executablePath,
    ...(engine === "chromium" && { chromiumSandbox: true, channel: "chromium" }) });
  const records = [];
  try {
    const context = await browser.newContext({ viewport: { width: 1200, height: 800 }, deviceScaleFactor: 2 });
    const page = await context.newPage();
    const problems = [];
    page.on("pageerror", e => problems.push(e.message));
    await page.addInitScript(() => {
      window.chrome = window.chrome || {};
      window.chrome.webview = { postMessage() {}, addEventListener() {} };
    });
    await page.goto(pathToFileURL(resolve(client, "canvas.html")).href);
    for (const count of [1, 2, 10]) {
      const input = load(captures, chapter, count);
      for (const mode of ["normal", "flow"]) {
        const row = await measure(page, input, mode);
        assert.deepEqual(problems, []);
        row.medianMs = percentile(row.intervals, .5);
        row.p95Ms = percentile(row.intervals, .95);
        records.push(row);
        console.log(engine, browser.version(), count, mode, row.medianMs, row.p95Ms);
      }
    }
    const report = { engine, version: browser.version(), capturedWith: "system", records };
    writeFileSync(join(captures, "..", "frames-" + engine + ".json"), JSON.stringify(report, null, 2) + "\n");
  } finally { await browser.close(); }
}
main().catch(e => { console.error(e); process.exitCode = 1; });
