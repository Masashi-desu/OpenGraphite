// The separate design preview has no host API or persistent settings.
const get = id => document.getElementById(id);
const show = name => {
  for (const id of ["editor", "settings-page", "welcome"]) get(id).hidden = name !== id;
};
collectLabels(document);
show("editor");
const picker = get("engine-picker"), menu = get("engine-menu");
picker.onclick = () => {
  menu.hidden = !menu.hidden;
  picker.setAttribute("aria-expanded", !menu.hidden);
};
for (const key of ["system", "webkit", "chromium"]) get(key).onclick = () => {
  get("engine-label").textContent = get(key).querySelector("span").textContent;
  for (const button of menu.querySelectorAll("[role=menuitemradio]")) button.setAttribute("aria-checked", button.id === key);
  picker.click();
};
get("manage").onclick = () => show("settings-page");
get("back").onclick = get("design").onclick = () => show("editor");
get("welcome-settings").onclick = () => show("settings-page");
const toolbar = document.querySelector("og-toolbar").shadowRoot;
toolbar.getElementById("home").onclick = () => show("welcome");
toolbar.getElementById("settings").onclick = () => show("settings-page");
get("language").onchange = () => {
  displayLanguage(get("language").value);
  get("engine-label").textContent = menu.querySelector('[aria-checked="true"] span')?.textContent || translate("システム");
};
// Reflect a simulated colour scheme on the local design, without changing
// the editor's appearance or persisting a preference.
const themes = [...document.querySelectorAll('link[rel=stylesheet][media]')]
  .filter(link => /^\(prefers-color-scheme: (dark|light)\)$/.test(link.media))
  .map(link => [link, link.media]);
get("theme").onchange = () => {
  const theme = get("theme").value;
  document.documentElement.style.colorScheme = theme === "system" ? "" : theme;
  for (const [link, query] of themes)
    link.media = theme === "system" ? query : query.includes(theme) ? "all" : "not all";
};
document.body.dataset.ready = "true";
