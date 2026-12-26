// Static app nodes come only from the compiled design. Use textContent and
// native input values for anything supplied by an opened project.
const controls = new Map();
function hydrate(root, index = false) {
  for (const host of root.querySelectorAll("*")) {
    if (index && host.id) controls.set(host.id, host);
    if (host.localName === "template") continue;
    const fallback = Array.from(host.children).find(node => node.getAttribute("shadowrootmode") === "open");
    if (!host.shadowRoot && fallback) {
      host.attachShadow({ mode: "open" }).append(fallback.content);
      fallback.remove();
    }
    if (host.shadowRoot) hydrate(host.shadowRoot, index);
  }
}
hydrate(document, true);
function $(id) {
  const node = controls.get(id);
  if (!node) throw Error("UI に対応する要素がありません。#" + id);
  return node;
}
function instance(id) {
  const copy = $(id).content.cloneNode(true);
  hydrate(copy);
  return copy.firstElementChild;
}
function slot(parent, name, text = "") {
  const node = element("span", { slot: name }, text);
  parent.append(node);
  return node;
}
function pressed(id, value) { $(id).setAttribute("aria-pressed", Boolean(value)); }
function on(id, fn, event = "click") { $(id).addEventListener(event, guarded(fn)); }
function guarded(fn) {
  return function(...args) {
    try {
      const result = fn.apply(this, args);
      if (result?.catch) result.catch(report);
      return result;
    } catch (error) { report(error); }
  };
}
function button(label, fn, cls = "") {
  const node = element("button", { type: "button", class: cls }, label);
  node.addEventListener("click", guarded(fn));
  return node;
}
function select(options, current) {
  const input = element("select");
  for (const [value, label] of options) input.append(new Option(label, value));
  if (current !== undefined) input.value = current;
  return input;
}
function control(value, type = "text", options) {
  const input = options ? select(options, value) : type === "textarea" ? element("textarea") : element("input", { type });
  input.autocomplete = "off";
  input.spellcheck = false;
  if (type === "checkbox") input.checked = !!value;
  else if (value !== undefined && !options) input.value = value;
  return input;
}
function field(label, input, title = "") {
  const line = instance("field-template");
  slot(line, "label", label);
  input.slot = "control";
  input.setAttribute("aria-label", label);
  if (title) line.title = title;
  line.append(input);
  return line;
}
function section(label, expanded = true) {
  const block = element(expanded ? "fieldset" : "details");
  block.append(element(expanded ? "legend" : "summary", {}, label));
  return block;
}

let alertTimer;
function status(message, error = false) {
  clearTimeout(alertTimer);
  const area = $(screenID === "welcome" ? "welcome-error" : screenID === "settings-page" ? "settings-status" : "status");
  area.textContent = message;
  area.hidden = !message;
  area.setAttribute("role", error ? "alert" : "status");
  if (screenID === "editor") updateFrame();
  alertTimer = setTimeout(() => { area.hidden = true; area.textContent = ""; updateFrame(); }, error ? 10000 : 3200);
}
function report(error) {
  const message = String(error?.message || error);
  status(message, true);
  if (screenID === "editor") {
    $("save-state").textContent = translate("要確認");
    $("save-state").setAttribute("role", "alert");
    $("inspector-error").hidden = false;
    $("inspector-error").textContent = message;
  }
}
function clearError() {
  $("inspector-error").hidden = true;
  $("save-state").setAttribute("role", "status");
  $("save-state").textContent = translate("保存済み");
}

let modalClose;
function closeDialog() { modalClose?.(null); }
function dialog(title, contents, actions) {
  closeDialog();
  closePopup();
  const previous = deepFocus();
  const overlay = $("overlay"), form = $("sheet-contents");
  $("sheet-title").textContent = title;
  form.replaceChildren(...contents);
  overlay.hidden = false;
  $("columns").inert = true;
  document.querySelector("og-toolbar").inert = true;
  return new Promise(resolve => {
    const done = value => {
      modalClose = null;
      form.onsubmit = null;
      form.replaceChildren();
      overlay.hidden = true;
      $("columns").inert = false;
      document.querySelector("og-toolbar").inert = false;
      previous?.focus?.({ preventScroll: true });
      updateFrame();
      resolve(value);
    };
    modalClose = done;
    if (actions) form.append(...actions(done));
    updateFrame();
    const first = form.querySelector("input:not([type=checkbox]), textarea, select, button");
    (first || $("close-sheet")).focus();
    if (first?.tagName === "INPUT") first.select();
  });
}
async function ask(title, definitions, confirm = translate("適用"), detail = "") {
  const inputs = [];
  const lines = definitions.map(([name, label, initial, type, options, hint]) => {
    const input = control(initial, type, options);
    input.name = name;
    if (hint) input.placeholder = hint;
    if (type === "number") { input.step = "any"; input.required = true; }
    inputs.push(input);
    const row = element("label", { class: "field" });
    row.append(element("span", {}, label), input);
    return row;
  });
  if (detail) lines.unshift(element("p", { class: "muted" }, detail));
  return dialog(title, lines, done => {
    const group = element("div", { class: "line" });
    group.append(element("div", { class: "grow" }), button(translate("キャンセル"), () => done(null)),
      element("button", { type: "submit", class: "primary" }, confirm));
    $("sheet-contents").onsubmit = event => {
      event.preventDefault();
      const result = Object.fromEntries(inputs.map(input => [input.name, input.type === "checkbox" ? input.checked
        : input.type === "number" ? input.valueAsNumber : input.value]));
      done(result);
    };
    return [group];
  });
}
function choose(title, choices, summary = "") {
  return dialog(title, summary ? [element("p", { class: "muted" }, summary)] : [], done =>
    choices.filter(Boolean).map(([key, label]) => button(label, () => done(key))));
}
function parseMap(text) {
  const value = JSON.parse(text.trim() || "{}");
  if (!value || Array.isArray(value) || typeof value !== "object") throw Error(translate("JSON オブジェクトを入力してください。"));
  return value;
}
