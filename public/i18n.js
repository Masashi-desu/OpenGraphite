// Every authored page shares this runtime at the root of its public resources.
// Anchor locale URLs to it even in nested pages, file previews and isolated mounts.
const localeBase = document.currentScript?.src || document.baseURI;
// A published page may use a resource name distinct from its HTML language tag.
// A preview always follows the language selected in the editor.
const resourceLocale = !window.__OPENGRAPHITE_PREVIEW_CONTEXT__ && document.currentScript?.dataset.resourceLocale;
const fallbackLocale = "ja";
const fallbackHTMLByElement = new WeakMap();
const textSources = new WeakMap();
const translatedElements = new Set();

function fallbackHTMLFor(element) {
  if (!fallbackHTMLByElement.has(element)) {
    fallbackHTMLByElement.set(element, element.innerHTML);
    translatedElements.add(element);
  }
  return fallbackHTMLByElement.get(element) || "";
}

function setFallbackHTML(element, html) {
  fallbackHTMLByElement.set(element, String(html || ""));
  translatedElements.add(element);
}

function suspendTranslations() {
  const states = [];
  translatedElements.forEach((element) => {
    if (!element.isConnected) { return; }
    states.push({ element, runtimeHTML: element.innerHTML });
    element.innerHTML = fallbackHTMLFor(element);
  });
  return states;
}

function resumeTranslations(states) {
  (Array.isArray(states) ? states : []).forEach((state) => {
    if (state.element && state.element.isConnected) {
      state.element.innerHTML = state.runtimeHTML;
    }
  });
}

function previewField(name) {
  const context = window.__OPENGRAPHITE_PREVIEW_CONTEXT__ || {};
  const fields = context.fields || {};
  if (!Object.prototype.hasOwnProperty.call(fields, name)) {
    return { found: false, value: "" };
  }
  return { found: true, value: String(fields[name]) };
}

function selectedLanguage() {
  const mock = previewField("selectedLanguage");
  if (mock.found) { return mock.value; }
  return document.documentElement.lang || fallbackLocale;
}

const i18n = window.i18n || {
  init(config) {
    window.__OPENGRAPHITE_I18N_CONFIG__ = config;
    return config;
  }
};

const runtimeConfig = i18n.init({
  lng: resourceLocale || selectedLanguage(),
  fallbackLng: "ja",
  backend: {
    loadPath: "/locales/{{lng}}.json"
  }
});

function resolvedLoadPath(language) {
  return runtimeConfig.backend.loadPath.replace("{{lng}}", language);
}

function resolvedLocaleURL(language) {
  const path = resolvedLoadPath(language);
  return new URL(path.startsWith("/") && !path.startsWith("//") ? "." + path : path, localeBase);
}

async function loadLocale(language) {
  if (!/^[a-z0-9_-]{1,63}$/i.test(language)) return {};
  const url = resolvedLocaleURL(language);
  try {
    const response = await fetch(url.href);
    if (response.ok) { return await response.json(); }
  } catch (_) {}
  return await new Promise((resolve) => {
    const request = new XMLHttpRequest();
    request.open("GET", url.href, true);
    request.onload = () => {
      if ((request.status >= 200 && request.status < 300) || request.status === 0) {
        try { resolve(JSON.parse(request.responseText)); } catch (_) { resolve({}); }
      } else {
        resolve({});
      }
    };
    request.onerror = () => resolve({});
    request.send();
  });
}

function elementsIncludingTemplateContent(root) {
  const elements = [];
  function visit(node) {
    if (!node) { return; }
    if (node.nodeType === Node.ELEMENT_NODE) {
      elements.push(node);
      if (node.tagName && node.tagName.toLowerCase() === "template") {
        Array.from(node.content.childNodes).forEach(visit);
      }
    }
    Array.from(node.childNodes || []).forEach(visit);
  }
  visit(root);
  return elements;
}

function textVariantAttributeForLocale(locale) {
  const normalizedLocale = String(locale || "").trim().toLowerCase().replace(/_/g, "-");
  if (!/^[a-z0-9-]+$/.test(normalizedLocale)) {
    return "";
  }
  if (normalizedLocale.split("-")[0] === "en") {
    return "data-og-text-variant-eng";
  }
  return `data-og-text-variant-${normalizedLocale}`;
}

async function applyI18n() {
  const documentLanguage = selectedLanguage();
  const language = resourceLocale || documentLanguage;
  const resources = await loadLocale(language);
  const variantAttribute = textVariantAttributeForLocale(language);
  document.documentElement.lang = documentLanguage || fallbackLocale;
  elementsIncludingTemplateContent(document.documentElement).forEach((element) => {
    const key = element.getAttribute("data-i18n-key");
    if (!key) { return; }
    const fallbackHTML = fallbackHTMLFor(element);
    const variantHTML = variantAttribute ? element.getAttribute(variantAttribute) : null;
    const value = resources && Object.hasOwn(resources, key) ? resources[key] : undefined;
    const source = typeof value === "string" ? { type: "json", value }
      : value === undefined && variantHTML !== null ? { type: "variant", attribute: variantAttribute, value: variantHTML }
      : { type: "html", value: fallbackHTML };
    textSources.set(element, { key, language, ...source });
    element.innerHTML = source.value;
  });
}

window.OpenGraphiteI18n = {
  ready: new Promise(resolve => {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", () => resolve(applyI18n()), { once: true });
    } else resolve(applyI18n());
  }),
  apply: applyI18n,
  sourceFor: element => textSources.get(element),
  fallbackHTMLFor,
  setFallbackHTML,
  suspend: suspendTranslations,
  resume: resumeTranslations
};

document.addEventListener("opengraphite:components-ready", () => {
  window.OpenGraphiteI18n.ready = applyI18n();
});
