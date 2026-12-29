# OpenGraphite

OpenGraphite is a desktop design editor for HTML and CSS. Work directly on the files your website uses. The same Rust core powers the macOS app, the Windows x64 app, `ogkiln` and MCP. The app's own interface is an editable OpenGraphite project.

## Start here

- Choose **チュートリアル** on the Welcome screen for the sample project. Lesson 11 compares rendering engines. Lesson 12 edits the real toolbar.
- Choose **OpenGraphite のデザインを開く** to work on a personal copy of the app interface. To edit this checkout, explicitly open [AppUI/OpenGraphiteUI.ogp](AppUI/OpenGraphiteUI.ogp).
- Choose a page and then a layer. The Inspector edits the underlying HTML and CSS. A successful edit saves automatically. Use ⌘Z on macOS or Ctrl+Z on Windows for Undo.
- The interface always runs in the OS WebView, WKWebView on macOS and WebView2 on Windows. The Windows desktop needs the WebView2 Runtime. No separate browser or JavaScript runtime is needed for normal editing.

See the [architecture](Docs/Architecture.md), [Windows build and desktop checks](Windows/README.md) and [engine and performance verification](Docs/investigations/DesktopVerification.md).

## Preview the website

The [OpenGraphite website](https://masashi-desu.github.io/OpenGraphite/) and [technical reference](https://masashi-desu.github.io/OpenGraphite/docs.html) are hosted on GitHub Pages.

The sample project contains the website and editable tutorials. With Node.js 22+, npm and the [CLI build prerequisites](#build) available, run this from the repository root. No npm dependencies are required.

```bash
npm run pages
```

Open the `http://127.0.0.1:<port>/` URL printed in the terminal. The OS chooses a free port for each run. The server builds a fresh export with `ogkiln` and serves only that snapshot on your computer. Press Ctrl+C to stop it and run the command again after editing the source. On Windows, [build the Windows CLI](#windows-x64) first.

The public site includes the homepage, setup guide and a searchable technical reference. Open `/docs.html` and press **⌘K** or **Ctrl+K** to find a task, command or diagnostic. The CLI reference starts at `/docs.html#inspect` and uses an independent `Site.ogp` project. Choose **English** or append `?lang=eng` to a page URL. To open the tutorials, choose **チュートリアル** in the app and select **Tutorials** under Pages or Components.

To reuse a specific free port, run `npm run pages -- --port 8080`. To write the same three pages and their assets to a new or empty directory, run `npm run pages -- --output .temp/website`. Publish only that directory. The source tree and the full sample export from `ogkiln build` include the in-app exercises. When adding a website asset, update [the public file list](Scripts/pages.mjs) and check both languages.

## Publish the website

Push the reviewed commit to `dev` and wait for both CI jobs to pass. Then fast-forward `main` to that same commit with `git push origin HEAD:main`. An app version or build change also requires the [app release steps](#release-dmg) before pushing `main`.

For a push to `main`, CI compares the exported paths and SHA-256 checksums in `site.sha256` with the [published manifest](https://masashi-desu.github.io/OpenGraphite/site.sha256). It deploys the public export after all checks pass on first publication or when the output differs. A tutorial-only edit leaves the site unchanged. See the [publication checks and recovery steps](Docs/release/README_dev_main_github.md).

## Artifacts

- `Core/` contains the Rust workspace and C ABI.
- `App/Sources/Host` and `Windows/` contain the AppKit and Win32 hosts.
- `AppUI/` contains the authored screens, component masters and tokens. `Client/` binds behavior to these elements at build time.
- `Preview/` contains the optional engine catalog and control code. Engine downloads are separate from the application.
- `CSS/OpenGraphite.css`: distributable CSS library for project design tokens and narrowly scoped OpenGraphite affordances
- `OpenGraphite.contract.json`: machine-readable Web contract `1.0.0`, optional annotation/adoption policy, operation `capabilityPolicy`, editable CSS declarations and source ownership
- `public/OpenGraphite.runtime.js`: optional runtime that expands `<og-instance>` references into open Shadow DOM from registered Custom Element `<template>` masters
- `public/*.css`: companion CSS files that hold page-specific design values for same-named HTML files
- `Scripts/ogkiln`: CLI for repository-backed inspection, validation, and node-level HTML edits
- `MCP/OpenGraphite/server.mjs`: OpenGraphite MCP server backed by `ogkiln`
- `SampleProject/OpenGraphiteSample.ogp`: sample project file
- `public/index.html`, `downloads.html` and `docs.html` contain the homepage, setup instructions and technical reference.
- `project.yml`: XcodeGen source of truth
- `Docs/Architecture.md`: design notes
- [Historical Swift canvas measurements](Docs/investigations/CanvasPerformance.md)
- `Docs/specs/DesignPhilosophy.md`: design philosophy and decision principles
- `Docs/specs/SourceOfTruthContract.md`: cross-cutting source-of-truth contract for `data-og-*`, editable CSS declarations, runtime, preview, and resources
- `Docs/specs/CanvasAnnotations.md`: `.ogp`-only sticky-note, ink, Sidecar input, and agent-access contract
- `Docs/specs/CanvasObjectReferences.md`: `.ogp` canvas-level editable object-reference contract
- `Docs/specs/CanvasAids.md`: ruler, `.ogp` guide, grid, coordinate, and persistence contract
- `Docs/specs/AgentInterface.md`: CLI, MCP, JSON graph, and external-sync contract
- `Docs/rules/TutorialSynchronizationStandards.md`: required synchronization rule for user-facing feature changes and `Tutorials` sample resources

## Model

HTML is the canonical structure and reference document. The same-named companion CSS is the writable home for new node-scoped overrides, while inspection also respects authored project, linked, embedded, and inline CSS. OpenGraphite can inspect ordinary HTML without any OpenGraphite annotation:

```html
<main id="landing-page">
  <article class="hero-card">
    <h1>OpenGraphite</h1>
  </article>
</main>
```

When AI and people need a stable cross-session node reference, optional collaboration identity can be adopted explicitly:

```html
<HeroSection
  data-og-id="hero"
  data-og-internal-id="hero-node">
  <MainTitle data-og-id="title">
    OpenGraphite
  </MainTitle>
</HeroSection>
```

```css
[data-og-internal-id="hero-node"] {
  display: flex;
  flex-direction: column;
  gap: 32px;
  padding: 64px;
  border-radius: 24px;
}
```

OpenGraphite reads tag names, standard IDs, classes, attributes, DOM structure, and authored CSS as normal Web source. `data-og-id` and `data-og-internal-id` are optional AI-collaboration identity, not a loading requirement; retained `data-og-*` is limited to reference, binding, editing policy, or provenance that the standard Web implementation cannot reconstruct. Composite masters are hyphenated Custom Element hosts with a direct `<template>` in project `collections[].components[]`; pages keep the OpenGraphite-specific `<og-instance data-og-component>` reference while content projection and styling use standard named/default `slot`, host `variant`, `part`, Shadow DOM, and `::part()`. Relative `href` / `src` values inside a component template resolve against that component master source file in browser runtime, file Canvas preview, and screenshot rendering. The app inserts the master link and runtime script when you insert a component. In hand-written pages, include a `link` with `rel="opengraphite-components"` for each required master and load `OpenGraphite.runtime.js`. The browser runtime creates open Shadow DOM. Both validation and static build check whether the page can expand its component references into Declarative Shadow DOM. Component canvases can also contain `<og-placement>` nodes that reference another component node and display multiple preview states side by side while keeping edits synchronized to the source component. Placement-specific preview mocks live only in the `.ogp` canvas `previewContext.placementMocks`: `host.<attribute>` and `host.class` temporarily project standard host attributes, classes, and ARIA onto the generated preview clone, and project-authored `:host(...)` CSS determines its computed state without changing source HTML. The Sample project keeps code / preview / loading / collapsed examples synchronized with this contract.

Operations depend on the target's tag, content, ARIA semantics, authored CSS and rendering target. A graph reports `capabilities` and `capabilityEvidence`. The optional `--type` query only matches a literal `data-og-type` attribute. It grants no editing permissions.

Nodes without a unique `data-og-internal-id` appear in Canvas, Layers, Inspector, CLI, and MCP inspection with session-scoped references; a partial annotation that already has a unique internal ID can be stable. Existing standard `id` and safe selectors are preferred. Opening, previewing, validating, building, or saving without edits never adds OpenGraphite attributes. A stable reference is added only through explicit adoption, which first returns a dry-run and unified source diff. Its apply-only proposal reference binds the target locator, whole-document hash, and normalized scope/display ID; apply rejects graph session references, changed source, and changed proposal parameters. Missing annotation is valid; duplicate identity that exists and broken persisted references remain diagnostics.

Page themes use standard `background` and `color` declarations on the document or page root. Shared values can use project-defined CSS Custom Properties such as `--color-accent`; OpenGraphite exposes their values and dependencies without reserving token names or theme meanings.

Locale typography uses a standard root `font-family`, same-scope `:lang(<BCP47>)` rules, CSS inheritance, and element-level overrides. Preview changes only the clone's standard `lang` / `dir`, while the Inspector keeps authored selector provenance separate from the WebKit computed font.

Media rendering values live on the actual Web elements: `object-fit` on `img` / `video`, `stroke-width` on SVG, and `mask-image` / `-webkit-mask-image` on a mask child. Icon library, name, and source annotations remain optional provenance on the wrapper.

Persistent flips use the standard individual `scale` property: `scale: -1 1` flips horizontally and `scale: 1 -1` flips vertically. Authored `scale`, `rotate`, `transform`, and `transform-origin` remain independent standard CSS declarations and compose according to the browser's transform model. Drag and reorder previews use session-only `translate` or the Web Animations API and never overwrite those authored declarations or persist to source.

Layout and visibility also remain standard Web source. Flex, Grid, Block, and mixed flow/positioned layouts are derived from `display`, `flex-direction`, grid properties, and each child's `position`/inset declarations; responsive results follow authored `@media` rules. Persistent HTML hiding uses `hidden`, while authored `display` and `visibility` remain CSS declarations with their source provenance. `data-og-text-source` remains optional binding metadata but never selects text wrapping; projects set `overflow-wrap` in ordinary CSS.

The Rust parser keeps source ranges and cascade provenance for the library, companion CSS, linked local sheets, embedded style blocks and inline declarations. A browser measurement is displayed separately. Ambiguous or unsupported cascade conditions block unsafe writes. An edit to a shared project definition creates a local override when it can be resolved safely. A direct edit to an existing companion declaration can affect every matching element.

Creation, project validation and page inspection resolve CSS under the same `repositoryRoot`. OpenGraphite checks the generated HTML and its proposed companion CSS together before saving. A missing library, unreadable stylesheet or unsupported selector stops creation. Standalone HTML inspection stays within the document directory. Renaming a page or component in the app keeps its companion stylesheet and references in sync, including when the same HTML file is used by multiple cards. For an existing `public` tree, the app and CLI supply a missing `CSS/OpenGraphite.css` without registering or replacing existing pages.

In the font picker, applying a Google Fonts selection saves validated `@font-face` definitions in `assets/fonts` under the HTML root. The page links to that local CSS. Validation and build work offline. Rendering still downloads the required font files from `fonts.gstatic.com`. For other providers, link a readable CSS file inside the project.

Editor-only sticky notes and ink live in `chapters[].annotations[]` or `collections[].annotations[]` in the `.ogp`. They render in front of the HTML cards, support pen, eraser, and lasso multi-selection tools, can be read through the CLI/MCP interface, and are intentionally excluded from source HTML, CSS, browser runtime, and build output.

Canvas-level editable object references live in `chapters[].references[]` or `collections[].references[]`. A Pages or Components canvas can reference any non-page-root node through its typed `ogref:node` or `ogref:component-node` ID, including a node from the other segment. The placement remains a top-level editor viewport while edits write through to the referenced HTML and companion CSS; it never nests a clone inside another HTML object. The referenced element’s measured border box is scaled uniformly into the saved maximum bounds, while the card body, selection chrome, hit area, and displayed dimensions shrink to the actual rendered footprint instead of exposing unused bounds as object whitespace. Focused references suppress the source page's root document scrolling and scroll indicators while preserving explicit overflow scrolling inside the referenced subtree. Placement add, move, and delete operations, plus HTML and companion-CSS edits made through a reference viewport, participate in the same conflict-safe Undo / Redo timeline as other editor changes.

Ruler, guide and grid visibility are local preferences. Guide positions belong to `guides[]` in the selected chapter or collection. Session selection, engine choice, computed values, temporary hover effects and history stay out of the authored files.

New projects use Web contract `1.0.0`. OpenGraphite reads the current project format only. It has no format conversion command. Ordinary HTML with no OpenGraphite annotations is supported. Use `node adopt` to add a stable reference to a selected element after reviewing the proposed edit.

## Build

For the Rust CLI and the Windows host, use the [development branch](https://github.com/Masashi-desu/OpenGraphite/tree/dev). For a fresh checkout, run `git clone --branch dev https://github.com/Masashi-desu/OpenGraphite.git`, then `cd OpenGraphite`.

Install stable Rust (edition 2024, at least 1.90), Python 3.9+ and the platform build tools. Node.js and jq are used for development checks. The command-line editor builds independently with `cargo build --locked --manifest-path Core/Cargo.toml -p ogkiln`.

### macOS

Use Xcode with Swift Testing, XcodeGen, and the macOS 14+ SDK. `project.yml` is the sole XcodeGen source. Generate the Xcode project before opening it in Xcode. Install both Rust macOS targets when building a universal release.

```bash
brew install xcodegen jq
./Scripts/build.sh
./script/build_and_run.sh
```

### Windows x64

Use the Visual Studio x64 Native Tools Command Prompt with the C++ desktop workload, Windows SDK and Rust MSVC target. The app, CLI, capture helper and WebView2 loader are staged together in `build/Windows`.

```bat
python -B Windows\build.py --zip --test-tools
python -B Windows\verify.py --desktop
```

On a Mac, install the `x86_64-pc-windows-gnu` Rust target and run `python3 -B Windows/build.py --zip --test-tools`. This verifies the PE files and distribution contents. The [Windows test guide](Windows/README.md) separates cross-compilation, command-line execution and real WebView2 desktop tests.

## Test

```bash
cargo test --locked --workspace --manifest-path Core/Cargo.toml
node --test Tests/Client/*.test.mjs MCP/OpenGraphite/server.test.mjs
```

Rust tests cover the source model, renderer inputs, storage and C ABI. Swift Testing exercises the real hidden macOS WebViews. Client and MCP tests use Node's test runner. See [Testing standards](Docs/rules/TestingStandards.md).

## Quality Gate

Run the complete gate before completing code or project configuration changes. Save open work first. The macOS harness closes running OpenGraphite processes.

```bash
./Scripts/quality_gate.sh
```

The gate checks Rust formatting, Clippy and tests, regenerates the Xcode project, runs the host tests, and builds the CLI and native screenshot helper. Both sample projects must validate with zero diagnostics. The gate checks tutorial synchronization, MCP and client behavior, static export, screenshots and a deterministic rebuild of the bundled UI. It also verifies the published reference examples in a new project, including the HTML and CSS, CLI commands, MCP arguments and component slots. `./Scripts/test.sh` calls the same gate.

To include already installed packs, set `OG_TEST_PREVIEW` to the absolute path of the `Preview` directory containing both verified engines. The gate copies it into temporary storage. The normal gate works with neither pack installed.

## Preview engines

The toolbar's engine menu controls the canvas, independently of Normal, Flow and Focus. Choose **システム** for the OS WebView. Install WebKit or Chromium in Settings only when needed. The optional engines use a verified Playwright driver and separate browser processes. The menu displays the actual version. A missing pack, startup failure or disconnected worker is reported explicitly. Returning to System stops the worker.

Engine choice is local to each editor window. An additional engine renders pixels and measurements for the canvas. Use interaction mode for page clicks, keyboard input and sampled frames of running videos and CSS animations. Only the active visible page requests successive frames. For smooth native playback, choose System. Use the system engine for inline text editing. A WebKit pack and the system WebView can differ even on macOS.

```bash
./Scripts/ogkiln engine list --json
./Scripts/ogkiln engine install --engine webkit
./Scripts/ogkiln engine install --engine chromium
./Scripts/ogkiln screenshot page SampleProject/OpenGraphiteSample.ogp --page-id tutorial-preview-engines --width 720 --height 900 --engine webkit --details --output /tmp/preview.png --json
python3 -B Scripts/verify_previews.py
./Scripts/ogkiln engine remove --engine webkit
```

Omit `--engine` for system rendering. The `--theme`, `--language` and `--web-fonts` flags apply only to that capture. The full preview check runs the 12 page tutorials at 1180 and 720 CSS pixels on all three engines. Use `--engine system` for an offline system-only run.

## Tutorial Synchronization

User-observable feature additions, changes, and removals must update the corresponding `Tutorials` learning canvas in the same change. Prefer updating the most specific existing lesson. Add a new lesson when the feature introduces an independent user goal or workflow. Keep page lessons under `public/tutorial-*.html`, component lessons under `public/_components/tutorial-components-*.html`, and register each lesson with its same-named companion CSS in the Sample `.ogp`. Keep the in-app lesson order, links and translations in sync. Exclude the lessons and their dedicated resources from the website.

Editor-only teaching examples must keep their normal ownership: sticky notes and ink in `.ogp` `annotations[]`, Guide positions in `.ogp` `guides[]`, and preview mocks in the target canvas `previewContext`. Do not duplicate them into tutorial HTML or CSS.

The complete scope, exceptions, workflow, and completion criteria are defined in `Docs/rules/TutorialSynchronizationStandards.md`. Run the structural check directly with:

```bash
./Scripts/validate_tutorial_sync.sh
```

## Agent Interface

Use `./Scripts/ogkiln` from the repository root on macOS. On Windows, use `build\Windows\ogkiln.exe` and adapt the shell syntax. The CLI edits pages and components registered in a `.ogp`. Pass an explicit path for repeatable runs. `current` resolves the last project opened by the app.

Create a temporary site, register its first custom page and change the heading. The `node query` result includes the `internalID` used for editing and the CSS declarations in `cssSourceTrace`.

```bash
WORK=$(mktemp -d)
PROJECT="$WORK/Site.ogp"
./Scripts/ogkiln project create --root "$WORK" --output "$PROJECT" --json
./Scripts/ogkiln project page create "$PROJECT" --page-id about --path about.html \
  --title About --body-html '<main><h1 data-og-internal-id="title01">About</h1></main>' --json
./Scripts/ogkiln node query "$PROJECT" --page-id about --tag h1 --json
./Scripts/ogkiln node style set "$PROJECT" --page-id about --id title01 \
  --var font-size --value 32px --json
./Scripts/ogkiln node text set "$PROJECT" --page-id about --id title01 --value 'About us' --json
./Scripts/ogkiln validate "$PROJECT" --json
./Scripts/ogkiln screenshot page "$PROJECT" --page-id about \
  --width 720 --height 900 --full-page --output "$WORK/about.png" --json
./Scripts/ogkiln build "$PROJECT" --output "$WORK/dist" --json
printf '%s\n' "$WORK"
```

In the printed directory, compare `about.png` with `public/about.html` and `public/about.css`. The exported files are in `dist/`. A successful edit writes immediately. For an element without an internal ID, pass the current `reference` with its page or component ID and query again after editing. To keep the same reference across edits, inspect the diff from `node adopt --dry-run` and pass its `targetReference` to `node adopt --apply`. Only `node adopt` supports `--dry-run`. An unsupported option exits with status 2 before the command runs.

For a full `ogref:node:…` or `ogref:component-node:…` in `--id`, the CLI can resolve the placement directly. A separate page or component selector must match that reference. See the [CLI reference](Docs/specs/OgkilnCLI.md) and [working examples](Docs/specs/AgentInterface.md#edit-operations).

Use the same repeatable `--active-media` conditions for graph inspection and `node style set/remove`; MCP exposes the equivalent `activeMediaQueries` array on list/query/get and `set_css_variable` / `remove_css_variable`. Page/node payloads expose `hasIncompleteCSSProvenance`; source-wide incompleteness blocks all style mutation, while node-level conditional/animation/CSS-wide incompleteness blocks only that target. A blocked write returns `incomplete-css-provenance-write-blocked` without writing, with `incomplete-css-node-provenance` also identifying a node-level guard. Direct inline/companion winners can be minimally updated, while a read-only project/linked/embedded winner can only receive a safe companion override; an unsafe specificity override returns `css-specificity-override-unsafe`. Removing a winner that exists only in a read-only source returns `read-only-css-winner`, removing a longhand resolved from a shorthand returns `shorthand-css-removal-unsupported`, and a failed winner verification returns `css-mutation-postcondition-failed`. Only `design-token set/remove` and the corresponding MCP tools mutate the project `cssLibrary`.

`node query --capability <name>` is repeatable and uses all-match semantics. `--type <hint>` matches a literal `data-og-type` attribute. Use `--capability` to filter by supported operations.

`node attr set/remove` accepts only `OpenGraphite.contract.json` `editableAttributes` on a DOM target whose standard tag/content model and operation capabilities support that attribute. This includes standard HTML attributes such as `hidden`, `href`, `target`, `aria-label`, `value`, `src`, and `alt`, as well as retained OpenGraphite metadata; it is not a `data-og-*`-only interface. Setting `--value ''` preserves a present empty attribute, while only explicit `node attr remove` deletes the attribute token. A disallowed contract name returns `disallowed-attribute`, and a name that is not valid for the selected semantic target returns `unsupported-node-capability`; both are atomic no-write results.

`project create` creates a new `.ogp` at `--output` and uses `--root` as the project root for `public` and `CSS` resources. If `public` does not exist, it seeds `public/index.html`, `public/index.css`, `CSS/OpenGraphite.css`, and a `home` page entry. If `public` already exists, it leaves existing HTML unregistered and creates an empty Chapter manifest while copying `CSS/OpenGraphite.css` when missing.

`ogkiln build` expands component instances into static Pages HTML, removes the runtime/component source links from the output, and copies `OpenGraphite.css`, companion CSS, and non-HTML public assets into the output directory. The input `.ogp` manifest is editor-only and is not copied; its canvas annotations, guides, and canvas object references are not injected into generated HTML or CSS.

`ogkiln screenshot canvas` accepts either `--chapter-id` or `--collection-id` to composite that container's visible HTML cards and `.ogp` annotations; with neither selector it uses the first Chapter that is visible in the Sidebar, and requires an explicit selector when every Chapter is hidden.

The OpenGraphite MCP server exposes the same repository-backed operations over stdio:

```bash
node MCP/OpenGraphite/server.mjs
```

## Run

For local app launch from Codex or a terminal:

```bash
./script/build_and_run.sh
```

Useful modes:

```bash
./script/build_and_run.sh --verify
./script/build_and_run.sh --logs
```

## Release DMG

This repository includes the local DMG/notarization workflow adapted from
[My-Swift-Project-template](https://github.com/Masashi-desu/My-Swift-Project-template).

Application releases use `project.yml` as the version source of truth. The
current app version is `0.1.0(1)`, represented as `MARKETING_VERSION: 0.1.0`
and `CURRENT_PROJECT_VERSION: 1`.

For an app release, increment `CURRENT_PROJECT_VERSION` by one on `dev`. Create
the signed and notarized DMG locally and upload it to GitHub Releases for that
commit. Keep the DMG out of Git. On a push to `main`, CI verifies the tag,
published release and DMG asset whenever the app version or build changes.
An unchanged version and build allow a source update without a new release.

Create a local release configuration:

```bash
cp .env.example .env
```

Then edit `.env` for your Developer ID / notarization credentials.

Commit the release changes on `dev`, push `dev`, and wait for CI to pass. Then
build the local DMG:

```bash
./Scripts/release_dmg.zsh --output-dir dist
```

Create the GitHub Release from the `dev` commit and upload the local DMG:

```bash
./Scripts/release/github/publish_local_release.sh
```

After the release is created, publish the same commit to `main`:

```bash
git push origin HEAD:main
```

CI does not rebuild, sign, notarize, or upload the DMG.

For local DMG creation without notarization, install `create-dmg`, set
`CODESIGN_IDENTITY="-"` and `CODESIGN_ENTITLEMENTS=""` in `.env`, then run:

```bash
./Scripts/release_dmg.zsh --skip-notarize
```

Details are documented in `Docs/release/README_local_DMG.md`.

## Sample and interface projects

The registered sample contains the public site, twelve page tutorials and three component tutorials. It uses the repository's `public/` and `CSS/` trees. [SampleProject/OpenGraphiteSample.ogp](SampleProject/OpenGraphiteSample.ogp) opens the repository originals.

`AppUI/OpenGraphiteUI.ogp` defines Welcome, Editor and Settings plus reusable masters. Edit `engine-picker.html` in Components, select the picker root, change `gap` from 4px to 8px, and open the design preview. Check the toolbar, undo and rebuild. `Scripts/build_client.py` compiles the same sources into both desktop packages using the Rust CLI. Previewing an edited interface never grants its HTML access to file commands.

The Welcome shortcuts copy bundled examples into the per-version `Examples` directory in the application's data folder. Reopening a shortcut retains edits to the copy. Files in this checkout and installed product resources stay unchanged. The application data folder is `~/Library/Application Support/OpenGraphite` on macOS and `%LOCALAPPDATA%\OpenGraphite` on Windows. An absolute `OPENGRAPHITE_STATE_HOME` isolates developer runs.

## Current Editor Features

- Project creation, page and component registration, shared placements, file rename, canvas placement and visibility controls
- Normal, Flow and Focus, typed object references, synchronized previews and nested page scrolling
- Layers, direct text editing with IME, selection handles, multi-edit, grouping, reordering, copy and undoable history
- Editable sticky notes, pressure-sensitive ink, lasso selection, partial erase, rulers, guides and grid
- Authored CSS, source and computed values, component slots, media and icon targets, responsive declarations and animation timelines
- Drag numeric labels to adjust values. Use Shift for coarse steps or Option / Alt for fine steps. Use the adjacent detail button for supported shorthand values. Complex CSS stays available as source text.
- Project tokens, locale-specific typography, local fonts and explicit remote font loading

## Standalone HTML

Use [the local website preview](#preview-the-website) to check the published HTML over HTTP. Browsers can restrict component and translation requests from `file:` URLs.

## Development Rules

- Swift document comment guidance: `Docs/rules/DocumentCommentStandards.md`
- Swift Testing guidance: `Docs/rules/TestingStandards.md`
- Design philosophy: `Docs/specs/DesignPhilosophy.md`
- Source-of-truth contract: `Docs/specs/SourceOfTruthContract.md`
- Canvas annotation contract: `Docs/specs/CanvasAnnotations.md`
- Canvas object-reference contract: `Docs/specs/CanvasObjectReferences.md`
- Operations TODO governance: `Docs/operations/TODO/GOVERNANCE.md`
