# ogkiln CLI Specification

`ogkiln` は [Rust の共通コア](../../Core/og-core/) と同じ保存経路を使います。Mac の開発用入口は `./Scripts/ogkiln`、Windows は `build\Windows\ogkiln.exe` です。利用可能な引数は `ogkiln --help` で確認できます。

## Principles

- コマンドごとに引数を検査する。未対応のオプションは処理前に終了コード 2 で拒否する。たとえば `node query --selector` で絞り込むことはできない。`--id-contains`、`--tag`、`--text-contains`、`--capability` などのフィルターを使う。
- `--dry-run` は `node adopt` 専用で、`--apply` と同時には指定できない。通常の編集は成功時に保存する。変更を試すには [.ogp と資源をまとめてコピーする](../../README.md#agent-interface)。
- `--value --dry-run` や `--value --json` は値が欠けているため、保存前にエラーになる。フラグ名そのものを本文にする場合は `--value=--dry-run` のように `=` でつなぐ。`--var --accent` のような CSS カスタムプロパティは従来どおり指定できる。
- 値を繰り返し指定できるのは `--active-media`、`--capability`、`--member`、`--preview-mock`、`--preview-placement-mock`。同じ操作で `--id` などを二度指定した場合や、本文を直接指定しながらファイルも指定した場合は、書き込み前に終了コード 2 で停止する。
- `.ogp` は編集対象資源の可視リストであり、`ogkiln` は `.ogp` を経由しない HTML 書き込みを行わない。
- `projectPath` は `.ogp` のパスまたは `current`。`current` はアプリが最後に開いたプロジェクトを利用者領域の `current-project.json` から解決する。自動試験は明示的なパスと独立した `OPENGRAPHITE_STATE_HOME` を使う。
- `.ogp` にない既存 HTML を編集したい場合は、先に `project page add` または `project component add` で可視リストに追加する。
- 新規 HTML を配置したい場合は、`project page create` または `project component create` で HTML 作成と `.ogp` 登録を一体で行う。
- page は `--page-id`、component は `--component-id` で指定する。一意な `data-og-internal-id` を持つ node は raw internal ID または stable `ogref:node` / `ogref:component-node`、内部 ID のない要素は graph が返した現在の session reference で参照・編集する。annotation statusとstabilityは独立しており、partial annotationでもinternal IDがあればstableである。`--id` に完全な typed node reference を渡すと、グループと配置を解決できる。別の配置を同時に指定すると、対象 HTML が同じでも編集や撮影を拒否する。raw ID、session reference、selector、DOM path は `--page-id` / `--component-id` の一方を必要とし、両方の同時指定は invalid である。
- write operation は書き込み前に candidate HTML / companion CSS を validation し、`error` diagnostic がある場合はファイルを書き換えない。
- 選択、ドラッグ、検証用エンジンの情報は正本に永続化しない。現行のプロジェクト形式を読み書きする。
- `data-og-id` / `data-og-internal-id` は inspection の必須条件ではない。`page graph`、`node query/get`、`validate`、`build` は標準 HTML をそのまま読み、annotation を自動追加しない。旧 `data-og-type` も任意のlegacy hintとして読むだけで、新規sourceへ生成しない。
- `annotation list|get` は `.ogp` 注釈の読み取り専用操作であり、HTML / CSS を更新しない。
- 出力は JSON を基本とし、MCP server はこの JSON をそのまま tool result として返せる。

## Project Commands

```bash
ogkiln contract get --json
ogkiln project current --json
ogkiln project create --root <project-root> --output <project.ogp> --json
ogkiln project inspect <project.ogp|current> --json
ogkiln validate <project.ogp|current> --json
ogkiln build <project.ogp|current> --output <dir> [--product-ui]
```

コマンド単独でプロジェクトを扱う場合は `.ogp` のパスを明示する。`project current` はアプリが記録したプロジェクトの情報を返す。

`project inspect` の Chapter / Collection summary は、各キャンバスに保存された `.ogp` 注釈数を `annotationCount`、Guide 数を `guideCount`、Canvas Object Reference 配置数を `referenceCount` として返す。参照配置の write command は提供しない。

`project create` は `--root` で指定した project root を HTML/CSS の解決基準とし、`--output` で指定した場所に新規 `.ogp` を作成する。`--output` に `.ogp` 拡張子がない場合は補完する。`.ogp` の配置ディレクトリと project root が異なる場合は、`.ogp` から見た相対 `repositoryRoot` を保存する。project root に `public` がない場合は `public/index.html`、`public/index.css`、`CSS/OpenGraphite.css` と `home` page entry を作る。既存 `public` がある場合は HTML を自動登録せず空 Chapter の manifest を作り、`CSS/OpenGraphite.css` がなければ CLI が解決した seed をコピーする。

`validate` は登録したページの部品をメモリー上で展開し、`build` と同じ参照先や入れ子を検査する。成果物や注釈は作成しない。原稿には各マスターに対する `<link rel="opengraphite-components" href="…">` が必要で、アプリで部品を挿入すると追加される。定義がない場合は `missing-component-master`、展開の循環や深さの制限は `component-expansion-cycle`、リンク先の読み取り失敗などは `component-build-failed` を確認する。ページから同じ部品をスロットに渡しても循環にはならない。マスターの定義が自分自身を参照する場合や、スロットを含めて 32 階層を超える場合は展開を中止する。

`build`はPages HTML内の`<og-instance data-og-component>`を、Collection内component HTMLに登録された`data-og-component`付きhyphenated Custom Elementとその直下`template`から展開し、指定出力ディレクトリへ静的HTMLを生成する。templateには`shadowrootmode="open"` / `shadowrootclonable` / `shadowrootserializable`を付け、named/default slotのlight DOM、host `variant`、`part`、nested componentをbrowser runtimeと同じsourceからDeclarative Shadow DOMとして保持する。最大深さは32で、循環は`component-expansion-cycle` errorになる。同一入力の2回buildはbyte一致する。component CollectionのHTMLとruntime scriptは公開pageとして出力せず、OpenGraphite.css、companion CSS、`htmlRoot`配下の非HTML静的assetは出力先へコピーする。ただしeditor-onlyの入力`.ogp` manifestはassetとしてコピーしない。Pages HTMLのOpenGraphite.css参照は、出力先内のCSSを指す相対pathへ書き換える。`chapters[].annotations` / `collections[].annotations`はbuild入力として無視し、付箋本文、色、stroke、annotation IDを生成HTML / CSSへ注入しない。`references[]`も参照clone、typed ID、frameを生成物へ注入しない。

`og-instance` の `id`、`class`、`slot`、`lang`、`aria-*`、`data-*`、真偽属性などは生成したホストに引き継ぐ。識別用の `data-og-component`、`data-og-id`、`data-og-internal-id` は部品展開の規則に従う。通常の属性は空文字も含めてインスタンス側を優先し、`style` は部品の宣言にインスタンスの宣言を続ける。ページ側で上書きした URL はページを基準に保つ。

静的出力では `base` を基準にローカル参照を解決し、コンポーネントと CSS のファイル名に含まれる予約文字を URL 用に符号化する。テンプレートの参照先をページ基準に変換する際も、クエリとフラグメントを保持する。

出力先ですでに存在するファイルのうち、今回の生成対象に含まれないものは削除しない。公開前には新しい空のフォルダにビルドし、JSON の `pages` と `assets` の `outputPath` を確認する。同じ原稿を共有する言語別の配置は同じファイルに出力される。

## 製品 UI の生成

`ogkiln build AppUI/OpenGraphiteUI.ogp --product-ui --output <dir>` は製品固有の必須操作と依存資源も検査する。通常の静的出力とは別の用途で、配布時は `Scripts/build_client.py` から呼び出す。生成物を直接編集せず、`AppUI` の HTML、同名 CSS、共有部品を変更する。


## Page Management

`project page create` と `project component create` では `--body-file` と `--body-html` の一方を指定できる。両方を省略すると、ページには `main` とタイトルを表示する `h1`、部品には Custom Element のホストと `template`、見出し、既定の `slot` を生成する。部品の ID には `status-badge` のようなハイフンを含む有効な名前を使う。どちらも同名の CSS を作成する。

`project page create` と `project component create` の `--stylesheet` は、生成先 HTML から解決できるプロジェクト内の CSS を指定する。省略すると `cssLibrary` への相対 URL を生成する。本文の `style` と `link` も保存前に検査する。参照不能な CSS、未対応のセレクターなどで出典が確定しない場合は `created: false`、終了コード 1 となり、`--overwrite` でも既存ファイルを保持する。`--overwrite` の対象は未登録のファイルに限る。別名でも登録済みの HTML や同名 CSS と同じ保存先なら作成を拒否する。`validate` は登録リソースすべてで同じ repository root を使う。警告だけなら `valid` は true のため、警告の有無は `diagnostics` を確認する。

```bash
ogkiln project page add <project.ogp|current> [--chapter-id <chapter-id>] --page-id <page-id> --path <html-path> [--x <n>] [--y <n>] [--width <n>] [--height <n>] [--allow-duplicate-path]
ogkiln project page create <project.ogp|current> [--chapter-id <chapter-id>] --page-id <page-id> --path <html-path> --title <title> [--body-file <body.html> | --body-html <body-html>] [--lang <lang>] [--stylesheet <path>] [--overwrite]
ogkiln project page place <project.ogp|current> --page-id <page-id> [--name <name>] [--x <n>] [--y <n>] [--width <n>] [--height <n>] [--preview-mock <key=value>] [--preview-placement-mock <placement-id:key=value>]
ogkiln project page document <project.ogp|current> --page-id <page-id> [--lang-source <literal|binding>] [--lang <lang>] [--lang-field <field>] [--dir-source <literal|auto|binding>] [--dir <ltr|rtl|auto>] [--dir-field <field>]
ogkiln project page rename <project.ogp|current> --page-id <page-id> --path <new-path>
ogkiln project page remove <project.ogp|current> --page-id <page-id> [--delete-file]
```

`--path` は `.ogp` の `htmlRoot` から見た相対 HTML path であり、絶対 path、`..`、HTML 以外の拡張子は受け付けない。これにより、ユーザーが `.ogp` で認知できない資源が編集対象になることを避ける。

`project page add` は既存 HTML を Chapter の `pages[]` に追加する。`add` と `create` は `--chapter-id` で登録先を指定でき、省略時は既定の Chapter を使う。通常は同じ HTML path の重複登録を拒否するが、同じ正本 HTML を別 preview context で並べたい場合だけ `--allow-duplicate-path` を指定できる。`project page create` は HTML ファイルを作成してから同じ操作内で選択した Chapter の `pages[]` に登録する。`canvas` は `--x`、`--y`、`--width`、`--height` で指定し、省略時は `0,0,1440,1200` になる。`project page place` の `--name` はフロー解決用の canvas 配置名を更新し、省略時は既存値を維持する。空文字または空白だけを指定すると名前なしとして保存する。`--preview-mock key=value` は実装が参照する任意の runtime Mock State を `.ogp` の canvas metadata へ保存する。空文字 override は `--preview-mock key=` と指定する。component placement は Chapter / Pages に配置できないため、placement-local な標準 host state の更新は `project component place --preview-placement-mock <placement-id:host.attribute=value>` で行う。

`project page document` は HTML 正本の `<html>` attribute と OpenGraphite metadata を更新する。`--lang-source literal` は `lang` を literal 値として保存し、`--lang-source binding` は `lang` に fallback 値を残したまま `data-og-lang-source="binding"` と `data-og-lang-field` を保存する。`--dir-source literal` は `dir` を literal 値として保存し、`--dir-source auto` は `data-og-dir-source="auto"` を保存して preview/runtime で resolved lang から `ltr` / `rtl` を推定する。`--dir-source binding` は `dir` に fallback 値を残し、`data-og-dir-field` を保存する。変数名を `lang` / `dir` 属性へ直接保存してはならない。

## Component Management

```bash
ogkiln project component add <project.ogp|current> [--collection-id <collection-id>] --component-id <component-id> --path <html-path> [--x <n>] [--y <n>] [--width <n>] [--height <n>]
ogkiln project component create <project.ogp|current> [--collection-id <collection-id>] --component-id <component-id> --path <html-path> --title <title> [--body-file <body.html> | --body-html <body-html>] [--lang <lang>] [--stylesheet <path>] [--overwrite]
ogkiln project component place <project.ogp|current> --component-id <component-id> [--name <name>] [--x <n>] [--y <n>] [--width <n>] [--height <n>] [--preview-mock <key=value>] [--preview-placement-mock <placement-id:key=value>]
ogkiln project component document <project.ogp|current> --component-id <component-id> [--lang-source <literal|binding>] [--lang <lang>] [--lang-field <field>] [--dir-source <literal|auto|binding>] [--dir <ltr|rtl|auto>] [--dir-field <field>]
ogkiln project component rename <project.ogp|current> --component-id <component-id> --path <new-path>
ogkiln project component remove <project.ogp|current> --component-id <component-id> [--delete-file]
```

Components は Collection ごとに component master を置く asset canvas として扱う。`project component add/create` は `.ogp` の `collections[].components[]` を更新し、`--collection-id` で登録先 Collection を指定できる。未指定時は先頭または既定 Collection を使う。node edit 系コマンドは `--component-id` で Components HTML を直接編集できる。`canvas` の省略値は `0,0,960,900` である。`project component place` の `--name` はフロー解決用の canvas 配置名を更新し、省略時は既存値を維持する。空文字または空白だけを指定すると名前なしとして保存する。`--preview-mock key=value` は canvas 全体の runtime Mock State を更新する。空文字 override は `--preview-mock key=` と指定する。`--preview-placement-mock placement-id:key=value` は component canvas 内の placement preview 用に `.ogp` の `previewContext.placementMocks` を部分更新する。placement ID は `data-og-internal-id` を指定するのが正本で、runtime はその entry がなければ `data-og-id` へ fallback し、両方を merge しない。標準状態は `host.variant=preview`、`host.class=is-loading`、`host.aria-busy=true` のような汎用 field で表し、HTML 正本へ状態属性を書かない。`project component document` は page と同じルールで component HTML 正本の document attribute と metadata を更新する。

Pages と Components の HTML には、`htmlRoot` 以下で親ディレクトリも含めてリンクを経由しない実ファイルのパスを指定する。`rename` は同一ファイルの全配置、同名 CSS、登録済み資源のリンクを更新する。`remove` の既定では登録と対応する参照を取り除く。`--delete-file` を明示し、別の配置が同じ原稿を参照していないときに限り、実ファイルと同名 CSS を削除する。同名 CSS がシンボリックリンクなら、改名と実ファイル削除を拒否し、登録を含めた元の状態を保つ。

## Annotation Read Commands

```bash
ogkiln annotation list <project.ogp|current> --chapter-id <chapter-id> --json
ogkiln annotation list <project.ogp|current> --collection-id <collection-id> --json
ogkiln annotation get <project.ogp|current> --chapter-id <chapter-id> --id <annotation-id> --json
ogkiln annotation get <project.ogp|current> --collection-id <collection-id> --id <annotation-id> --json
ogkiln annotation get <project.ogp|current> --id <ogref-annotation-id> --json
```

`annotation list` は `--chapter-id` または `--collection-id` のどちらか一方を必須とする。selector は表示 ID、内部 ID、`ogref:chapter` / `ogref:collection` を受け付ける。返す一覧は `internalID`、`referenceID`、`kind`、canonical world `frame`、付箋の text / color、`strokeCount`、`pointCount` を持ち、ink の point 列は展開しない。

`annotation get` は raw annotation internal ID と明示した Chapter / Collection、または `ogref:annotation:<pages|components>:<containerInternalID>:<annotationInternalID>` を受け付ける。typed ID だけでコンテナを解決でき、完全な `strokes[].points[]`、筆圧、傾き、入力デバイスを返す。typed ID と selector を併記する場合は同じコンテナを指す必要がある。

この interface は読み取り専用である。schema、座標、成果物との境界は [CanvasAnnotations.md](CanvasAnnotations.md) を正本とする。

## Read Commands

```bash
ogkiln page graph <project.ogp|current> --page-id <page-id>|--component-id <component-id> [--active-media <condition>]... --json
ogkiln node query <project.ogp|current> --page-id <page-id>|--component-id <component-id> [filters] [--active-media <condition>]... --json
ogkiln node get <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <node-id|ogref-node-id> [--active-media <condition>]... --json
```

`node query` filters:

- `--id-contains <text>`
- `--capability <capability>`（反復可、all-match）
- `--type <legacy-data-og-type-hint>`（legacy exact-matchのみ）
- `--role <standard-role>`
- `--tag <tag-name>`
- `--text-contains <text>`

`page graph` / `node query` / `node get` はpage/nodeの `hasIncompleteCSSProvenance` と、nodeの `cssSourceTrace` / `cssResolvedValues` / `renderingTargets` を返す。nodeは単一`type` keyを持たず、raw value昇順の`capabilities`、standard-Web上の根拠を示す`capabilityEvidence`、旧属性が実在するときだけoptional `legacyTypeHint`を返す。capability値は`drag-position`、`edit-control`、`edit-icon`、`edit-layout`、`edit-link`、`edit-media`、`edit-text`、`group`、`receive-children`、`reorder-flow`、`ungroup`である。`capabilityEvidence`は`isProjectResourceRoot`、`isNativeControl`、`isCustomElement`、`isLink`、`hasDirectText`、`hasElementChildren`、`hasMediaContent`、`hasSVGContent`、`hasMaskContent`、`ariaRole`、`resolvedDisplay`を持つ。`--capability`を複数指定したqueryはすべてを持つnodeだけを返し、`--type`は`legacyTypeHint`のexact-matchに限る。

各trace candidateは `sourceID`、`sourceKind` (`project` / `companion` / `linked` / `embedded` / `inline`)、`sourceEditable`、`stylesheetOrder`、source内 `sourceOrder`、`inherited` を含む。project CSS、companion CSS、各local link、各`<style>`はraw連結しない個別ASTとして評価する。linked/embedded sourceはdocument orderに従い、unlinked project libraryは先頭、unlinked companionは末尾のfallback sourceとなる。既存inline styleはHTML sourceとして別に合成する。custom property / `var()`の未解決判定は各sheet単体では確定せず、全candidateと親継承値を合成した最終cascadeでだけ行う。`var()`を含む対応shorthandもraw `authoredProperty` / valueをtraceに保持し、その最終置換後にlonghand componentへ展開する。展開不能なcomponentは該当node/propertyだけをincompleteにしてwrite-blockする。CSS-wideの単一identifierはescapeをsemantic復号するが、traceとsourceのauthored spellingを変更しない。各 rendering target は `kind` (`media` / `svg` / `mask`)、`tagName`、`relation` (`self` / `direct-child` / `descendant`)、wrapper 相対の `relationSelector`、companion CSS の `writeSelector`、optional な `targetInternalID`、`authoredValues`、`resolvedValues`、`sourceTrace` を持つ。未注釈の描画 child も DOM relation で解決し、そのために OpenGraphite annotation を追加しない。

`--active-media` はrepeatableで、headless cascadeでactiveとみなすauthored media conditionを指定する。値はstylesheetの`CSSMediaRule.conditionText`相当を正規化して照合する。省略時はviewportを推測せず、`<link media>` / `<style media>` とstylesheet内 `@media` をactiveとみなさない。responseの`activeMediaQueries`は評価に使った条件を返す。nodeの`layout`はresolved `display` / `flex-direction`とHTML UA既定から導出し、`hidden`は標準`hidden` source state、CSSの`display` / `visibility` / `overflow-wrap`はtraceとresolved valuesで分離する。`hidden="until-found"`のheadless fallbackは`content-visibility:hidden`で、author `initial` / `unset` / `visible`はresolved `visible`として上書きするが、`hidden` source stateは維持する。Appの描画エンジンの computed `content-visibility`とancestorを含むrendered hidden判定はCLIのauthored source traceとは別である。

local filesystemで解決できない外部/root外/読取不能 stylesheet、未解決`@import`、malformed CSS、`@layer` / `@property`等のsource-wide未対応at-rule、未対応selectorがある場合は、既知sourceのinspectionを返しつつpageと各nodeの `hasIncompleteCSSProvenance: true` とwarning `incomplete-css-provenance` を返す。このsource-wide incomplete状態で `node style set/remove` はerror `incomplete-css-provenance-write-blocked`となり、HTML/CSSを一切書き換えない。`@import`先を読んだ、またはlayer orderを解決したとは扱わない。

matching `@supports` / `@container` / `@scope` / `@document` / `@starting-style`、graph内にkeyframes sourceがあるactive `animation-name` / `animation`、unknown initial値、`revert` / `revert-layer`、headlessの対応CSS値grammarで無効・未対応なauthored source値は、該当node/targetだけを `hasIncompleteCSSProvenance: true` にする。`revert`系は同じauthor originの直前candidateへ戻さず、継承propertyでは親computed値を保持し、非継承propertyではauthor resolved値を省いてHTML UA fallbackへ委ねる。対応grammarはkeywordだけでなく、geometry、標準length unit、percentage、unitless zero、typed math、grid track、数値propertyを検証し、number / percentage / length / length-percentageを混同しない。invalid declarationはraw sourceを保持してwinnerを断定しない。構文上有効な`env()` / `anchor()` / `anchor-size()`もraw保持するが、headlessではresolved winnerを返さずnode/property incompleteにする。`node style set`へ明示された無効値、top-level `;`による別declaration、またはtop-level `!important`のvalue注入はerror `invalid-css-property-value`でatomic no-writeにする。environment依存値のsetはsyntax errorにはせず、safeなpostconditionを確定できないため`incomplete-css-node-provenance` / `incomplete-css-provenance-write-blocked`でatomic no-writeにする。`@keyframes`定義だけではsource-wide incompleteにしない。page flagは該当nodeの存在を集約するが、完全な別nodeまでread-onlyにはしない。該当targetへのmutationはwarning `incomplete-css-node-provenance` とerror `incomplete-css-provenance-write-blocked`を返してatomic no-writeにする。

responsive winnerを編集する`node style set/remove`にも、inspectionで確認した同じ`--active-media`条件をrepeatして渡す。Coreはactive scopeを含むcascade winnerのsource provenanceへ最小差分で書き戻し、base ruleや別media ruleへ値を複製しない。

```bash
ogkiln node style set Project.ogp --page-id home --id panel --var flex-direction --value column --active-media '(max-width: 720px)'
ogkiln node style remove Project.ogp --page-id home --id panel --var flex-direction --active-media '(max-width: 720px)'
```

node payload 自体は通常の DOM element を annotation の有無にかかわらず返し、`reference`、`annotationStatus` (`none` / `partial` / `complete`)、`referenceStability` (`session` / `stable`)、`locator`、optional `parentReference` を持つ。`locator` は `documentURL`、既存の標準 `id` を優先した optional `selector`、`domPath`、`sourceRange.start/end`、`contentHash` からなる。互換フィールドの `id` / `internalID` は annotation がなければ空になり得る。一時参照は現在の原稿でのみ使用する。HTML の `id` は `attributes.id`、表示用の `data-og-id` は `id`、内部 ID の `data-og-internal-id` は `internalID` で確認できる。

## Progressive Adoption Command

```bash
ogkiln node adopt <project.ogp|current> --page-id <page-id> --reference <graph-reference> [--scope node|subtree] [--display-id <id>] [--dry-run] --json
ogkiln node adopt <project.ogp|current> --component-id <component-id> --selector <locator-selector> [--scope node|subtree] [--display-id <id>] [--dry-run] --json
ogkiln node adopt <project.ogp|current> --page-id <page-id> --reference <target-reference-from-dry-run> [--scope node|subtree] [--display-id <id>] --apply --json
```

`--reference`、`--selector`、`--dom-path` は graph / `node get` が返した locator のうち正確に一つを指定する。`--scope` の既定値は `node` であり、`subtree` は対象配下の未注釈 node も候補にする。`--display-id` は対象rootへ提案する optional な人間可読 `data-og-id` である。

`--apply` を付けない実行は常に dry-run で、HTMLを書き換えずに `schemaVersion`、`applied:false`、`changed`、`dryRun:true`、`path`、`scope`、`targetReference`、`adoptedReferences`、候補 `graph`、`diagnostics` と、変更がある場合の `diff.path/beforeHash/afterHash/unifiedDiff` を返す。入力nodeが既にstableかどうかにかかわらず、`targetReference` は現在のsource range/content hash、document全体のbefore hash、正規化済みscope/display IDを固定したapply専用proposal snapshot referenceへ正規化される。`--apply` はその `targetReference` を `--reference` で渡し、dry-runと同じ `--scope` / `--display-id` を指定する場合だけ受け付ける。通常graphのsession referenceを直接applyへ渡すことはできない。同じ共有Coreでsource range/content hash、document全体hash、proposal parameterを再検証し、いずれかが変わっていればstale proposalとして拒否する。成功時は必要なoptional identityだけを追加し、更新後のstable referenceを返す。返されたstable referenceで再度dry-runしたときに差分がなくなるため、adoptionはidempotentである。

既存の標準 `id` や安全な authored selector で対象を一意に扱える場合はそれをlocator/write selectorとして優先する。semantic valueを確定できないcharacter referenceを含むOpenGraphite identityはstable参照に使わずvalidation errorとし、そのnodeを含むadoptionは既存identityを上書きせず無変更で拒否する。open、load、preview、inspection、validation、build、無編集保存はadoptionを暗黙実行しない。

`node style` や `node text` などの `--id` には一意な `internalID` または `node query` が返した `reference` を使う。`referenceStability` が `session` なら配置も指定し、編集後は再検索する。参照先が変わっていれば `stale-node-reference` が返り、保存されない。標準の HTML ID、表示用 ID、CSS セレクターや DOM path を `--id` に渡さない。変更をまたいで安定した参照が必要なときに `node adopt` を使う。

## Screenshot Commands

```bash
ogkiln screenshot canvas <project.ogp|current> --output <png> [--chapter-id <chapter-id>|--collection-id <collection-id>] [--engine system|webkit|chromium] [--web-fonts] [--theme light|dark] [--language <locale>] [--details]
ogkiln screenshot page <project.ogp|current> --page-id <page-id>|--component-id <component-id> --output <png> [--width <n>] [--height <n>] [--full-page] [--engine system|webkit|chromium] [--web-fonts] [--theme light|dark] [--language <locale>] [--details]
ogkiln screenshot node <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <node-id> --output <png> [--width <n>] [--height <n>] [--padding <n>] [--engine system|webkit|chromium] [--web-fonts] [--theme light|dark] [--language <locale>] [--details]
ogkiln engine list [--json]
ogkiln engine install --engine webkit|chromium [--json]
ogkiln engine remove --engine webkit|chromium [--json]
```

`system` が既定。Mac は WKWebView、Windows は WebView2 で撮影する。`webkit` と `chromium` は利用者が `engine install` で導入した版を使う。指定したパックがなければ撮影は失敗し、別エンジンの画像を返さない。`engine list` で状態を確認し、不要なパックは `engine remove` で削除できる。

`--theme` と `--language` で原稿を変えずに表示条件を指定する。外部フォントの取得は `--web-fonts` を明示した場合に許可する。`--engine` または `--details` を付けると結果に `engine`、`--details` を付けると `measurement` が加わる。

`screenshot canvas` は `--chapter-id` と `--collection-id` が排他。省略時は Sidebar に表示されている最初の Chapter を使い、すべて隠れている場合は指定を要求する。表示カードと参照領域を配置し、前面に付箋と手書き注釈を合成する。上限は一辺 32,767 px、合計 33,554,432 画素で、カードの累計も制限する。

`screenshot page` は指定 page entry の `canvas.width` / `canvas.height` を既定 viewport として PNG を生成する。`--width` / `--height` を指定すると viewport を上書きできる。`--full-page` を付けると document 全体の scroll size に合わせて保存する。

macOS の標準エンジンは、指定した表示領域でレイアウトを計測する。`--full-page` と `screenshot node` では、画面外の内容も同じ表示領域のまま描画する。文書が表示領域を超える場合は WebKit の PDF 描画をメモリ上で合成し、1 CSS px を 1 画素として PNG に変換する。メディアクエリと `vh`、`vw` の基準は計測時と同じになる。

`node-id` は `data-og-internal-id` または `ogref:node:<chapterInternalID>:<pageInternalID>:<nodeInternalID>` / `ogref:component-node:<collectionInternalID>:<componentInternalID>:<nodeInternalID>` を指定する。typed node 参照を使う場合、`--page-id` / `--component-id` は省略できる。`screenshot node` は指定 page 内の対象 node を指定エンジンでレンダリングし、`getBoundingClientRect()` に基づく範囲を切り抜く。`--padding` は切り抜き範囲へ加える余白であり、省略時は `0` である。

## Update Commands

```bash
ogkiln design-token list <project.ogp|current> --json
ogkiln design-token set <project.ogp|current> --name <css-custom-property> --value <css-value>
ogkiln design-token remove <project.ogp|current> --name <css-custom-property>
ogkiln node style set <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --var <css-property> --value <css-value> [--active-media <condition>]...
ogkiln node style remove <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --var <css-property> [--active-media <condition>]...
ogkiln node attr set <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --name <editable-html-attr> --value <value>
ogkiln node attr remove <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --name <editable-html-attr>
ogkiln node text set <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --value <text>
ogkiln node text set <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --text-file <text-file>
ogkiln node icon set <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <node-id> --name <lucide-name> [--library lucide] [--source <inline|cdn|library>]
ogkiln node icon insert <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <anchor-node-id> --position <before|after|prepend|append> --name <lucide-name> [--icon-id <data-og-id>] [--library lucide] [--source <inline|cdn|library>] [--width <css-length>] [--height <css-length>]
ogkiln node component insert <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <anchor-node-id> --position <before|after|prepend|append> --master <master-card-id> --component <element-name>
ogkiln node rename <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <node-id> --value <data-og-id>
ogkiln node group <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <node-id> [--member <sibling-id>]... [--name <group-id>]
ogkiln node ungroup <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <group-id>
```

`node style set/remove` は `OpenGraphite.contract.json` の編集対象 CSS 宣言だけを扱う。通常は選択 node 自身の selector を書き込み先とするが、wrapper に対する `object-fit`、`stroke-width`、`mask-image`、`-webkit-mask-image` は node payload の `renderingTargets` と同じ resolver で実際の media / SVG / mask target へ透過 route する。新しい command は設けない。書き込み先は target の標準 `#id`、既存 `data-og-internal-id`、wrapper selector + relative path の順で安全な `writeSelector` を選び、未注釈 target に OpenGraphite ID を自動追加しない。direct inline winnerは既存`style` declarationだけを最小差分更新できるが、新しいinline `style`は作らない。

`node attr set/remove` は `OpenGraphite.contract.json` の `editableAttributes` に含まれる標準HTML属性と保持対象OpenGraphite metadataだけを扱い、`data-og-*`専用ではない。標準`hidden` / `href` / `target` / `aria-label` / `value` / `src` / `alt`は、対象tag/content modelとoperation capabilityが対応するときだけ編集できる。contract外の名前は`disallowed-attribute`、対象不適合は`unsupported-node-capability`でatomic no-writeにする。`set --value ''`はpresent-empty attributeを保存し、tokenを削除するのは明示的な`remove`だけである。既に存在しないtokenのremoveはno-opになる。`data-og-id` / `data-og-internal-id`はこの汎用経路では変更しない。component placement の mock injection は HTML 属性ではなく `.ogp` の `previewContext.placementMocks` に保存するため、`node attr set/remove` では扱わない。runtime は `host.<attribute>` を生成 clone の通常 attribute / ARIA に投影し、`host.class` は authored class へ token を追加する。標準 boolean attribute は false-like value (`0` / `false` / `no` / `off`) で不在、それ以外で present-empty になる。`data-og-*`、`on*`、`id`、`style`、`slot`、`part` は protected で注入されず、project の `:host(...)` CSS が computed state を決める。App Canvas と screenshot はこの state を評価するが、source HTML と static build へは保存しない。

`node style set/remove` はproject CSSをcascade解決には含めるが、`.ogp`の`cssLibrary`を直接変更しない。read-only project / linked / embedded winnerへのsetは、active media scope、`!important`、specificityを満たす安全なnode-scoped overrideをcompanion CSSへ追加する。direct companion / inline winnerは同じdeclarationを更新・削除する。安全なspecificityを構成できないsetは `css-specificity-override-unsafe`、read-only winnerだけのremoveは `read-only-css-winner`、shorthand由来longhandのremoveは `shorthand-css-removal-unsupported`、set後も要求値がcompanion/inline winnerにならない場合は `css-mutation-postcondition-failed` でno-writeになる。CSS libraryを書き換えるのは次項の`design-token set/remove`だけである。

`design-token list/set/remove` は `.ogp` の `cssLibrary` が指す CSS file の `:root` custom property を扱う。token は project-level resource であり、HTML と companion CSS は変更しない。node 側から token を使う場合は `node style set ... --var background --value 'var(--color-accent)'` のように、通常の CSS 値として `var(...)` 参照を保存する。

`node text set` は text として保存する。HTML 断片を入れる操作ではないため、`<`、`>`、`&` は escape する。

`node text set` は CLI の headless source operation であり、App preview の Mock State を暗黙に推測しない。variant context が明示されていない場合、対象は HTML fallback content である。App の Canvas / preview からの直接編集は、現在描画されている resolved text resource を編集対象にし、非 active variant は Inspector から明示的に編集する。

`text variant set` は `data-i18n-key` で text binding を指定し、`--locale eng` の場合は `data-og-text-variant-eng` を保存する。node id を持たない slot 用 text も対象にできる。これは HTML 同梱 fallback / sample 用の互換操作であり、推奨の locale text 正本は `i18n resource set` が更新する locale JSON である。Mock State は保存先ではなく、preview/runtime がどの resource を解決するかを決める入力である。

## Locale Typography Commands

```bash
ogkiln locale-typography list <project.ogp|current> (--page-id <page-id>|--component-id <component-id>) --json
ogkiln locale-typography set <project.ogp|current> (--page-id <page-id>|--component-id <component-id>) [--locale <default|BCP47>] --value <font-family> --json
ogkiln locale-typography remove <project.ogp|current> (--page-id <page-id>|--component-id <component-id>) [--locale <default|BCP47>] --json
```

`--locale` を省略するか `default` を指定すると document / page root selector の標準 `font-family` を扱う。任意の妥当な BCP 47 tag を指定すると、同じ root selector scope の `:lang(<locale>)` rule を扱う。固定 locale allowlist は設けない。`--value` は CSS の font-family value 全体なので、空白や comma を含む場合は shell quote する。

`list` は `schemaVersion`、`path`、`segment`、`resourceID`、`rootSelector`、`declarations`、`diagnostics` を返す。各 declaration は `locale`（`default` を含む）、`selector`、`property`（`font-family`）、`value`、`important`、`atRules`、`sourceOrder` を持つ。App の preview は clone の標準 `lang` / `dir` を一時変更して 描画エンジンの computed style を表示するが、CLI は computed value を authored declaration として返したり保存したりしない。

`set` / `remove` は CSS source trace で特定した既存 declaration の value range または declaration だけを更新する。selector、at-rule scope、specificity、source order、`!important`、comment、他 locale rule、element-level override を保持し、安全な書き戻し先がない場合だけ同じ root scope に標準 rule を追加する。edit result は `schemaVersion`、`updated`、`path`、`segment`、`resourceID`、`locale`、`selector`、`property`、`value`、`declarations`、`diagnostics` を返す。

## I18n Runtime Commands

```bash
ogkiln i18n inspect <project.ogp|current> --page-id <page-id>|--component-id <component-id> [--locales ja,eng] [--key <data-i18n-key>] --json
ogkiln i18n recommend <project.ogp|current> --page-id <page-id>|--component-id <component-id> [--locales ja,eng]
ogkiln i18n resource set <project.ogp|current> --page-id <page-id>|--component-id <component-id> --locale <locale> --key <data-i18n-key> --value <text> [--expected <token>]
ogkiln i18n resource set <project.ogp|current> --page-id <page-id>|--component-id <component-id> --locale <locale> --key <data-i18n-key> --text-file <text-file> [--expected <token>]
```

`i18n inspect` は page HTML の `script` / `type="module"` script と辿れる import から `i18n.init({...})` を検出する。検出対象は `lng`、`fallbackLng`、`backend.loadPath` である。`loadPath: "/locales/{{lng}}.json"` のような literal は editable として返し、`loadPath: import.meta.env.VITE_I18N_LOAD_PATH` のような env / dynamic expression は external / readonly として返す。

`i18n recommend` は設定が見つからないページに標準の `i18n.js` を接続し、指定言語の JSON に不足するキーを追加する。既存の訳文は保持する。標準の `loadPath` は `/locales/{{lng}}.json`。ページ階層や `base` に応じてスクリプトの相対 URL を解決する。

`i18n inspect --key` は対象の言語別に `resources[].path`、`exists`、`editable` と、ローカルの照合値 `expected` を返す。文字列を持つキーは `value` が付き、空文字列も有効。未登録キーと文字列以外の値があるときは、`editable` で書き込み可否を判別する。

`i18n resource set` は公開範囲内の JSON の一つのキーを更新する。`--expected` がある場合、照会時とファイル、キー、現在の値のすべてが一致するときだけ保存する。外部 URL、動的な `loadPath`、オブジェクトを含む文字列以外の既存値は更新できない。値を標準実装で表示するときは HTML として解釈する。

```bash
./Scripts/ogkiln i18n inspect SampleProject/OpenGraphiteSample.ogp --page-id tutorial-preview-engines --key tutorial.preview.caption --json
./Scripts/ogkiln screenshot node SampleProject/OpenGraphiteSample.ogp --page-id tutorial-preview-engines --id previewtext11 --language eng --width 720 --details --output .temp/caption.png
```

## Structure Commands

```bash
ogkiln node html insert <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <anchor-id> --position <before|after|prepend|append> --html <fragment-html>
ogkiln node html insert <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <anchor-id> --position <before|after|prepend|append> --html-file <fragment.html>
ogkiln node html replace <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --html <replacement-html>
ogkiln node html replace <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id> --html-file <replacement.html>
ogkiln node delete <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <id>
ogkiln node move <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <source-id> --target <target-id> --position <before|after|prepend|append>
ogkiln node copy <project.ogp|current> [--page-id <page-id>|--component-id <component-id>] --id <source-id> --target <target-id> --position <before|after|prepend|append> --id-prefix <prefix>
```

`position` の意味:

- `before`: anchor / target node の直前。
- `after`: anchor / target node の直後。
- `prepend`: anchor / target node の最初の子。
- `append`: anchor / target node の最後の子。

`node copy` は複製する部分の `data-og-id` と HTML の `id` に `--id-prefix` を付け、`data-og-internal-id` を再発行する。例えば `--id-prefix copy-` で `card` と `title` は `copy-card` と `copy-title` になる。ラベル、ARIA、リンク、SVG などから複製範囲内の ID への参照も更新する。外部ファイルや範囲外の ID への参照は保持する。

同名 CSS では ID を直接指定するルールを元のすぐ後ろに追加し、メディア条件、疑似クラスの状態、エディタが追加した詳細度、宣言内のローカル `url(#…)` を引き継ぐ。クラスなどの共有ルールは共有したまま扱う。HTML の ID が重複する場合は CSS も含めて保存しない。

## JSON Result Contracts

Read operation は `schemaVersion`、対象 path / URL、payload、diagnostics を返す。`annotation list` は対象 segment / container と注釈要約配列、`annotation get` は typed `referenceID` と完全な注釈 payload を返す。write operation は次の形を返す。

```json
{
  "schemaVersion": "0.1",
  "updated": true,
  "path": "/repo/public/index.html",
  "node": {
    "id": "hero",
    "tagName": "herosection",
    "legacyTypeHint": null,
    "capabilities": ["drag-position", "edit-layout", "group", "receive-children", "reorder-flow", "ungroup"]
  },
  "diagnostics": [],
  "insertedNodes": []
}
```

`updated:false` かつ `diagnostics[].severity == "error"` の場合、ファイルは変更されていない。
