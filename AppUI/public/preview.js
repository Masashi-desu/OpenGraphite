// Sample state for the editable design. Product builds deliberately omit this file.
(() => {
  "use strict";
  const fields = window.__OPENGRAPHITE_PREVIEW_CONTEXT__?.fields || {};
  const lang = (fields.selectedLanguage || document.documentElement.lang || "ja").split("-")[0];
  const words = lang === "en" ? fetch("./locales/en.json").then(r => r.json()).catch(() => ({})) : Promise.resolve({});
  const render = async () => {
    const translations = await words;
    const nodes = window.OpenGraphiteRuntime?.elementsForInspection() || document.querySelectorAll("*");
    const control = id => Array.from(nodes).find(node => node.id === id);
    if (control("history")) control("history").hidden = fields.history !== "open";
    if (control("engine-menu")) control("engine-menu").hidden = fields.engines !== "open";
    if (control("selection-name") && fields.selection === "multiple") control("selection-name").textContent = "2 件を選択";
    if (fields.selection === "none") {
      for (const key of ["selection-info", "properties"]) if (control(key)) control(key).hidden = true;
      control("layers")?.querySelectorAll("[aria-current]").forEach(el => el.removeAttribute("aria-current"));
    }
    if (fields.installed) for (const engine of ["webkit", "chromium"]) {
      const installed = fields.installed.split(",").includes(engine);
      if (control(engine + "-remove")) control(engine + "-remove").hidden = !installed;
      if (control(engine + "-install")) control(engine + "-install").hidden = installed;
    }
    for (const node of nodes) {
      for (const text of node.childNodes) if (text.nodeType === Node.TEXT_NODE) {
        const key = text.data.trim();
        if (Object.hasOwn(translations, key)) text.data = text.data.replace(key, translations[key]);
      }
      for (const name of ["title", "aria-label", "placeholder"]) {
        const key = node.getAttribute(name);
        if (Object.hasOwn(translations, key)) node.setAttribute(name, translations[key]);
      }
    }
  };
  document.addEventListener("opengraphite:components-ready", render);
  document.addEventListener("DOMContentLoaded", render);
})();
