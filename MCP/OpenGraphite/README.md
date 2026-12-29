# OpenGraphite MCP Server

This stdio server exposes OpenGraphite projects through the same Rust CLI that the desktop build uses. Project files stay on disk. Edits appear in open editors through file observation.

## Run

```bash
node MCP/OpenGraphite/server.mjs
```

Use Node.js for the server. It exchanges newline-delimited JSON-RPC messages and accepts Content-Length framing. On macOS it calls `Scripts/ogkiln`. On Windows it calls `build/Windows/ogkiln.exe` directly. Set `OPENGRAPHITE_OGKILN` to an absolute executable path to select another build.

The server accepts up to 256 MiB of CLI output per stream to preserve full CSS source traces. Use `get_node` or a filtered `query_nodes` when only part of a page is needed.

## Resources

- `opengraphite://contract/css`
- `opengraphite://project/sample`
- `opengraphite://project/current`
- `opengraphite://design-tokens/sample`
- `opengraphite://design-tokens/current`
- `opengraphite://pages/sample`
- `opengraphite://pages/current`
- `opengraphite://pages/sample/home/graph`
- `opengraphite://pages/sample/home/html`

## Tools

- `validate`
- `get_contract`
- `list_canvas_annotations`
- `get_canvas_annotation`
- `list_design_tokens`
- `set_design_token`
- `remove_design_token`
- `inspect_i18n`
- `recommend_i18n`
- `set_i18n_resource`
- `list_locale_typography`
- `set_locale_typography`
- `remove_locale_typography`
- `build_project`
- `add_project_page`
- `create_project_page`
- `place_project_page`
- `set_project_page_document_context`
- `add_project_component`
- `create_project_component`
- `place_project_component`
- `set_project_component_document_context`
- `remove_project_page`
- `rename_project_page`
- `remove_project_component`
- `rename_project_component`
- `list_preview_engines`
- `list_nodes`
- `screenshot_canvas`
- `screenshot_page`
- `screenshot_node`
- `query_nodes`
- `get_node`
- `adopt_node`
- `set_css_variable`
- `remove_css_variable`
- `set_node_attribute`
- `remove_node_attribute`
- `set_icon`
- `insert_icon`
- `set_text_content`
- `insert_html`
- `replace_node_html`
- `delete_node`
- `move_node`
- `copy_node`
- `rename_node`
- `group_nodes`
- `ungroup_node`
- `insert_component_instance`

`list_canvas_annotations` requires exactly one Chapter or Collection selector. `get_canvas_annotation` accepts a raw annotation ID plus its selector, or a self-contained `ogref:annotation:<pages|components>:<containerInternalID>:<annotationInternalID>`.

Use `inspect_i18n` with `projectPath`, either `pageID` or `componentID`, and a flat `key` to read a specific translation. The result distinguishes a missing key from an empty string. Pass the locale's `expected` value to `set_i18n_resource` with the same target, `key`, `locale` and `value` to reject stale edits. `recommend_i18n` creates missing entries for `locales` (e.g. `ja,eng`) and connects the standard runtime when no configuration was found. Dynamic or external paths are read-only.

`list_preview_engines` reports availability. Captures accept `engine` (`system` by default, `webkit` or `chromium` with an installed pack), `theme`, `language`, `webFonts` and `details`. Explicitly opt in to remote fonts and install packs separately. `screenshot_canvas` accepts either `chapterID` or `collectionID`, defaults to the first visible Chapter, and composites cards, references and annotations.

`list_nodes`, `query_nodes`, and `get_node` return annotation status, session/stable reference status, a source locator, and source-backed CSS layout/visibility resolution for ordinary DOM nodes. They do not force nodes into a single type: `capabilities` is a deterministic raw-value-sorted array of `drag-position`, `edit-control`, `edit-icon`, `edit-layout`, `edit-link`, `edit-media`, `edit-text`, `group`, `receive-children`, `reorder-flow`, and `ungroup`. `capabilityEvidence` contains the exact keys `isProjectResourceRoot`, `isNativeControl`, `isCustomElement`, `isLink`, `hasDirectText`, `hasElementChildren`, `hasMediaContent`, `hasSVGContent`, `hasMaskContent`, optional `ariaRole`, and optional `resolvedDisplay`. `query_nodes.capabilities` maps to repeatable `--capability` flags and requires all selected operations. `query_nodes.type` matches a literal `data-og-type` value returned as `legacyTypeHint`. The field has no effect on editing permissions.

`set_node_attribute` and `remove_node_attribute` accept contract-editable standard HTML attributes and retained OpenGraphite metadata only when the selected DOM tag/content model and operation capabilities support the target. A set with an empty string preserves a present empty attribute; only the explicit remove tool deletes the token. Contract-disallowed names return `disallowed-attribute`, and a semantic target mismatch returns `unsupported-node-capability`, both without writing.

Omit `bodyHTML` in `create_project_page` to start with a heading inside `main`. In `create_project_component`, omit it to generate a custom element with a heading and a default slot. Choose a valid component name such as `status-badge`.

`create_project_page` and `create_project_component` use the project CSS library by default. An explicit `stylesheet` is relative to the new HTML and must resolve inside the project. Both tools check the proposed document and companion CSS before writing. An unresolved stylesheet or unsupported selector returns `created: false` with diagnostics, including when `overwrite` is enabled.

Project, companion, readable local linked, and embedded stylesheets remain separate ASTs; linked/embedded sources follow document order, an unlinked project library is the first fallback, and an unlinked companion is the last. Existing inline styles remain HTML sources. Each trace candidate identifies `sourceID`, `sourceKind`, `sourceEditable`, `stylesheetOrder`, source-local `sourceOrder`, and `inherited`. Their optional `activeMediaQueries` string array is forwarded as repeatable `--active-media` conditions for `<link media>`, `<style media>`, and nested `@media`; omitted conditions are not guessed active. `layout` is derived from resolved `display` / `flex-direction` and UA defaults, while `hidden` reports the standard HTML source attribute separately from CSS `display` / `visibility`. App-only computed `content-visibility` and rendered-hidden state are not authored CLI values. Missing OpenGraphite annotation is valid and inspection never adopts it. `adopt_node` accepts exactly one inspected `reference`, `selector`, or `domPath` for dry-run and returns a unified source diff plus an apply-only proposal `targetReference`, even when the input node already has stable identity. The proposal pins the target source range/content hash, whole-document hash, and normalized `scope` / `displayID`. `apply:true` requires that returned reference with the same proposal parameters; ordinary graph session references, stale source, and changed parameters are rejected before writing.

Component masters are registered component resources whose hyphenated Custom Element host owns a direct standard `template`. Pages keep lightweight `<og-instance data-og-component="…">` references and assign light-DOM children through native named/default `slot` attributes. `OpenGraphite.runtime.js` clones the template into open Shadow DOM, while `build_project` emits the same tree as Declarative Shadow DOM. Both routes preserve slot fallback/order, host `variant`, `part`, nested components, and deterministic expansion without generating legacy component display attributes.

Placement-local preview state is written only by `place_project_component.previewPlacementMocks` to the component canvas `.ogp` `previewContext.placementMocks`. Use generic `host.<attribute>` fields such as `host.variant` / `host.aria-busy`, or `host.class` to add class tokens. Runtime resolution prefers the placement internal-ID entry, falls back to its display-ID entry when absent, and never merges both. The project runtime, App Canvas, and screenshot renderer temporarily project these values onto the generated clone's standard host attributes, classes, and ARIA so authored `:host(...)` CSS determines computed state. `data-og-*`, `on*`, `id`, `style`, `slot`, and `part` are protected from injection; source HTML and static builds remain unchanged.

Custom properties are resolved only after candidates from all stylesheet identities and inherited parent values are combined. A supported shorthand containing `var()` keeps its raw `authoredProperty` and value in the trace, then expands semantic longhand components after final substitution; an invalid expansion is node/property incomplete and read-only. CSS-wide identifier escapes are decoded only for semantics. `revert` / `revert-layer` retain the parent computed value for inherited properties, delegate non-inherited values to the HTML UA fallback, and remain node-level incomplete. The shared validator checks supported keyword, geometry, numeric/math, and grid-track grammars while keeping number, percentage, length, and length-percentage result types distinct. Invalid or unsupported authored values stay lossless, do not establish a resolved winner, and make that node/property incomplete. Syntactically valid `env()`, `anchor()`, and `anchor-size()` values also stay authored but remain headlessly unresolved and incomplete. An explicit invalid value, a top-level `;` that reaches another declaration, or top-level `!important` injection returns `invalid-css-property-value` with atomic no-write; an environment-dependent set is instead blocked as incomplete provenance when its postcondition cannot be resolved safely. For `hidden="until-found"`, authored `content-visibility:initial`, `unset`, or `visible` resolves to `visible` instead of the headless `hidden` fallback, without changing the `hidden` source intent.

Pass the same `activeMediaQueries` to `set_css_variable` or `remove_css_variable` after reviewing a responsive winner. MCP maps each condition to repeatable `--active-media`, so the shared Core keeps the winning media scope. Unreadable/external stylesheets, unresolved `@import`, malformed CSS, unsupported selectors, and source-wide unsupported layer/property rules set page/node `hasIncompleteCSSProvenance` with `incomplete-css-provenance`; inspection continues, but every CSS mutation returns `incomplete-css-provenance-write-blocked` without writing. A matching unevaluated conditional, an active-animation node in a graph containing keyframes, or a node with a headless-unresolved CSS-wide value is guarded only at that node/target; keyframes alone do not make a source incomplete. Such a write also reports `incomplete-css-node-provenance`; the page aggregate flag does not make unrelated complete nodes read-only.

Node style tools include project CSS in cascade resolution but never mutate the project's `cssLibrary`. A read-only project/linked/embedded winner can be set only through a safe node-scoped companion override with matching media scope and priority; an unsafe specificity override returns `css-specificity-override-unsafe`. Removing a winner that exists only in a read-only source returns `read-only-css-winner`; removing a longhand resolved from a shorthand returns `shorthand-css-removal-unsupported`; a failed winner postcondition returns `css-mutation-postcondition-failed`. Only the project-level design-token tools mutate the CSS library.

When a tool takes a node `id`, a complete `ogref:node` or `ogref:component-node` identifies the placement. Omit `pageID` and `componentID` or supply the matching selector. Conflicting selectors fail even for two placements of the same HTML file. Local IDs require an explicit selector.

For `id`, pass the `internalID` or `reference` from `query_nodes`. A session reference works with its `pageID` or `componentID` while its source matches. Query again after edits or a `stale-node-reference` diagnostic. To keep a stable reference across edits, review the diff from `adopt_node` and apply its `targetReference` explicitly.

Tool details and argument contracts are documented in
[`Docs/specs/OpenGraphiteMCP.md`](../../Docs/specs/OpenGraphiteMCP.md). The annotation schema and Sidecar contract are defined in [`Docs/specs/CanvasAnnotations.md`](../../Docs/specs/CanvasAnnotations.md).
