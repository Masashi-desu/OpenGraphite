// Choose the website language before i18n.js reads it. A project's own
// language binding and screenshot overrides remain authoritative in previews.
(() => {
  const root = document.documentElement;
  if (!window.__OPENGRAPHITE_PREVIEW_CONTEXT__) {
    const lang = new URLSearchParams(location.search).get("lang");
    if (lang === "eng" || lang === "en") {
      // The project's resource is eng.json. Assistive technology expects en.
      const runtime = document.querySelector('script[src$="/i18n.js"]');
      if (runtime) runtime.dataset.resourceLocale = "eng";
      root.lang = "en";
    } else if (lang === "ja") root.lang = "ja";
  }

  function updateLinks() {
    const english = root.lang === "en" || root.lang === "eng";
    for (const link of document.querySelectorAll("a[href]")) {
      if (link.classList.contains("site-header-switcher")) {
        link.lang = link.hreflang = english ? "ja" : "en";
        link.setAttribute("href", (english ? "?lang=ja" : "?lang=eng") + location.hash);
        continue;
      }
      const path = link.getAttribute("href");
      if (!/^(?:\.\/)?(?:index|downloads|docs)\.html(?:[?#]|$)/.test(path)) continue;
      const target = new URL(path, location.href);
      if (english) target.searchParams.set("lang", "eng");
      else target.searchParams.delete("lang");
      link.setAttribute("href", "./" + target.pathname.split("/").pop() + target.search + target.hash);
    }
  }
  document.addEventListener("DOMContentLoaded", updateLinks);
  document.addEventListener("opengraphite:components-ready", updateLinks);
  window.addEventListener("hashchange", updateLinks);

  // A translated introduction or a newly expanded code block above the target
  // can move the heading after the browser first follows the fragment.
  const fragment = location.hash;
  const target = document.getElementById(fragment.slice(1));
  if (target && fragment !== "#top") {
    let reading = false;
    const startedReading = () => { reading = true; };
    const events = ["wheel", "pointerdown", "keydown", "touchstart", "hashchange"];
    for (const event of events) window.addEventListener(event, startedReading, { passive: true });
    window.addEventListener("load", async () => {
      await window.OpenGraphiteI18n?.ready;
      await document.fonts.ready;
      requestAnimationFrame(() => {
        if (!reading && location.hash === fragment) target.scrollIntoView({ block: "start" });
        for (const event of events) window.removeEventListener(event, startedReading);
      });
    }, { once: true });
  }
})();
