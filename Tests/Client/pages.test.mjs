import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import test from "node:test";
import { fileURLToPath } from "node:url";

async function startPreview(t) {
  const script = fileURLToPath(new URL("../../Scripts/pages.mjs", import.meta.url));
  const child = spawn(process.execPath, [script], { stdio: ["ignore", "pipe", "inherit"] });
  t.after(() => { child.kill(); });
  for await (const line of createInterface({ input: child.stdout })) {
    const url = line.match(/http:\/\/127\.0\.0\.1:\d+\//);
    if (url) return url[0];
  }
  assert.fail("公開サイトの URL を取得できませんでした。");
}

test("複数のローカルプレビューが別々の空きポートで公開ファイルだけを配信する", async t => {
  // コンディション：最初のサーバーが配信を続けている（Given）
  const first = await startPreview(t);
  // 検証内容：同じ原稿でもう一つのプレビューを起動する（When）
  const second = await startPreview(t);
  // 期待値：二つの URL が使え、部品が展開されて原稿と設定は公開されない（Then）
  assert.notEqual(first, second);
  const home = await (await fetch(first)).text();
  assert.match(home, /<site-header\b/);
  assert.doesNotMatch(home, /<og-instance\b/);
  assert.equal(await (await fetch(second + "index.html?lang=eng")).text(), home);
  assert.match((await fetch(second + "assets/site.css")).headers.get("content-type"), /^text\/css/);
  assert.equal((await fetch(first + "docs.html", { method: "HEAD" })).status, 200);
  assert.equal((await fetch(first + "downloads.html", { method: "POST" })).status, 405);
  assert.equal((await fetch(first + "%xx")).status, 400);
  for (const path of ["package.json", "SampleProject/OpenGraphiteSample.ogp", "_components/design-system-components.html"]) {
    assert.equal((await fetch(first + path)).status, 404, path);
  }
});

test("公開サイトの3ページからアプリ用の教材と専用資源にはアクセスできない", async t => {
  // コンディション：アプリにページと部品の教材が登録されている（Given）
  const project = new URL("../../SampleProject/OpenGraphiteSample.ogp", import.meta.url);
  const { chapters, collections } = JSON.parse(readFileSync(project, "utf8"));
  const lessons = [
    ...chapters.find(c => c.id === "tutorials").pages,
    ...collections.find(c => c.id === "tutorials").components
  ];
  // 検証内容：公開用サーバーを起動し、教材の URL を直接指定する（When）
  const url = await startPreview(t);
  const excluded = ["lessons.html", "lessons.css", "assets/lesson-layout.css",
    "assets/tutorial-sparkles.svg", "assets/print.svg",
    ...lessons.flatMap(({ path }) => [path, path.replace(/\.html$/, ".css")])];
  // 期待値：公開ページと翻訳だけを配信し、教材への直接アクセスは 404 を返す（Then）
  for (const path of excluded) assert.equal((await fetch(url + path)).status, 404, path);
  const lessonReferences = /SampleProject|OpenGraphiteSample|教材|チュートリアル|\blessons?\b|\btutorials?\b/i;
  for (const path of ["index.html", "downloads.html", "docs.html"]) {
    const response = await fetch(url + path);
    assert.equal(response.status, 200);
    const html = await response.text();
    assert.doesNotMatch(html, lessonReferences, path);
    assert.match(html, /href="\.\/assets\/scrollbars\.css"/, path);
    assert.match(html, /src="\.\/assets\/scrollbars\.js"/, path);
  }
  assert.match((await fetch(url + "assets/scrollbars.css")).headers.get("content-type"), /^text\/css/);
  assert.match((await fetch(url + "assets/scrollbars.js")).headers.get("content-type"), /^text\/javascript/);
  for (const locale of ["ja", "eng"]) {
    const messages = await (await fetch(url + "locales/" + locale + ".json")).json();
    assert.ok(messages["home.title"]);
    assert.ok(messages["docs.search"]);
    assert.doesNotMatch(JSON.stringify(messages), lessonReferences, locale);
  }
});
