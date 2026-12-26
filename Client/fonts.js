// This picker works on a frozen selection. Font downloads cannot follow the
// user into another document or apply to a later selection.
async function chooseFont(nodes) {
  const original = { ...revision(), card: cardKey, instance: activeInstance, selection: JSON.stringify(selection) };
  const verify = () => {
    if (session?.window !== original.window || session.revision !== original.revision || cardKey !== original.card ||
        activeInstance !== original.instance || JSON.stringify(selection) !== original.selection)
      throw Error(translate("書体を選択中に編集対象が変わりました。"));
  };
  const families = await host.call("host.fonts");
  verify();
  const mode = select([["local", translate("このデバイス")], ["web", "Google Fonts"]]);
  const filter = element("input", { type: "search", placeholder: translate("書体を検索"), "aria-label": translate("書体を検索") });
  const list = element("select", { size: 7, "aria-label": translate("書体の候補") });
  const preview = element("p", { class: "font-preview" }, nodes[0].text?.slice(0, 100) || "デザインの見本 Aa 123");
  const hint = element("p", { class: "muted" });
  const presets = ["system-ui", "sans-serif", "serif", "monospace", "cursive", "fantasy"];
  const web = Object.entries(googleFamilies).flatMap(([group, items]) => Object.entries(items)
    .map(([family, fallback]) => ({ family, group, fallback, remote: true })));
  const installed = [...presets.map(family => ({ family, preset: true })), ...families
    .filter(name => !name.startsWith(".")).sort((a, b) => a.localeCompare(b))
    .map(family => ({ family, fallback: "system-ui, sans-serif" }))];
  let choices, apply;
  const row = element("div", { class: "font-picker" });
  mode.setAttribute("aria-label", translate("書体の提供元"));
  row.append(mode, filter, list, preview, hint);
  const css = choice => choice.preset ? choice.family : `'${choice.family.replace(/['\\]/g, "\\$&")}', ${choice.fallback}`;
  const show = () => {
    const choice = choices[list.selectedIndex];
    apply.disabled = !choice;
    preview.style.fontFamily = !choice || choice.remote ? "system-ui" : css(choice);
    preview.hidden = !choice || choice.remote;
    hint.textContent = !choice ? translate("条件に一致する書体がありません。") : choice.remote
      ? "プロジェクトに定義がない場合は取得前に確認します。Web フォントの表示は設定から許可できます。" : css(choice);
  };
  const refresh = () => {
    const query = filter.value.trim().toLowerCase();
    choices = (mode.value === "web" ? web : installed).filter(o => [o.family, o.group]
      .some(text => text?.toLowerCase().includes(query)));
    list.replaceChildren(...choices.map(({ family, group }) => new Option(group ? family + "   ·   " + group : family, family)));
    list.selectedIndex = choices.length ? 0 : -1;
    show();
  };
  const choice = await dialog(translate("書体を選択"), [row], done => {
    apply = element("button", { type: "submit", class: "primary" }, translate("選択"));
    const line = element("div", { class: "line" });
    line.append(element("div", { class: "grow" }), button(translate("キャンセル"), () => done(null)), apply);
    $("sheet-contents").onsubmit = event => { event.preventDefault(); if (!apply.disabled) done(choices[list.selectedIndex]); };
    list.onchange = show;
    list.ondblclick = () => apply.click();
    mode.onchange = filter.oninput = refresh;
    refresh();
    return [line];
  });
  if (!choice) return;
  verify();
  const changes = [styleEdit(nodes, { "font-family": css(choice) })];
  if (choice.remote) {
    const { family } = choice;
    let definition = await host.call("font.prepare", { family });
    verify();
    if (!definition.local) {
      const approved = await ask(translate("書体の定義を追加"), [], translate("取得して適用"),
        family + " の CSS を fonts.googleapis.com から取得し、プロジェクトの assets/fonts に保存します。");
      if (!approved) return;
      verify();
      status(translate("書体の定義を取得中…"));
      definition = await host.call("font.prepare", { family, download: true });
      verify();
    }
    changes.push({ command: "font resource", card: cardKey, family, source: definition.source });
  }
  await edit("書体を変更", changes);
  if (choice.remote && !preferences.webFonts) status(translate("書体を保存しました。表示するには設定で Google Fonts を許可してください。"));
}
