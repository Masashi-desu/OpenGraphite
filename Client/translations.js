// The text element, its optional HTML variant and its JSON binding are
// independent sources. Only load the selected key, and show its storage.
function inspectTranslations(key, locales) {
  return host.call("query", { command: "i18n inspect", card: cardKey,
    options: { ...(key && { key }), ...(locales && { locales }) } });
}
function saveTranslation(card, key, resource, value) {
  return edit("翻訳テキストを変更", { command: "i18n resource set", card,
    options: { key, locale: resource.locale, value, expected: resource.expected } });
}
async function setTranslationKey(node) {
  const data = await ask(translate("翻訳キー"), [["key", "data-i18n-key", node.attributes["data-i18n-key"] || ""]],
    translate("適用"), translate("同じキーの要素は翻訳を共有します。空欄にするとこの要素の参照を解除します。"));
  if (data) return edit("翻訳キーを変更", attributeOp(node, "data-i18n-key", data.key.trim() || null), selectResult);
}
async function addLocale(key) {
  const card = cardKey;
  const language = await ask(translate("翻訳する言語"), [["locale", translate("言語コード"), "", "text", null, "fr"]], translate("次へ"));
  if (!language) return;
  const locale = language.locale.trim();
  const result = await inspectTranslations(key, locale);
  const item = result.resources.find(r => r.locale === locale);
  if (!item?.editable) throw Error(translate("この言語の翻訳先を編集できません。"));
  const data = await ask(key, [["value", locale, item.value ?? "", "textarea"]], translate("保存"), item.path);
  if (data) return saveTranslation(card, key, item, data.value);
}
async function setupTranslations() {
  const card = cardKey;
  const current = await inspectTranslations();
  const runtime = current.adapter === "unknown";
  const path = current.loadPath.value || current.loadPath.expression;
  const detail = runtime ? translate("ページに i18n.js を読み込み、翻訳キーのある要素から言語別の JSON を作成します。")
    : [current.configSource, path].filter(Boolean).join(" · ");
  if (!current.resources.some(r => r.editable)) {
    return choose(translate("翻訳の参照先"), [["close", translate("閉じる")]], detail + " · " + translate("外部設定のため読み取り専用です。"));
  }
  const locales = current.resources.map(item => item.locale).join(",");
  const value = await ask(translate("翻訳の設定"), [["locales", translate("言語"), locales]], translate("不足分を作成"), detail + " " + translate("既存の訳文は保持します。"));
  if (value) return edit("翻訳の設定を追加", { command: "i18n recommend", card, options: value });
}

function previewLanguage(card, value) {
  if (card !== cardKey || !session) return;
  if (value) previewLanguages.set(card, value);
  else previewLanguages.delete(card);
  for (const view of cardViews()) {
    if (view.card !== card) continue;
    activeTickets.delete(view.instance);
    needs.delete(view.instance);
    documentKeys.delete(view.instance);
    metrics.delete(view.instance);
  }
  syncCanvas();
  updateMeasurement();
}
async function translationFields(target, node) {
  const card = cardKey, key = node.attributes["data-i18n-key"];
  const block = section(translate("言語ごとのテキスト"));
  block.dataset.translations = key;
  block.append(button(key + " · " + translate("キーを変更…"), () => setTranslationKey(node)));
  target.append(block);
  const origin = panel;
  const info = await inspectTranslations(key);
  if (panel !== origin || !block.isConnected) return;
  for (const item of info.diagnostics) block.append(element("p", { class: "hint" }, item.message));
  const languages = info.resources.map(item => [item.locale, item.locale]);
  const preview = select([["", translate("配置に従う")], ...languages], previewLanguages.get(card) || "");
  preview.dataset.languagePreview = "";
  preview.onchange = () => previewLanguage(card, preview.value);
  block.append(field(translate("表示言語"), preview, translate("原稿や配置を変更せず、このカードの言語を確認します。")));
  for (const entry of info.resources) {
    if (!entry.editable) {
      block.append(element("p", { class: "hint" }, entry.locale + " · " + translate("読み取り専用")));
      continue;
    }
    const input = control(entry.value ?? "", "textarea");
    input.dataset.locale = entry.locale;
    input.placeholder = entry.value === undefined ? translate("未登録") : translate("空の翻訳");
    bindValue(input, value => saveTranslation(card, key, entry, value));
    block.append(field(entry.locale + " · JSON", input, entry.path));
  }
  if (info.resources.some(r => r.editable)) {
    block.append(button(translate("別の言語を編集…"), () => addLocale(key)));
    if (info.adapter === "unknown") block.append(button(translate("翻訳の設定…"), setupTranslations));
  }
  for (const attr of editableAttributes.filter(name => name.startsWith("data-og-text-variant-"))) {
    const input = control(node.attributes[attr] || "", "textarea");
    input.placeholder = translate("HTML の代替文");
    input.dataset.variant = attr;
    bindValue(input, value => edit("HTML の代替文を変更", attributeOp(node, attr, value), selectResult));
    block.append(field(attr.slice("data-og-text-variant-".length) + " · HTML", input, attr));
  }
}

// The inner page can describe a hit, but only the host's current selection
// and an inspected source can authorize the target of a text edit.
async function directTextTarget(node, hit) {
  const card = cardKey;
  const html = { text: node.text, label: translate("本文を編集"), save: value =>
    edit("テキストを変更", nodeOp("text set", { id: node.key, value }, card), selectResult) };
  const key = node.attributes["data-i18n-key"];
  if (!key) return html;
  const { binding, text } = hit;
  const ambiguous = translate("表示中の文と翻訳元を照合できません。Inspector で編集する言語を選んでください。");
  if (typeof text !== "string") throw Error(translate("書式を含む訳文は Inspector で編集してください。"));
  if (!binding || binding.type === "html") {
    if (text === node.text) return html;
    throw Error(ambiguous);
  }
  if (binding.key !== key || !binding.language || binding.language !== metrics.get(activeInstance)?.language) throw Error(ambiguous);
  const label = binding.language + " の訳文を編集";
  const encode = value => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
  if (binding.type === "json") {
    const info = await inspectTranslations(key, binding.language);
    const item = info.resources.find(r => r.locale === binding.language);
    if (info.adapter !== "unknown" && item?.editable && item.expected &&
        typeof item.value === "string" && item.value === binding.value)
      return { text, label, save: value => saveTranslation(card, key, item, encode(value)) };
  } else if (binding.type === "variant") {
    const name = binding.attribute;
    if (editableAttributes.includes(name) && name.startsWith("data-og-text-variant-") &&
        typeof binding.value === "string" && node.attributes[name] === binding.value)
      return { text, label, save: value =>
        edit("HTML の代替文を変更", nodeOp("attr set", { id: node.key, name, value: encode(value) }, card), selectResult) };
  }
  throw Error(ambiguous);
}
