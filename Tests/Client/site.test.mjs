import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const read = name => readFileSync(new URL("../../public/" + name, import.meta.url), "utf8");
const site = read("site.js");
const runtime = read("i18n.js");

async function page({ search, preview, lang = "ja", useSite = true }) {
  const script = { src: "https://example.org/site/i18n.js", dataset: {} };
  const title = {
    nodeType: 1, tagName: "TITLE", innerHTML: "fallback", childNodes: [],
    getAttribute: key => key === "data-i18n-key" ? "home.title" : null
  };
  const root = { lang, nodeType: 1, tagName: "HTML", childNodes: [title], getAttribute: () => null };
  const document = {
    documentElement: root, currentScript: script, readyState: "complete",
    querySelector: () => script, getElementById: () => null, addEventListener() {}
  };
  const requests = [];
  const context = createContext({
    window: { __OPENGRAPHITE_PREVIEW_CONTEXT__: preview, addEventListener() {} },
    document, location: { search, hash: "" }, URL, URLSearchParams, Node: { ELEMENT_NODE: 1 },
    async fetch(url) {
      requests.push(url);
      return { ok: true, json: async () => ({ "home.title": "translated" }) };
    }
  });
  if (useSite) runInContext(site, context);
  runInContext(runtime, context);
  const translations = context.window.OpenGraphiteI18n;
  await translations.ready;
  return { requests, title, root, translations };
}

test("公開サイトは英語の文書に en を指定し、翻訳資源は eng から繰り返し取得できる", async () => {
  // Given the published page with its original English URL.
  const { requests, title, root, translations } = await page({ search: "?lang=eng" });
  // When a component causes the translations to be applied again.
  await translations.apply();
  // Then the accessible language and the editable resource keep their own identities.
  assert.equal(root.lang, "en");
  assert.equal(title.innerHTML, "translated");
  assert.equal(translations.sourceFor(title).language, "eng");
  assert.deepEqual(requests, Array(2).fill("https://example.org/site/locales/eng.json"));
});

test("アプリの表示言語と一般のサイトの翻訳ファイル名を公開サイトの指定から分離する", async () => {
  // Given a preview and a separate page that uses only the standard runtime.
  const preview = { fields: { selectedLanguage: "ja" } };
  // When both pages are opened with a language parameter.
  const sample = await page({ search: "?lang=eng", preview });
  const ordinary = await page({ search: "?lang=eng", useSite: false, lang: "en" });
  // Then the editor wins in previews and a plain en document loads en.json.
  assert.equal(sample.root.lang, "ja");
  assert.deepEqual(sample.requests, ["https://example.org/site/locales/ja.json"]);
  assert.deepEqual(ordinary.requests, ["https://example.org/site/locales/en.json"]);
});
