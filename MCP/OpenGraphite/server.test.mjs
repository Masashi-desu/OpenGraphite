import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

import { commandForTool, toolsList } from "./server.mjs";

test("the tool surface only edits the current document format", () => {
  assert.equal(toolsList().some(({name}) => name === "migrate_project"), false);
  assert.throws(() => commandForTool("migrate_project", {}));
});

test("option-like values remain text and consecutive switches remain switches", () => {
  // Given a node and text which also names a CLI switch.
  const target = { projectPath: "Example.ogp", pageID: "home", id: "caption" };
  // When encoding an edit and a capture request.
  const edit = commandForTool("set_text_content", { ...target, text: "--dry-run" });
  const capture = commandForTool("screenshot_page", {
    projectPath: "Example.ogp", pageID: "home", outputPath: "out.png", webFonts: true, details: true, fullPage: true
  });
  // Then the edit has one explicit value and independent switches stay separate.
  assert.deepEqual(edit.slice(-3), ["--id", "caption", "--value=--dry-run"]);
  assert.deepEqual(capture.slice(-3), ["--web-fonts", "--details", "--full-page"]);
});

test("locale typography tools expose page/component target schemas", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));

  for (const name of [
    "list_locale_typography",
    "set_locale_typography",
    "remove_locale_typography"
  ]) {
    const tool = tools.get(name);
    assert.ok(tool, `${name} must be listed`);
    assert.deepEqual(tool.inputSchema.oneOf, [
      { required: ["pageID"] },
      { required: ["componentID"] }
    ]);
  }
  assert.deepEqual(
    tools.get("set_locale_typography").inputSchema.required,
    ["projectPath", "value"]
  );
});

test("locale typography tools delegate to the matching ogkiln commands", () => {
  assert.deepEqual(
    commandForTool("list_locale_typography", {
      projectPath: "Example.ogp",
      pageID: "home"
    }),
    ["locale-typography", "list", "Example.ogp", "--page-id", "home", "--json"]
  );
  assert.deepEqual(
    commandForTool("set_locale_typography", {
      projectPath: "Example.ogp",
      componentID: "card",
      locale: "fr-CA",
      value: "Marianne, sans-serif"
    }),
    [
      "locale-typography", "set", "Example.ogp",
      "--component-id", "card",
      "--locale", "fr-CA",
      "--value", "Marianne, sans-serif",
      "--json"
    ]
  );
  assert.deepEqual(
    commandForTool("remove_locale_typography", {
      projectPath: "Example.ogp",
      pageID: "home"
    }),
    ["locale-typography", "remove", "Example.ogp", "--page-id", "home", "--json"]
  );
  assert.throws(
    () => commandForTool("list_locale_typography", { projectPath: "Example.ogp" }),
    /pageID or componentID/
  );
});

test("standard rendering properties keep MCP and ogkiln style parity", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));
  const setStyle = tools.get("set_css_variable");
  const removeStyle = tools.get("remove_css_variable");

  assert.ok(setStyle, "set_css_variable must remain available for standard CSS properties");
  assert.ok(removeStyle, "remove_css_variable must remain available for standard CSS properties");
  assert.deepEqual(
    commandForTool("set_css_variable", {
      projectPath: "Example.ogp",
      pageID: "home",
      id: "media-wrapper",
      variable: "object-fit",
      value: "cover"
    }),
    [
      "node", "style", "set", "Example.ogp",
      "--page-id", "home",
      "--id", "media-wrapper",
      "--var", "object-fit",
      "--value", "cover"
    ]
  );
  assert.deepEqual(
    commandForTool("remove_css_variable", {
      projectPath: "Example.ogp",
      componentID: "icon-card",
      id: "icon-wrapper",
      variable: "stroke-width"
    }),
    [
      "node", "style", "remove", "Example.ogp",
      "--component-id", "icon-card",
      "--id", "icon-wrapper",
      "--var", "stroke-width"
    ]
  );
  assert.deepEqual(
    commandForTool("set_css_variable", {
      projectPath: "Example.ogp",
      pageID: "home",
      id: "flip-card",
      variable: "scale",
      value: "-1 1"
    }),
    [
      "node", "style", "set", "Example.ogp",
      "--page-id", "home",
      "--id", "flip-card",
      "--var", "scale",
      "--value", "-1 1"
    ]
  );
  assert.deepEqual(
    commandForTool("remove_css_variable", {
      projectPath: "Example.ogp",
      componentID: "card",
      id: "flip-card",
      variable: "scale"
    }),
    [
      "node", "style", "remove", "Example.ogp",
      "--component-id", "card",
      "--id", "flip-card",
      "--var", "scale"
    ]
  );
});

test("standard layout inspection and active media keep MCP and ogkiln parity", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));

  for (const name of [
    "list_nodes",
    "query_nodes",
    "get_node",
    "set_css_variable",
    "remove_css_variable"
  ]) {
    const property = tools.get(name)?.inputSchema?.properties?.activeMediaQueries;
    assert.equal(property?.type, "array", `${name} must accept active media conditions`);
    assert.equal(property?.items?.type, "string");
  }
  assert.match(tools.get("list_nodes").description, /standard CSS-derived layout/i);
  assert.match(tools.get("set_node_attribute").description, /standard HTML/i);
  assert.match(tools.get("remove_node_attribute").description, /standard HTML/i);

  assert.deepEqual(
    commandForTool("list_nodes", {
      projectPath: "Example.ogp",
      pageID: "home",
      activeMediaQueries: ["(max-width: 720px)", "(prefers-reduced-motion: reduce)"]
    }),
    [
      "page", "graph", "Example.ogp",
      "--page-id", "home",
      "--active-media", "(max-width: 720px)",
      "--active-media", "(prefers-reduced-motion: reduce)",
      "--json"
    ]
  );
  assert.deepEqual(
    commandForTool("set_css_variable", {
      projectPath: "Example.ogp",
      componentID: "card",
      id: "panel",
      variable: "flex-direction",
      value: "row",
      activeMediaQueries: ["(max-width: 720px)"]
    }),
    [
      "node", "style", "set", "Example.ogp",
      "--component-id", "card",
      "--id", "panel",
      "--var", "flex-direction",
      "--value", "row",
      "--active-media", "(max-width: 720px)"
    ]
  );
  assert.deepEqual(
    commandForTool("remove_css_variable", {
      projectPath: "Example.ogp",
      pageID: "home",
      id: "panel",
      variable: "flex-direction",
      activeMediaQueries: ["(max-width: 720px)"]
    }),
    [
      "node", "style", "remove", "Example.ogp",
      "--page-id", "home",
      "--id", "panel",
      "--var", "flex-direction",
      "--active-media", "(max-width: 720px)"
    ]
  );
});

test("capability queries keep MCP and ogkiln parity while type stays a legacy hint", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));
  const query = tools.get("query_nodes");

  assert.equal(query.inputSchema.properties.capabilities.type, "array");
  assert.deepEqual(query.inputSchema.properties.capabilities.items.enum, [
    "drag-position", "edit-control", "edit-icon", "edit-layout", "edit-link",
    "edit-media", "edit-text", "group", "receive-children", "reorder-flow", "ungroup"
  ]);
  assert.match(query.inputSchema.properties.type.description, /legacy data-og-type hint/i);
  assert.match(query.inputSchema.properties.type.description, /does not grant/i);
  assert.deepEqual(
    commandForTool("query_nodes", {
      projectPath: "Example.ogp",
      componentID: "card",
      type: "frame",
      capabilities: ["edit-layout", "receive-children"]
    }),
    [
      "node", "query", "Example.ogp",
      "--component-id", "card",
      "--type", "frame",
      "--capability", "edit-layout",
      "--capability", "receive-children",
      "--json"
    ]
  );
});

test("attribute set preserves empty values while remove stays an explicit command", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));
  assert.match(tools.get("set_node_attribute").description, /empty strings remain present/i);
  assert.match(tools.get("set_node_attribute").description, /capability-compatible/i);
  assert.match(tools.get("remove_node_attribute").description, /distinct from setting an empty string/i);
  assert.match(tools.get("set_icon").description, /existing OpenGraphite icon metadata/i);
  assert.deepEqual(
    commandForTool("set_node_attribute", {
      projectPath: "Example.ogp", pageID: "home", id: "image", name: "alt", value: ""
    }),
    [
      "node", "attr", "set", "Example.ogp", "--page-id", "home",
      "--id", "image", "--name", "alt", "--value", ""
    ]
  );
  assert.deepEqual(
    commandForTool("remove_node_attribute", {
      projectPath: "Example.ogp", pageID: "home", id: "image", name: "alt"
    }),
    [
      "node", "attr", "remove", "Example.ogp", "--page-id", "home",
      "--id", "image", "--name", "alt"
    ]
  );
});

test("component preview placement mocks map generic host fields and empty values", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));
  const placeComponent = tools.get("place_project_component");

  assert.ok(placeComponent, "place_project_component must be listed");
  assert.deepEqual(
    placeComponent.inputSchema.properties.previewPlacementMocks,
    {
      type: "object",
      additionalProperties: {
        type: "object",
        additionalProperties: { type: "string" }
      }
    }
  );
  assert.deepEqual(
    commandForTool("place_project_component", {
      projectPath: "Example.ogp",
      componentID: "component-internal",
      previewPlacementMocks: {
        "code-placement-internal": { "host.variant": "code" },
        "preview-placement-internal": { "host.variant": "preview", "host.class": "" },
        "loading-placement-internal": {
          "host.class": "is-loading",
          "host.aria-busy": "true"
        },
        "collapsed-placement-internal": { "host.variant": "collapsed" }
      }
    }),
    [
      "project", "component", "place", "Example.ogp",
      "--component-id", "component-internal",
      "--preview-placement-mock", "code-placement-internal:host.variant=code",
      "--preview-placement-mock", "preview-placement-internal:host.variant=preview",
      "--preview-placement-mock", "preview-placement-internal:host.class=",
      "--preview-placement-mock", "loading-placement-internal:host.class=is-loading",
      "--preview-placement-mock", "loading-placement-internal:host.aria-busy=true",
      "--preview-placement-mock", "collapsed-placement-internal:host.variant=collapsed"
    ]
  );
});

test("progressive adoption tool exposes one resource selector and one inspected locator", () => {
  const tools = new Map(toolsList().map((tool) => [tool.name, tool]));
  const adopt = tools.get("adopt_node");

  assert.ok(adopt, "adopt_node must be listed");
  assert.deepEqual(adopt.inputSchema.required, ["projectPath"]);
  assert.deepEqual(adopt.inputSchema.allOf, [
    {
      oneOf: [
        { required: ["pageID"] },
        { required: ["componentID"] }
      ]
    },
    {
      oneOf: [
        { required: ["reference"] },
        { required: ["selector"] },
        { required: ["domPath"] }
      ]
    },
    {
      if: {
        required: ["apply"],
        properties: { apply: { const: true } }
      },
      then: { required: ["reference"] }
    }
  ]);
  assert.deepEqual(adopt.inputSchema.properties.scope.enum, ["node", "subtree"]);
  assert.equal(adopt.inputSchema.properties.apply.type, "boolean");
  assert.match(adopt.description, /targetReference/);
  assert.match(adopt.inputSchema.properties.selector.description, /dry-run only/i);
  assert.match(adopt.inputSchema.properties.domPath.description, /dry-run only/i);

  for (const name of [
    "set_css_variable",
    "remove_css_variable",
    "set_node_attribute",
    "remove_node_attribute",
    "set_icon",
    "insert_icon",
    "set_text_content",
    "insert_html",
    "replace_node_html",
    "delete_node",
    "move_node",
    "copy_node"
  ]) {
    const mutation = tools.get(name);
    assert.ok(mutation, `${name} must be listed`);
    assert.match(mutation.description, /stable/i);
    assert.match(mutation.description, /data-og-internal-id/i);
    assert.match(mutation.description, /typed ogref/i);
    assert.match(mutation.description, /current session reference/i);
    assert.match(mutation.description, /query again/i);
    assert.match(mutation.description, /adopt/i);
  }
});

test("progressive adoption delegates dry-run and explicit apply to the shared CLI route", () => {
  assert.deepEqual(
    commandForTool("adopt_node", {
      projectPath: "Example.ogp",
      pageID: "home",
      reference: "ogref-session:node:document:path:content",
      scope: "subtree",
      displayID: "hero"
    }),
    [
      "node", "adopt", "Example.ogp",
      "--page-id", "home",
      "--reference", "ogref-session:node:document:path:content",
      "--scope", "subtree",
      "--display-id", "hero",
      "--json"
    ]
  );
  assert.deepEqual(
    commandForTool("adopt_node", {
      projectPath: "Example.ogp",
      componentID: "card",
      reference: "ogref-session:adoption:document:path:content:proposal",
      apply: true
    }),
    [
      "node", "adopt", "Example.ogp",
      "--component-id", "card",
      "--reference", "ogref-session:adoption:document:path:content:proposal",
      "--apply",
      "--json"
    ]
  );
  assert.throws(
    () => commandForTool("adopt_node", {
      projectPath: "Example.ogp",
      pageID: "home"
    }),
    /exactly one adoption locator/
  );
  assert.throws(
    () => commandForTool("adopt_node", {
      projectPath: "Example.ogp",
      pageID: "home",
      selector: "#hero",
      domPath: "html/body/main"
    }),
    /exactly one adoption locator/
  );
  assert.throws(
    () => commandForTool("adopt_node", {
      projectPath: "Example.ogp",
      pageID: "home",
      selector: "#hero",
      apply: true
    }),
    /targetReference returned by dry-run/
  );
});

test("page and component creation keep the shared project stylesheet defaults and preflight", () => {
  const schemas = new Map(toolsList().map(tool => [tool.name, tool.inputSchema]));
  for (const resource of ["page", "component"]) {
    // コンディション：同じ HTML とプロジェクトを二種類の作成ツールに渡す（Given）
    const tool = "create_project_" + resource;
    const input = {
      projectPath: "Test.ogp", [resource + "ID"]: "demo", path: "nested/demo.html",
      title: "Demo", bodyHTML: "<main>Demo</main>"
    };

    // 検証内容：省略時と明示指定時に ogkiln へ渡す引数を比較する（When）
    const defaults = commandForTool(tool, input);
    const custom = commandForTool(tool, {
      ...input, stylesheet: "../../CSS/Theme.css", overwrite: true
    });

    // 期待値：既定値は共通処理に任せ、明示した相対 URL と上書き指定だけを追加する（Then）
    assert.match(schemas.get(tool).properties.stylesheet.description, /project-local/);
    assert.deepEqual(defaults.slice(0, 4), ["project", resource, "create", "Test.ogp"]);
    assert.ok(!defaults.includes("--stylesheet"));
    assert.equal(custom[custom.indexOf("--stylesheet") + 1], "../../CSS/Theme.css");
    assert.ok(custom.includes("--overwrite"));
  }
});

test("page and component tools can request the CLI starter template", () => {
  // Given a new file with only a title and an ID.
  for (const resource of ["page", "component"]) {
    const name = "create_project_" + resource;
    const schema = toolsList().find(tool => tool.name === name).inputSchema;
    const args = {
      projectPath: "Site.ogp", [resource + "ID"]: "status-badge",
      path: "status-badge.html", title: "Status"
    };
    // When the caller omits the body or explicitly requests an empty body.
    const starter = commandForTool(name, args);
    const empty = commandForTool(name, { ...args, bodyHTML: "" });
    // Then the CLI alone chooses the starter and an explicit value is preserved.
    assert.ok(!schema.required.includes("bodyHTML"));
    assert.ok(!starter.includes("--body-html"));
    assert.deepEqual(empty.slice(-3), ["--body-html", "", "--json"]);
    assert.throws(() => commandForTool(name, { ...args, bodyHTML: false }), /bodyHTML/);
  }
});

test("MCP returns the complete CSS source trace when the graph exceeds one MiB", () => {
  // コンディション：実際の製品用原稿と Rust CLI を使用（Given）
  const server = fileURLToPath(new URL("server.mjs", import.meta.url));
  const projectPath = fileURLToPath(new URL("../../AppUI/OpenGraphiteUI.ogp", import.meta.url));
  // 検証内容：フレーム付き要求で 1 MiB より大きいグラフを取得（When）
  const body = JSON.stringify({
    jsonrpc: "2.0", id: 1, method: "tools/call",
    params: { name: "list_nodes", arguments: { projectPath, pageID: "editor" } }
  });
  const result = spawnSync(process.execPath, [server], {
    input: "Content-Length: " + Buffer.byteLength(body) + "\r\n\r\n" + body,
    encoding: "utf8", maxBuffer: 64 * 1024 * 1024
  });

  // 期待値：末尾が欠落せず、実際の CSS の適用元と配置を返す（Then）
  assert.equal(result.status, 0, result.stderr);
  const [header, payload] = result.stdout.split("\r\n\r\n");
  assert.ok(payload, "MCP server should send a JSON-RPC response");
  assert.equal(header, "Content-Length: " + Buffer.byteLength(payload));
  assert.ok(Buffer.byteLength(payload) > 1024 * 1024);
  const message = JSON.parse(payload);
  assert.equal(message.error, undefined);
  assert.equal(message.result.isError, false);
  const graph = JSON.parse(message.result.content[0].text);
  const picker = graph.nodes.find(n => n.internalID === "uipreviewengine");
  assert.ok(picker && Object.keys(picker.cssSourceTrace).length > 0);
  assert.deepEqual(graph.diagnostics, []);
});

test("screenshot commands keep System as the default and pass through explicit engines", () => {
  const targets = new Map(toolsList().map(t => [t.name, t.inputSchema]));
  const input = { projectPath: "project.ogp", outputPath: "out.png" };
  for (const name of ["screenshot_canvas", "screenshot_page", "screenshot_node"]) {
    const args = name === "screenshot_canvas" ? input : { ...input, pageID: "home", id: "title" };
    assert.deepEqual(targets.get(name).properties.engine.enum, ["system", "webkit", "chromium"]);
    assert.equal(commandForTool(name, args).includes("--engine"), false);
    const command = commandForTool(name, { ...args, engine: "webkit" });
    assert.equal(command[command.indexOf("--engine") + 1], "webkit");
  }
});

test("stdio handles newlines, multibyte UTF-8, notifications, and parse errors", () => {
  // コンディション：同一の標準入力に要求と通知を混ぜる（Given）
  const server = fileURLToPath(new URL("server.mjs", import.meta.url));
  const calls = [
    { id: 0, method: "initialize", params: { protocolVersion: "2025-11-25" } },
    { method: "notifications/initialized" },
    { id: "日本語🎨", method: "ping" },
    { id: 3, method: "tools/list" },
  ].map(item => JSON.stringify({ jsonrpc: "2.0", ...item }));
  // 検証内容：不正な行の後に CRLF と LF の正規要求を送る（When）
  const result = spawnSync(process.execPath, [server], {
    input: "invalid\n" + calls.join("\r\n") + "\n", encoding: "utf8"
  });
  // 期待値：後続の要求が成功し、通知に返信しない（Then）
  assert.equal(result.status, 0, result.stderr);
  const messages = result.stdout.trimEnd().split("\n").map(line => JSON.parse(line));
  assert.deepEqual(messages.map(m => m.id), [null, 0, "日本語🎨", 3]);
  assert.equal(messages[0].error.code, -32700);
  assert.deepEqual(messages[2].result, {});
  assert.ok(messages[3].result.tools.some(t => t.name === "screenshot_page"));
});

test("registered file and layer operations preserve the same explicit CLI options", () => {
  // コンディション：配置と安定したノードを選んで検証する（Given）
  const projectPath = "設計 書.ogp";
  const target = { projectPath, pageID: "home", id: "root" };
  const base = [projectPath, "--page-id", "home", "--id", "root"];
  const entries = new Map(toolsList().map(t => [t.name, t.inputSchema]));
  // 検証内容：同名の要素や相対パスを含む引数列を生成する（When）
  const cases = [
    ["rename_node", { ...target, value: "ロゴ" }, ["node", "rename", ...base, "--value", "ロゴ"]],
    ["group_nodes", { ...target, memberIDs: ["two", "three"], name: "section" },
      ["node", "group", ...base, "--member", "two", "--member", "three", "--name", "section"]],
    ["ungroup_node", target, ["node", "ungroup", ...base]],
    ["insert_component_instance", { ...target, masterID: "master", component: "og-badge", position: "append" },
      ["node", "component", "insert", ...base, "--master", "master", "--component", "og-badge", "--position", "append"]],
    ["list_preview_engines", {}, ["engine", "list", "--json"]]
  ];
  for (const kind of ["page", "component"]) {
    const args = { projectPath, [kind + "ID"]: "demo" };
    const params = [projectPath, "--" + kind + "-id", "demo"];
    cases.push(
      ["rename_project_" + kind, { ...args, path: "docs/新しい名前.html" },
        ["project", kind, "rename", ...params, "--path", "docs/新しい名前.html"]],
      ["remove_project_" + kind, args, ["project", kind, "remove", ...params]],
      ["remove_project_" + kind, { ...args, deleteFile: true }, ["project", kind, "remove", ...params, "--delete-file"]]
    );
  }
  // 期待値：すべて公開スキーマどおりで、ファイル削除は明示したときに限定する（Then）
  for (const [name, args, command] of cases) {
    for (const key of Object.keys(args)) assert.ok(entries.get(name).properties[key], name + "/" + key);
    assert.deepEqual(commandForTool(name, args), command);
  }
});

test("preview conditions are opt-in and shared across screenshot scopes", () => {
  // コンディション：各種類のスクリーンショットを、既定条件と明示条件で比較する（Given）
  const flags = { theme: "dark", language: "ja", webFonts: true, details: true };
  const items = { screenshot_canvas: {}, screenshot_page: { pageID: "home" }, screenshot_node: { pageID: "home", id: "heading" } };
  for (const [name, target] of Object.entries(items)) {
    const args = { projectPath: "work.ogp", outputPath: "out.png", ...target };
    // 検証内容：CLI に渡されるフラグを調べる（When）
    const base = commandForTool(name, args);
    const explicit = commandForTool(name, { ...args, ...flags });
    // 期待値：既定時にネットワーク許可を追加せず、明示した条件がすべて伝わる（Then）
    assert.equal(base.includes("--web-fonts"), false);
    assert.ok(explicit.includes("--web-fonts") && explicit.includes("--details"));
    for (const key of ["theme", "language"]) assert.equal(explicit[explicit.indexOf("--" + key) + 1], flags[key]);
  }
});


test("inspect and edit one locale without losing empty translations or a conflict token", () => {
  // コンディション：一つのコンポーネントの翻訳キーと英語の空文字列を用意する（Given）
  const target = { projectPath: "current", componentID: "intro" };
  const options = { ...target, key: "demo.title", locale: "eng", value: "", expected: "fresh" };
  // 検証内容：照会、設定の作成、保存を共通 CLI に渡す（When）
  const inspect = commandForTool("inspect_i18n", { ...target, key: options.key });
  const create = commandForTool("recommend_i18n", { ...target, locales: "ja,eng" });
  const edit = commandForTool("set_i18n_resource", options);
  // 期待値：操作先、空欄と照合値を保ち、曖昧な対象は拒否する（Then）
  const selector = ["current", "--component-id", "intro"];
  assert.deepEqual(inspect, ["i18n", "inspect", ...selector, "--key", "demo.title", "--json"]);
  assert.deepEqual(create, ["i18n", "recommend", ...selector, "--locales", "ja,eng", "--json"]);
  assert.deepEqual(edit, ["i18n", "resource", "set", ...selector, "--locale", "eng",
    "--key", "demo.title", "--value", "", "--expected", "fresh", "--json"]);
  assert.throws(() => commandForTool("set_i18n_resource", { ...options, pageID: "intro" }));
  assert.throws(() => commandForTool("set_i18n_resource", { ...options, value: null }));
});
