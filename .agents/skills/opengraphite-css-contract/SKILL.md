---
name: opengraphite-css-contract
description: "OpenGraphite.css、optional data-og-* annotation、標準HTML/CSS、operation capability、layout、component、再利用可能なデザイン断片を使うHTMLの作成、レビュー、デバッグ、変換を支援するときに使う。OpenGraphiteのsource契約、capability evidence、component runtimeの説明や検証観点が必要なときに使う。"
---

# OpenGraphite CSS 契約

一般ユーザーが `OpenGraphite.css` で描画される HTML を書く、修正する、または OpenGraphite HTML/CSS 契約を確認するときに、この skill を使う。

## 対象

これは `OpenGraphite.css` を HTML document で利用する人のための契約説明である。ユーザーが standalone HTML / CSS を authoring しているものとして扱う。

OpenGraphite リポジトリ内の `public/` page や component HTML を編集する作業手順は、`opengraphite-page-editing` skill の責務である。ページ編集中に optional annotation、標準CSS、operation capability、layout、component の契約確認が必要な場合だけ、この skill も併用する。

ユーザーが独自の `OpenGraphite.css` や特定バージョンを提示した場合は、そのファイルを確認し、実際のルールを優先する。stylesheet が提示されない場合は、下記の公開契約を使う。

リポジトリに `OpenGraphite.contract.json` がある場合は、source HTML に残せる optional `data-og-*`、role、layout、編集可能 CSS、operation capabilityの機械可読な正本として扱う。top-level `capabilityPolicy`の`operations`、`evidenceFields`、`legacyTypeAttribute`、`legacyReadOnlyHint`、`generated`、`queryMatch`を検証し、capability arrayはraw value昇順、queryはall-match、legacy typeはread-only hint、新規生成なしであることを確認する。runtime-private state は公開 contract に含まれない。annotation の欠落を contract 違反とみなさず、存在する identity / reference だけを検証する。説明には本文の契約を使ってよいが、検証向けの判断では JSON を優先する。

通常は、属性、変数、例から CSS 契約を直接説明する。利用質問に答えるためだけに、実装ファイルやビルドツールを必須にしない。

キャンバス前面の付箋と手書きは `.ogp` にだけ保存する collaboration annotation であり、この HTML / CSS 契約の対象外である。注釈そのものを `data-og-*`、`--og-*`、class、DOM node へ変換しない。注釈から明示的な実装指示を受けた場合だけ、通常の source edit として HTML / CSS を更新する。

Ruler、Guide、Grid は OpenGraphite.app のプレビュー補助であり、この HTML / CSS 契約の対象外である。表示設定は app 側、Guide の方向と world 座標は `.ogp` の Chapter / Collection `guides[]` に保持する。いずれも HTML、CSS、`data-og-*`、`--og-*`、runtime、build、screenshot へ変換または出力しない。

Canvas Object Reference は typed `ogref:node` / `ogref:component-node` が指す任意階層 node を、Chapter / Collection canvas 直下へ置く editor viewport である。配置 metadata は `.ogp` の `references[]` にだけ保存し、参照先 subtree の clone や host node を HTML object 内へ挿入しない。参照 viewport からの編集は元 node の HTML / companion CSS へ保存する。HTML 内で永続的な再利用構造が必要なら component master と `<og-instance>` を使う。

## コアモデル

OpenGraphite document は通常の HTML である。Canvas、Layers、Inspector、CLI、MCP は、OpenGraphite annotation のない標準 DOM も読み取る。`OpenGraphite.css` を使う互換的な document は次の情報を必要に応じて組み合わせる。

- 作者が選ぶ semantic tag name。
- AI 協業 identity、参照、binding、policy、provenance を示す optional `data-og-*` 属性。
- design value を示す標準 CSS property と、projectが任意に定義するgeneric design token。
- project の `components` segment にある optional な component master HTML と、pages 内の `<og-instance>` 参照。
- length、color、shorthand、gradient、`min()`、`max()`、`clamp()` などの標準 CSS 値。

class、標準`id`、tag、ARIA、通常attributeはそのままWeb sourceであり、selector、semantics、operation capabilityの根拠に使う。OpenGraphite固有annotationを、標準Webで表現できる意味や描画値の代替にしない。

## 基本セットアップ

既存の標準 HTML は属性を追加せず、そのまま project page / component resource として登録して inspection できる。

```html
<main id="landing-page">
  <article class="hero-card">
    <h1>OpenGraphite</h1>
  </article>
</main>
```

`html` / `head` / `body`の省略や、`table`内のimplicit `tbody` / `colgroup`も標準HTMLとして扱う。Agent graph、parent reference、source rangeにはauthored elementだけを返し、browserが補うelementは`:root`、descendant/child selector、cascade、inheritanceの評価にだけ使う。inspection、無編集roundtrip、adoption dry-runを理由に省略tagをsourceへ追加しない。

長期のAI協業でstable node referenceが必要な箇所だけ、dry-runとsource diffを確認した明示adoptでoptional identityを付ける。描画はsemantic tag / classと標準CSSに置き、identity annotationから推測しない。

```html
<link rel="stylesheet" href="OpenGraphite.css">

<main
  id="landing-page"
  class="landing-page"
  data-og-id="page"
  data-og-internal-id="page-node">
  <HeroTitle
    class="hero-title"
    data-og-id="title"
    data-og-internal-id="title-node">
    OpenGraphite
  </HeroTitle>
</main>
```

```css
.landing-page {
  display: flex;
  flex-direction: column;
  gap: 32px;
  padding: 48px;
}

.hero-title {
  font-size: 56px;
  font-weight: 760;
  line-height: 1;
}
```

component 参照では、master を component canvas HTML に置き、page 側から component source link と optional runtime で参照する。

```html
<link rel="stylesheet" href="OpenGraphite.css">
<link rel="opengraphite-components" href="_components/design-system-components.html">
<script src="OpenGraphite.runtime.js" defer></script>
```

## 属性

- `data-og-id`: 人間可読・page-localなoptional collaboration identifier。既存の標準`id`を優先し、存在する場合は一意にする。stable `ogref`の根拠は`data-og-internal-id`が担う。
- `data-og-internal-id`: renameから独立したstable `ogref`用のoptional identity。通常の読み込みでは自動追加しない。
- `data-og-type` がソースに存在すれば `legacyTypeHint` で照会できる。描画や操作可否の判断には使わず、新規生成や adoption で追加しない。
- レイアウトは `display`、`flex-direction`、Grid のプロパティ、各要素の `position` と inset から導出する。
- `data-og-component`: master root または `<og-instance>` が使う component identifier。
- component master は `.ogp` の登録resource、hyphenを含むCustom Element host、その直下の標準`template`から判定する。hostの通常の`variant`、template内の`slot` / `part`、ARIAの`role`を使い、旧`data-og-component-kind` / `data-og-variant` / `data-og-slot` / `data-og-part` / `data-og-role`は新規sourceへ生成しない。
- component template内の相対`href` / `src`はpage URLではなくcomponent master source fileのURLを基準にする。HTTP runtime、ループバックの Canvas preview、screenshotで同じcomponent stylesheet / asset URLへ解決されることを確認する。
- HTML の永続的な非表示は標準の `hidden`、見た目の切替は `display` / `visibility` を使う。
- `data-og-text-source`: locale/runtime bindingのoptional metadata。折返しは標準`overflow-wrap` / `word-break`へ保存し、この属性を描画selectorにしない。
- `data-og-locked="true"`: 要素を locked として扱い、cursor を変える。
- `data-og-icon-library`、`data-og-icon-name`、`data-og-icon-source`: icon の出自と再取得方法を残す optional provenance。描画値は子の標準 SVG / CSS property が担う。

選択、直接編集、Focus、drag、reorder、frame preview、runtime expansion provenance は属性契約ではない。editor / runtime は native overlay、`:focus`、session 中だけの `contenteditable`、JavaScript object / `WeakMap`、individual `translate`、Web Animations API で管理し、source HTML、companion CSS、static build へ state を残さない。この editor state は `OpenGraphite.css` の読み込みを前提にしない。

`data-og-id` / `data-og-internal-id` はresource読み込みの必須条件ではない。missing annotationはvalidation errorにせず、存在するIDの重複と存在するreferenceの破損だけを診断する。open、load、preview、inspection、validation、build、無編集保存はannotationを自動追加しない。旧`data-og-type`の欠落もerrorではなく、存在しても自動補完や描画defaultの根拠にしない。

## Placement preview state

見本の参照元は同じ component canvas 内で一意の `data-og-internal-id` を持つ要素にする。マスター全体に加え、マスターの `template` 内で編集できる見出しなども指定できる。見本やその親子を参照元に含めない。反映先はマスターと同名の CSS で、見本の表示用コピーは保存しない。

component canvas の `<og-placement>` が別状態を表示するとき、状態値は source HTML ではなく `.ogp` の `canvas.previewContext.placementMocks` に置く。placement key は `data-og-internal-id` の entry を優先し、見つからない場合だけ `data-og-id` の entry へ fallbackする。両方のentryをmergeしない。canvas全体の`fieldMocks`を基底に、選択したplacement entryが同名fieldをoverrideする。

標準 host state は project-defined な汎用 field で表す。

- `host.variant=code` / `host.variant=preview` / `host.variant=collapsed`: clone host の通常の `variant` attributeへproject-defined tokenを投影する。
- `host.class=is-loading`: authored classを残し、空白区切りclass tokenを追加する。
- `host.aria-busy=true` / `host.aria-expanded=false`: 通常のARIA attributeへ投影する。
- 標準boolean attributeは`0` / `false` / `no` / `off`で不在、それ以外でpresent-emptyにする。

`data-og-*`、event handlerの`on*`、`id`、`style`、`slot`、`part`はpreviewから注入しない。project runtime、App Canvas、CLI/MCP screenshotは値を生成cloneにだけ一時投影し、component companion CSSの`:host([variant~="preview"])`、`:host(.is-loading)`などとbrowser computed styleへ表示判断を委ねる。source master、placement host、serialization、static buildへstateを残さない。code / preview / loading / collapsedの状態例を変える場合は、Sample `.ogp`、component HTML、同名companion CSS、Tutorial登録を同じ変更単位で同期する。

## Progressive adoption

agent graph は各nodeに `annotationStatus` (`none` / `partial` / `complete`) と `referenceStability` (`session` / `stable`) を返す。両者は独立し、一意な `data-og-internal-id` があればpartialでもstable、それ以外はsessionになる。session referenceにはdocument URL、既存標準 `id` を優先した安全なselector、DOM path、source range、content hashからなるlocatorが付く。

stable referenceが必要なnodeだけ、inspectionで得たlocatorを明示adoptする。

```bash
ogkiln node adopt Project.ogp --page-id home --reference <session-reference> --scope node --json
ogkiln node adopt Project.ogp --page-id home --reference <target-reference-from-dry-run> --scope node --apply --json
```

最初のcommandはdry-runでsourceを書かず、候補のstable reference一覧、unified diff、apply専用proposal `targetReference`を返す。proposalは現在のsource range/content hash、document全体のbefore hash、正規化済みscope/display IDを束縛する。applyではその `targetReference` と同じscope/display IDを渡し、すべてを再検証してからだけoptional identityを保存する。通常graphのsession referenceを直接applyへ渡すことや、stale source / parameter変更は拒否する。`--scope subtree` は対象subtreeをまとめて候補にできる。既存標準 `id` や安全なauthored selectorが使える場合はそれを優先し、不要なannotationを増やさない。標準 `id` とは別の人間可読annotationを明示的に必要とする場合だけ `--display-id` を追加する。

選択・フォーカス・ドラッグ・一時的な CSS は編集セッション内に置く。HTML や CSS の保存、スニペット、静的出力に注入しない。

## デザインと描画確認

- アプリの見た目は `AppUI/OpenGraphiteUI.ogp` の HTML と CSS から作る。共通部品は Components、画面配置と表示見本は Pages に置く。確認ウィンドウには作業中のプロジェクトを操作する権限がない。
- 言語は `lang`、方向は `dir` を基準にし、`:lang()` と翻訳キーを区別する。翻訳キーのある要素は `i18n inspect --key` で JSON、HTML の代替文、本文を照合する。
- `link[media]` と `@media` の条件は静的ビルドでも保持する。`screenshot page` / `node` で `--engine system`、任意の `webkit`、`chromium` を指定し、`--details` でエンジン名・版、寸法、適用条件、フォントを確認する。検証パックを製品に同梱しない。

## Operation capability

nodeを`page` / `frame` / `text` / `button` / `image` / `icon`の単一分類へ縮約しない。Agent graphはstandard-Web evidenceから、次のcapabilityをraw value昇順のdeterministicな`capabilities`配列として返す。

- `drag-position`
- `edit-control`
- `edit-icon`
- `edit-layout`
- `edit-link`
- `edit-media`
- `edit-text`
- `group`
- `receive-children`
- `reorder-flow`
- `ungroup`

`capabilityEvidence`は`isProjectResourceRoot`、`isNativeControl`、`isCustomElement`、`isLink`、`hasDirectText`、`hasElementChildren`、`hasMediaContent`、`hasSVGContent`、`hasMaskContent`、optional `ariaRole`、optional `resolvedDisplay`を返す。同じnative buttonが`edit-control`と`edit-text`を同時に持つように、capabilityは複数になり得る。未知の標準elementやCustom Elementにも根拠のある操作だけを付与し、曖昧なenumへ強制しない。

child insertion / receptionは`receive-children`、inline text sessionは`edit-text`、link / media / icon / native control Inspectorは対応する`edit-*`、layout Inspectorは`edit-layout`、Canvas dragは`drag-position`、flow reorderは`reorder-flow`、group commandは`group` / `ungroup`を要求する。legacy hintからcapabilityを補完しない。

`node attr set/remove`とMCPの対応toolは、contractの`editableAttributes`に含まれる標準HTML属性と保持対象OpenGraphite metadataを扱う。標準`hidden` / `href` / `target` / `aria-label` / `value` / `src` / `alt`は、対象tag/content modelとoperation capabilityが対応するときだけ編集し、`data-og-*`専用interfaceとして説明しない。contract外は`disallowed-attribute`、対象不適合は`unsupported-node-capability`でatomic no-writeにする。空文字のsetはpresent-empty attributeを保持し、tokenを削除するのは明示removeだけである。存在しないtokenのremoveはsourceを変更しない。

CLIの`node query --capability <name>`は反復指定でき、all-matchで絞り込む。MCPは`query_nodes.capabilities: string[]`を同じ経路へ渡す。互換`--type` / `query_nodes.type`はsourceに実在する`legacyTypeHint`のexact-matchだけであり、capability filterではない。

## レイアウト

- Flexは`display:flex|inline-flex`と`flex-direction`、Gridは`display:grid|inline-grid`とtrack property、Blockは通常の`display:block`を正本にする。
- absolute placementは親enumにせず、containing blockの標準`position`と各child自身の`position:absolute` / insetで表す。flow childとpositioned childを同じ親に混在できる。
- layout inspectionはCSS source traceと選択エンジンの computed styleを分離する。source traceはselector、cascade、specificity、inheritance、`!important`、custom property、shorthand、at-rule、commentを保持し、computed `display`からoperation capabilityを決める。
- project-aware source traceはproject library、same-named companion CSS、HTML document orderの各local linked stylesheetと各`<style>`をraw連結せず別ASTとして扱い、既存inline `style`はHTML sourceとして合成する。unlinked project libraryは先頭、unlinked companionは末尾のfallback sourceになる。candidateの`sourceID`、`sourceKind` (`project` / `companion` / `linked` / `embedded` / `inline`)、`sourceEditable`、`stylesheetOrder`、source内`sourceOrder`、`inherited`を確認し、別sourceの同名selectorを同一fileとみなさない。
- responsive layoutはprojectのauthored `@media`を使う。CLIの`page graph` / `node query` / `node get`ではactiveと確認したconditionをrepeatable `--active-media <condition>`、MCPでは`activeMediaQueries: string[]`として渡す。省略時にviewportを推測しない。
- responsive winnerを編集・削除する`node style set/remove`とMCPの`set_css_variable` / `remove_css_variable`にもinspectionと同じactive media集合を渡す。`<link media>` / `<style media>` とstylesheet内`@media`を同じ集合で評価し、省略時はactiveと推測しない。
- node style mutationはproject CSSをcascade解決には含めるが、`.ogp`の`cssLibrary`を直接変更しない。direct inline / companion winnerは既存declarationを最小差分更新できる。read-only project / linked / embedded winnerへのsetはactive media scopeとpriorityを保つ安全なcompanion overrideだけを許可する。安全なspecificityを構成できなければ`css-specificity-override-unsafe`、read-only winnerだけのremoveは`read-only-css-winner`でno-writeにする。longhandがshorthandから解決されるremoveは`shorthand-css-removal-unsupported`、set後のwinnerを確認できない場合は`css-mutation-postcondition-failed`でno-writeにする。
- 全stylesheet candidateと親computed値を合成してからcustom property / `var()`を一度だけ最終解決する。`var()`を含む対応shorthandはraw shorthand provenanceを維持し、置換後にlonghand componentへ展開する。展開不能なcomponentは該当node/propertyをincompleteにしてwrite-blockする。
- CSS-wide `inherit` / `initial` / `unset`はCSS identifier escapeもsemantic復号し、authored spellingは保持する。`revert` / `revert-layer`は同じauthor origin内の前candidateを再利用せず、継承propertyは親computed値、非継承propertyはHTML UA fallbackへ委ねてnode-level incompleteにする。共有headless validatorは対応propertyのkeyword、geometry、標準unit、typed math、grid track、数値grammarを検証し、number / percentage / length / length-percentageを区別する。無効・未対応なauthored sourceはraw保持して該当node/propertyをincompleteにし、resolved winnerを断定しない。構文上有効な`env()` / `anchor()` / `anchor-size()`もraw保持するが、headlessではenvironment依存のため同じnode guardにする。明示invalid値、top-level `;`による別declaration、top-level `!important`のvalue注入は`invalid-css-property-value`でatomic no-writeとし、environment依存値のsetはincomplete provenanceとしてatomic no-writeにする。実`@layer`順序は対応済みとみなさない。
- `hidden="until-found"`はdeclaration不在時だけheadless `content-visibility:hidden` fallbackを持ち、author `initial` / `unset` / `visible`はresolved `visible`として上書きしても標準`hidden` source intentを変更しない。
- `Client/document.js` は選択したエンジンで `matchMedia` と計算値を取得する。Rust の解析が保存先を確定できないときは書き込みを中止する。確認画面の配色にはリンク要素の `media` を使い、ファイル URL の CSSOM を読む権限に依存しない。
- アプリの同一文書への寸法変更や複数選択の CSS 更新は、全対象を検証してから一つの候補と履歴にまとめる。共有宣言への異なる指定、外部変更や不完全な出典を検出したらその文書の変更を確定しない。
- プロジェクトの生成、`validate`、`page graph` では同じ `repositoryRoot` と `cssLibrary` を使う。単独 HTML の許可範囲は親ディレクトリ。ページとコンポーネントは候補 HTML と空の同名 CSS を保存前に検査する。共有 CSS がない、または CSS の出典を解決できない場合は作成を止め、既存ファイルを維持する。配布サンプルは `diagnostics` が空であることを品質ゲートで確認する。
- 宣言名の検証は編集グラフと同じセレクター照合と略記展開を使い、継承値は保存された宣言に含めない。同じ HTML を複数言語のページで参照しても診断は登録ごとに残す。CSS 解析を共有する場合、参照元、適用順、編集可否、メディア条件、Shadow DOM のホストは個別に判定する。
- `:host` は対応する template のホスト、`::slotted()` は割当先の slot、`::part()` はそのホスト内の公開要素の範囲で評価する。`::before` と `::after` の宣言を要素本体へ適用しない。未対応の疑似要素や評価できない引数には既存の診断を返す。
- 外部・root外・読取不能stylesheet、未解決`@import`、malformed CSS、未対応layer/property/selectorを含むgraphはsource-wide incompleteであり、warning `incomplete-css-provenance` と既知candidate inspection、page/各nodeの`hasIncompleteCSSProvenance: true`を返す。全CSS set/removeは`incomplete-css-provenance-write-blocked`でatomic no-writeとし、import先やlayer orderを推測しない。
- matching `@supports` / `@container` / `@scope` / `@document` / `@starting-style`、graph内にkeyframes sourceがありactive `animation-name` / `animation`を持つnode/target、unknown initial値や`revert` / `revert-layer`等は該当node/targetだけをnode-level incompleteにする。`@keyframes` / `@-webkit-keyframes`定義だけをsource-wide incompleteにしない。該当targetへのwriteは`incomplete-css-node-provenance`と`incomplete-css-provenance-write-blocked`でno-writeにする。page集約flagだけを理由に完全な別nodeをblockしない。
- `hidden` source state、authored CSSの`display` / `visibility`、選択エンジンの computed `display` / `visibility` / `content-visibility`、ancestorを含むrendered hidden判定を別々に扱い、inspectionや無編集保存で相互変換しない。

## 標準CSSとdesign token

nodeのdesign valueは`width`、`height`、`padding`、`gap`、`background`、`border`、`font-size`、`object-fit`、`stroke-width`、`scale`などの標準CSS propertyへ保存する。page / document themeの正本もroot selectorの標準`background` / `color`と通常のcascadeである。

複数ruleで同じ値を共有するときだけ、projectが自由に命名するgeneric design tokenを使う。project-wide tokenは`.ogp`の`cssLibrary`が指すCSS fileの`:root`へ`--color-accent`、`--space-medium`、`--radius-small`のようなCSS custom propertyとして置く。Project Inspector、`ogkiln design-token`、MCP design-token toolsがこのproject-level resourceを編集し、node側はcompanion CSSの標準property値から`var(--color-accent)`のように参照する。OpenGraphiteはtoken名やtheme上の意味を予約しない。

default / locale fontはrootの標準`font-family`と同じscopeの`:lang(<BCP47>)` rule、media fitは実体`img` / `video`の`object-fit`、inline SVGは実体の`stroke-width`、mask URLはmask childの`mask-image` / `-webkit-mask-image`、永続flipは標準`scale`に保存する。

`scale` / `rotate` / `transform`はブラウザの標準transform modelに従って独立に合成し、一つのproperty編集で別propertyを書き換えない。dragはsession中だけindividual `translate`、reorderはWeb Animations APIを使い、authored transformやsourceへ操作stateを残さない。editor-only寸法、locale preview、drag、reorderもreserved variable contractにはしない。

## 標準roleとvisual variant

ARIA semanticsは標準`role`、component variantはCustom Element hostの通常の`variant` token attributeで表す。`page-preview`、`landing-hero`、`primary-button`、`secondary-button`、`card`、`eyebrow`、`muted`のようなvisual roleは生成せず、semantic tag、class、標準role、component host attributeとcompanion CSS selectorで表す。component placementは`og-placement`要素名から判定し、旧`data-og-role="component-placement"`を要求しない。

## オーサリングルール

- design value は標準 CSS propertyへ保持し、共有が必要な値だけgeneric design tokenを参照する。
- Google Fonts の選択時は CSS2 応答の `@font-face` と配信先を検査し、`htmlRoot/assets/fonts/` へ保存する。HTML の `head` はそのローカル CSS への相対 URL、選択した書体は標準 `font-family` に保持する。検証やビルドは外部 CSS を取得しない。フォントファイルは表示時に `fonts.gstatic.com` から読み込む。ほかの配信元の定義はプロジェクト内の読取可能な CSS として用意する。
- i18n の翻訳文は locale resource に置くが、locale typography は root の `font-family` と同じ scope の `:lang(...)` rule に置く。text node 側の `font-family` はその要素だけの明示 override として扱う。
- preview は clone の標準 `lang` / `dir` だけを一時変更し、表示 font は computed style から確認する。source rule の編集では selector、at-rule scope、specificity、source order、`!important` と declaration provenance を保持する。
- `padding:14px 20px`、`border:1px solid rgba(...)`、`box-shadow:0 18px 44px rgba(...)` のような標準shorthandを保持する。
- 有用な場合は`width:min(100%,560px)`や`background:linear-gradient(...)`のようにCSS functionを標準propertyで直接使う。
- sourceにあるshorthand、custom property、comment、unknown ruleを独自IRへ分解せず、selector / at-rule / cascade provenanceとraw spellingを保持する。
- class、標準 `id`、tag、ARIA、通常のattributeを通常のWeb sourceとして保持する。inspectionやCSS書き戻しでは既存の安全なselectorを優先し、OpenGraphite都合でclassをannotationへ変換しない。
- snippet を生成する場合もannotationを必須にしない。長期のAI協業用stable identityが要件なら、明示adopt相当の合意と差分を経て必要なnodeだけへ `data-og-id` / `data-og-internal-id` を付ける。
- 再利用する multi-node component は `.ogp` の `components[]` に登録された component canvas HTML に置く。runtime または build expansion が必要な場合、page は `<og-instance>` 参照で軽量に保つ。
- 軽量な source-first project には `OpenGraphite.runtime.js` を使う。static deployment、SEO、no-JS delivery が重要な場合は `ogkiln build` を使う。
- masterはhyphenated Custom Elementの直下に`template`を置き、その中の標準`slot`をnamed/default outletとして使う。page側はlight DOM childの標準`slot`属性で割り当て、複数nodeは同じ名前をそれぞれに付ける。公開styling hookは標準`part`、variantはhostの通常の`variant`を使う。

## よく使うパターン

vertical section:

```html
<section class="features">
  ...
</section>
```

```css
.features {
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 32px;
}
```

horizontal action row:

```html
<nav class="actions" aria-label="Primary actions">
  <a href="/start">Start</a>
  <a href="/learn">Learn more</a>
</nav>
```

```css
.actions {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 12px;
}
```

image frame:

```html
<figure class="preview" data-og-id="preview">
  <img class="preview-media" src="preview.png" alt="Preview">
</figure>
```

```css
.preview {
  width: min(100%, 640px);
  height: 360px;
  margin: 0;
  overflow: hidden;
  border-radius: 18px;
}

.preview-media {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
```

CDN mask icon:

```html
<Icon
  class="sparkles-icon"
  data-og-icon-library="lucide"
  data-og-icon-name="sparkles"
  data-og-icon-source="cdn">
  <span class="sparkles-mask" aria-hidden="true"></span>
</Icon>
```

```css
.sparkles-icon {
  display: inline-flex;
  width: 24px;
  height: 24px;
  color: currentColor;
}

.sparkles-mask {
  display: block;
  width: 100%;
  height: 100%;
  background-color: currentColor;
  -webkit-mask-image: url("https://cdn.example/icons/sparkles.svg");
  mask-image: url("https://cdn.example/icons/sparkles.svg");
}
```

absolute placement:

```html
<section class="canvas">
  <span class="badge">New</span>
</section>
```

```css
.canvas { position: relative; }
.badge {
  position: absolute;
  left: 24px;
  top: 32px;
}
```

component master:

```html
<feature-card
  class="feature-card"
  data-og-id="feature-card-master"
  data-og-component="feature-card">
  <template>
    <article class="feature-card__surface" part="surface">
      <header class="feature-card__title">
        <slot name="title">Fallback title</slot>
      </header>
      <div class="feature-card__body">
        <slot>Fallback body</slot>
      </div>
    </article>
  </template>
</feature-card>
```

```css
.feature-card__surface {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 28px;
  border-radius: 6px;
}

.feature-card__title {
  font-size: 28px;
  font-weight: 800;
}

.feature-card__body {
  color: var(--color-text-muted);
}
```

component instance:

```html
<og-instance
  data-og-id="availability-card"
  data-og-component="feature-card"
  variant="featured">
  <span slot="title">Availability-ready card</span>
  <span>Pages keep references while the master stays reusable.</span>
</og-instance>
```

## デバッグ

描画がおかしい場合は次を確認する。

1. `OpenGraphite.css` とpage/componentの同名companion CSSが期待したURLで読み込まれているか確認する。
2. 標準HTMLやCustom Elementのinspectionにannotationは不要である。期待する操作が見えない場合は`capabilities`と`capabilityEvidence`を確認し、`data-og-type`を追加して回避しない。
3. 対象nodeの選択エンジンの computed `display` / `flex-direction` / grid propertyと、authored traceのwinnerを別々に確認する。traceでは`sourceID` / `sourceKind` / `sourceEditable` / `stylesheetOrder` / `sourceOrder` / `inherited`も確認する。
4. design valueがvalidな標準CSS declarationで、selector / at-rule scope / priorityが意図どおりか確認する。
5. image / video sizingではwrapperのsemantic tag / classと、実体elementの標準`width` / `height` / `object-fit`を確認する。iconは実体SVG / mask / imageとDOM relationを確認する。
6. absolute placementでは、containing blockの`position`と対象child自身の`position:absolute` / insetを確認する。flowへ戻す操作は対象childのposition declarationだけを明示diffで変更し、nested childや寸法を暗黙変更しない。
7. responsiveで形が変わる場合は、実viewportのcomputed styleと、headless inspectionへ渡した`--active-media` / `activeMediaQueries`が同じauthored conditionを指すか確認する。
8. `<og-instance>` では、page に valid な `rel="opengraphite-components"` link があり、runtime expansion を使う場合は `OpenGraphite.runtime.js` が読み込まれ、master側に一致する`data-og-component`を持つhyphenated Custom Elementと直下`template`があることを確認する。named/default slot assignment、fallback、`variant`、`part`は標準DOM semanticsとして確認する。
9. placement previewが期待と違う場合は、`.ogp`のinternal-ID entry、fallbackのdisplay-ID entry、`host.*` field、clone hostのstandard attribute/class/ARIA、shadow tree内の`:host(...)` rule、最終computed `display` / `visibility`の順に確認する。`component-placement-` で始まるエラーが出たら、同じキャンバス内に独立した参照元が残っているかを確認する。同じ部品の複数の状態が描画されても、選択対象は参照元に一意に戻ることを確かめる。source HTMLへpreview stateを追加して回避しない。
10. runtime preview は正しいが deployment output が違う場合は、`ogkiln build <project.ogp|current> --output <dir>` を確認し、同じtemplateがDeclarative Shadow DOMへ展開され、nested component と slot の順序、生成ホストの class・ARIA・空の属性、ページと部品それぞれを基準とする相対 URL が一致するか生成 HTML を確認する。`.ogp`のpreview stateはdeployment outputへ注入されない。
11. 未注釈nodeがLayersやagent graphに見えない場合は、annotationを追加する前に通常DOM enumerationを確認する。stable mutationが必要ならgraphのsession locatorを使ってadopt dry-runを行い、diffを確認してからapplyする。
12. `hasIncompleteCSSProvenance`が`true`ならwarningを確認し、外部/root外/読取不能stylesheet、未解決`@import`、malformed source、未対応at-rule/selectorを解消するまでCSS mutationを行わない。computed値が表示されてもauthored winnerを完全に特定できたとはみなさない。
