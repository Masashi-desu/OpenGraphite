// Capture labels from the compiled interface once, before user-supplied
// project names, layers and text have been inserted.
const catalog = document.head.querySelector('script[type="application/json"]');
const locales = JSON.parse(catalog.textContent);
catalog.remove();
const staticLabels = [];
let languageTable = locales.ja;
function collectLabels(root) {
  for (const el of root.querySelectorAll("*")) {
    if (el.localName === "script") continue;
    for (const child of el.childNodes) if (child.nodeType === Node.TEXT_NODE) {
      const original = child.data.trim();
      if (Object.hasOwn(locales.ja || {}, original)) staticLabels.push(text => { child.data = text(original); });
    }
    for (const attr of ["title", "aria-label", "placeholder"]) {
      const key = el.getAttribute(attr);
      if (key && Object.hasOwn(locales.ja || {}, key)) staticLabels.push(text => el.setAttribute(attr, text(key)));
    }
    if (el.shadowRoot) collectLabels(el.shadowRoot);
  }
}
function translate(value) {
  const table = languageTable;
  return table && Object.hasOwn(table, value) ? table[value] : value;
}

function displayLanguage(code) {
  const lang = Object.hasOwn(locales, code) ? code : "ja";
  languageTable = locales[lang];
  document.documentElement.lang = lang;
  for (const apply of staticLabels) apply(translate);
}
