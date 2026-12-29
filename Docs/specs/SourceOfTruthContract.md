# OpenGraphite Source-of-Truth Contract

この文書は [設計思想](DesignPhilosophy.md) に沿って、HTML、標準 CSS、任意の注釈、実行時の状態、翻訳資源、`.ogp` と生成物の境界を定義します。Mac と Windows、アプリ、CLI、MCP は [Rust の実装](../../Core/og-core/src/) を共有します。

## Contract Scope

OpenGraphite の正本は、リポジトリ上の Web 標準ファイルと、それらを解決するための最小限の project metadata です。通常の page DOM は HTML、共通描画は CSS、text resource は locale JSON などの実装資源、component master は Collection 内の source file、canvas 配置、preview mock、公開成果物に含めない協業用注釈と Guide は `.ogp` metadata が担います。

この契約の目的は、次の境界を曖昧にしないことです。

- 編集可能な構造と session-only 状態の境界。
- デザイン値と描画規則の境界。
- 共有される master と instance 固有 content の境界。
- source file と runtime / build 生成物の境界。
- editor preview 用 mock と公開成果物の境界。

## Web Standard Ownership Matrix

現行の Web 契約は `1.0.0` です。[OpenGraphite.contract.json](../../OpenGraphite.contract.json) が操作名、属性、CSS の対象を定義します。読み込みや保存で旧形式を変換する処理はありません。

| 区分 | 正本 | OpenGraphite の扱い |
| --- | --- | --- |
| 構造・意味・操作 | 標準 HTML DOM、native element、ARIA、Custom Elements | annotation の有無に関係なく読み取り、operation ごとの capability を算出する。 |
| authored design value | CSS source AST | selector、cascade、specificity、source order、inheritance、`!important`、custom property、shorthand、at-rule、未知 rule、コメントを保持し、既存 declaration provenance へ最小差分で書き戻す。 |
| 現在の描画値 | 選択したエンジンの computed style | Canvas と Inspector の現在値として観測する。computed value を source declaration と同一視しない。 |
| component authoring | Custom Elements、`template`、`slot`、`part`、host attribute、project runtime | runtime と static build が同じ source semantics を決定的に評価する。 |
| project preview | `.ogp` `previewContext` と runtime への一時注入 | source HTML を変更せず、注入後の通常の DOM / CSS state を観測する。 |
| OpenGraphite metadata | optional identity、component / node reference、binding、編集 policy、provenance | 標準 Web から一意に復元できない情報だけを永続化する。 |

### 維持する source annotation

すべて optional です。属性を持たない resource や node も preview、Layers、Inspector、CLI、MCP、validation、build の対象になります。存在する identity の重複や、存在する reference の破損は診断しますが、annotation の欠落自体は error にしません。

| 属性 | ownership | 根拠 |
| --- | --- | --- |
| `data-og-id` | optional identity | 人と UI が読める協業用の安定名。 |
| `data-og-internal-id` | optional identity | rename や表示名から独立した stable `ogref` の node identity。 |
| `data-og-component` | component reference | generic `<og-instance>` と registry / master resource を結ぶ安定参照。 |
| `data-og-source-component-internal-id` | component reference | placement が参照する component canvas identity。 |
| `data-og-source-node-internal-id` | node reference | placement が参照する source node identity。 |
| `data-og-text-source`、`data-i18n-key`、`data-og-text-variant-*` | binding | 表示 text の外部 resource と fallback / sample provenance は DOM text だけから復元できない。 |
| `data-og-lang-source`、`data-og-lang-field`、`data-og-dir-source`、`data-og-dir-field` | binding policy | 標準 `lang` / `dir` fallback と runtime field の関係を表す。 |
| `data-og-locked` | editing policy | CSS や DOM semantics から復元できない editor write policy。 |
| `data-og-icon-library`、`data-og-icon-name`、`data-og-icon-source` | resource provenance | SVG / mask の出自と再取得方法を AI と人が追跡する。描画自体は標準 SVG / CSS が担う。 |

未注釈 node は、標準 `id`、安全な authored selector、document URL、DOM path、source range、content hash から session-scoped reference を得ます。永続的な mutation target が必要な場合だけ、明示 `adopt` が既存標準 selector を優先して optional identity を付与します。`adopt` は常に dry-run と unified diff を提供し、resource の open、load、preview、inspection、無編集保存から暗黙実行しません。

### CSS と実行時の状態

`--og-*` を含め、プロジェクトが定義したカスタムプロパティの名前には、エディタ固有の機能を割り当てません。色や書体は標準の宣言と継承、メディアは実体に対する `object-fit`、アイコンは SVG の `stroke-width` やマスクの `mask-image`、拡大縮小は `scale` などの CSS で表します。

HTML の構造や `role`、標準の属性、CSS の適用元を調べて操作の可否を決めます。認識しない属性があっても、無関係な編集で削除したり名前を変更したりしません。選択と入力状態はエディタのセッションに閉じます。


## Responsibility Model

OpenGraphite は、意味、編集情報、デザイン値、描画規則を分離します。

| 領域 | 責務 | 例 |
| --- | --- | --- |
| タグ名 | 意味、コンポーネント名 | `HeroSection`, `MainTitle`, `PrimaryButton` |
| optional `data-og-*` | 標準 Web から復元できない identity、参照、binding、編集 policy、provenance | `data-og-id`, `data-og-internal-id`, `data-og-component`, `data-i18n-key` |
| companion CSS | ページ / component 固有のデザイン値 | `[data-og-internal-id="hero"] { gap: 32px; }` |
| `OpenGraphite.css` | project token と、標準 Web から復元できない低詳細度の限定 affordance | `[data-og-icon-source="cdn"] > span` |
| `.ogp` | プロジェクト管理、Chapter / Collection、ページ参照、component canvas 参照、キャンバス配置、editor-only 表示状態・注釈・ガイド | `htmlRoot`, `chapters`, `collections`, `canvas`, `isSidebarHidden`, `isCanvasHidden`, `annotations`, `guides` |

class、標準 `id`、tag、ARIA、通常の attribute は Web source の一部として読み取ります。OpenGraphite annotation の有無で DOM を二種類に分けず、既存 selector と CSS source provenance を優先します。OpenGraphite 固有 metadata は標準 Web から復元できない情報に限定します。

## In-App Cache Synchronization Contract

ウィンドウごとに Rust の `Session` が開いている原稿と版を管理し、`Client/session.js` が選択・編集中の入力と表示を管理します。ドラッグや文字入力の途中経過は画面に反映します。確定時は順番に命令を処理し、成功した版からキャンバス、Layers、Inspector を更新します。古いウィンドウや版からの書き込みは拒否します。

`og-storage` は読み取り時の内容を再照合してから、変更のあるファイルを一意な作業ファイルから置換します。途中失敗や中断には復旧記録を使用し、別の編集と競合したファイルは上書きしません。監視通知に加えて内容を再照合し、外部更新と重なる履歴を無効にします。

### キャンバスの読み込みと更新範囲

- 操作画面とキャンバスの外枠は OS 標準の WebView です。選択中のカードを優先し、表示範囲とその周辺を描画します。Flow は画面外のリンクも調べます。
- 文書の版、表示条件、要求の世代と実際に使ったエンジンが一致する結果を採用します。選択要素の実測値は ID または DOM パスも照合します。切替中の Inspector に前のエンジンの寸法は残しません。
- システム表示のページと、検証パックの画像・寸法には同じ原稿と資源を提供します。選択や倍率、スクロールの変更だけではファイルを書き換えません。検証パックを離れると追加プロセスを終了します。


## Session History Presentation Contract

履歴には操作の確定時刻、対象名、操作と対象の種類を表示します。現在位置と Undo 済みの行を区別し、行の選択でその時点へ戻る、または進むことができます。

履歴、カーソルと表示用アイコンはウィンドウのセッションに属します。再度開くと初期化し、原稿や生成物に履歴を含めません。保存中の中断に備える復旧記録とは区別します。

一つの命令で複数の宣言やファイルが変わっても Undo / Redo 各一回で扱います。正本のバイト列に差がない場合はファイルを置換せず、履歴も増やしません。

## Project Metadata Contract

`.ogp` の Chapter、Collection とそれぞれの登録には `internalID` が必要です。これらは配置の識別子です。HTML 内の要素への ID 付与は任意です。DOM 構造、本文、主要なデザイン値を `.ogp` に複製しません。

`.ogp` が持つべき情報は次の範囲です。

- リポジトリルートなどのプロジェクト解決情報。
- `public` ルートへの相対参照。
- HTML ページ一覧。
- component master を置く Collection 内 source file 一覧。
- キャンバス上の配置、表示サイズ、ズーム初期値など、エディタ固有の情報。
- Chapter の Sidebar 表示状態と、Page card の Chapter キャンバス表示状態。
- editor preview のためだけに注入する Mock State。
- Chapter / Collection のキャンバス前面へ置く付箋・手書き注釈。
- Chapter / Collection で共有するキャンバスガイドの方向と world 座標。

公開リポジトリで共有できるように、`.ogp` 内のパスは相対参照を基本とします。ユーザーのディスク上の絶対パスは、実行時に解決される表示情報として扱い、永続化される IR へ固定しません。

`chapters[].isSidebarHidden` は Chapter を Sidebar の一覧から隠す editor-only metadata であり、Chapter の `pages`、注釈、ガイド、参照配置を削除しません。`chapters[].pages[].isCanvasHidden` は Page entry を Sidebar と build 対象に残したまま、Chapter キャンバスと canvas screenshot の card 合成対象から外します。どちらも未指定時は `false` として読み込み、公開 HTML、companion CSS、runtime、build 出力へ書き込みません。CLI / MCP の project summary はそれぞれ `isSidebarHidden` と `isCanvasHidden` を返します。

Page の「完全に削除」は表示状態の変更ではありません。同じ解決済み HTML path を使う Page / Component 配置が `.ogp` 内に一つだけの場合に限り、Page entry、対象 Page node を指す canvas object reference、HTML、同名 companion CSS を削除します。別配置が同じ HTML を使う場合は source file を共有しているため、この操作を無効にします。

## Canvas Annotation Contract

キャンバス注釈は Pages では `chapters[].annotations[]`、Components では `collections[].annotations[]` を正本とします。個別 page / component の HTML card に属さず、同じ Chapter / Collection 内の card 群より前面へ描画します。

注釈の `frame` は page / component の `canvas` と同じ左上原点の canonical world 座標、ink point は annotation frame 左上を原点とする frame-local 座標です。pan、zoom、page title card の表示オフセットを永続値へ混ぜません。

注釈の追加、本文編集、移動、手書き、消しゴム、なげわ選択後の一括操作は `.ogp` だけを更新します。なげわの複数選択状態自体は editor の一時状態であり、永続化しません。HTML、companion CSS、`OpenGraphite.css`、locale resource、runtime script を変更せず、DOM node、`data-og-*`、CSS rule、build 展開結果として出力しません。`screenshot canvas` はマルチモーダル確認用に 対象エンジンの画像 の前面へ注釈を合成しますが、`screenshot page` / `screenshot node` は個別 HTML の画像として注釈を含めません。

保存 schema、入力デバイス、Sidecar、CLI/MCP、後方互換、実機受入の詳細は [CanvasAnnotations.md](CanvasAnnotations.md) を正本とします。

## Canvas Aids Contract

Ruler、Guide、Grid は design source ではなく editor preview 補助です。3機能の表示可否は アプリの利用者設定 に保存します。Guide の方向と位置だけは Pages の `chapters[].guides[]`、Components の `collections[].guides[]` を project 正本とし、HTML、companion CSS、`OpenGraphite.css`、runtime、locale resource、build 出力へ書き込みません。

Guide は `internalID`、`orientation`、`position` を持ちます。位置は page / component canvas と同じ world 座標で保持し、project file の移動、共有、外部編集でも `.ogp` と一緒に移送します。CLI / MCP の project summary は Chapter / Collection ごとの `guideCount` を返しますが、canvas / page / node screenshot には Guide を描画しません。

Ruler、Guide、Grid は scroll、無限余白、document padding、Zoom、canvas content origin を共有座標変換へ通します。Grid は WebView card の背面、Guide は前面、Ruler は有効 Canvas 領域の上・左へ固定表示します。詳細は [CanvasAids.md](CanvasAids.md) を正本とします。

## Editable Node Contract

OpenGraphite は、page / component resource の通常の DOM element を annotation の有無にかかわらず inspection 対象にします。`data-og-id` と `data-og-internal-id` は AI と人が長期に同じ node を指す場合の optional identity であり、読み込みの前提ではありません。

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

一意な `data-og-internal-id` を持つ node は、annotation statusがpartialでもcompleteでもstable `ogref` を返します。それ以外のnodeは、document URL、既存の標準 `id` または安全な selector、DOM path、source range、content hash を組み合わせた session-scoped reference を返します。この reference は inspection とsession内の選択に使えますが、source revisionをまたぐ安定mutation targetとはみなしません。

stable reference が必要な場合だけ明示 `adopt` を使います。adopt は候補 identity、対象 source、変更前後の reference、unified diff を dry-run で返し、明示 apply 時だけ optional ID を source へ追加します。dry-runが返すapply専用proposal referenceは、対象のcontent hash/source rangeに加えてdocument全体のbefore hashと正規化済みscope/display IDを束縛します。applyは同じproposal parameterだけを受理し、sourceまたはproposalが変わっていれば適用せず再dry-runを要求します。open、load、preview、graph、validation、build、無編集保存は adopt を暗黙実行しません。

## CSS Value Editing Contract

OpenGraphite は、編集可能なデザイン値を標準 CSS property として authored CSS source に保持します。project library、HTML と同名の companion CSS、各local linked stylesheet、各embedded `<style>`、inline `style`は別々のsource identityとlossless ASTを持ちます。linked/embedded sourceはbrowser document orderに従い、unlinked project libraryは先頭、unlinked companionは末尾のfallback sourceとしてcascadeします。`public/index.html` の companion は `public/index.css`、`public/docs.html` の companion は `public/docs.css`、component canvas の companion は `_components/<name>.css` です。companionは新しいnode-scoped overrideの書き込み先ですが、inspectionは他sourceをcompanionへraw連結しません。

アプリの同一文書に対する CSS 一括変更では、全対象の編集前の値、capability、適用元と宣言の構文を先に検証します。共有セレクタで同じ宣言に異なる値を要求した場合や、編集対象の一つが不正な場合は部分保存しません。同じ宣言に同じ値を指定した場合は変更を一つにまとめます。変更後の候補をまとめて評価し、要求した値が適用されることと、書き込み直前の HTML / companion CSS に競合がないことを確認します。

CSS source parser は stylesheet、selector list、nested at-rule、declaration、comment / whitespace の source range を索引化しますが、無編集時に source を再serializeしません。selector の specificity、source order、inheritance、`!important`、custom property、shorthand、active `@media` scope を cascade trace として評価し、未対応 selector、CSS nesting、未知 at-rule / declaration、comment は opaque source として byte 保持します。

各stylesheetではcandidateだけを抽出し、全source candidateと親computed値を合成した後にcustom property / `var()`を一度だけ解決します。`var()`を含む対応shorthandはraw shorthandと`authoredProperty`を保持し、最終置換後にlonghand componentへ展開します。展開不能なcomponentは該当node/propertyをincompleteにしてwrite-blockします。CSS-wide単一identifierはescapeをsemantic復号しますが、source spellingは変更しません。`revert` / `revert-layer`は同一author origin内の前candidateへ戻さず、継承propertyは親computed値を維持し、非継承propertyはauthor値を除いてUA fallbackへ委ね、該当propertyをincompleteにします。共有headless validatorは対応propertyのkeyword、box / inset geometry、標準length unit / percentage / unitless zero、typed `calc()` / `min()` / `max()` / `clamp()`、grid track、数値grammarを検証します。math resultはnumber / percentage / length / length-percentageを区別し、propertyが受け付ける型だけをresolved winnerにします。無効・未対応なauthored sourceはraw保持してwinnerを断定せず、該当node/propertyをincompleteにします。構文上有効な`env()` / `anchor()` / `anchor-size()`もraw authored valueを保持しますが、environment / layout依存値をheadlessで確定しないためresolved winnerを返しません。明示setの無効値、top-level `;`による別declaration、またはtop-level `!important`のvalue注入は`invalid-css-property-value`でatomicに書込前拒否します。environment依存値のsetはsyntax errorとはせず、node provenanceとpostconditionを安全に確定できないため`incomplete-css-node-provenance` / `incomplete-css-provenance-write-blocked`でatomic no-writeにします。`hidden="until-found"`はdeclaration不在時だけ`content-visibility:hidden`をheadless fallbackとし、authored `initial` / `unset` / `visible`はresolved `visible`として上書きしても標準`hidden` source intentを保ちます。

headless の `page graph` / `node query` / `node get` は media condition を推測しません。呼び出し側が repeatable `--active-media <condition>`（MCP は `activeMediaQueries: string[]`）で明示した条件だけを active candidate として解決し、指定されない `@media` rule も source trace から削除しません。アプリのプレビュー は現在の viewport と environment で computed style を評価し、同じ source candidate と別の観測値として保持します。

responsive winnerの`node style set/remove`（MCPは`set_css_variable` / `remove_css_variable`）にはinspectionと同じactive media集合を渡します。mutationはreview済みwinnerのat-rule provenanceへ書き戻し、base ruleや別conditionへ値を複製しません。

node style mutation は `.ogp` の `cssLibrary` を直接変更しません。trace candidateは`sourceID` / `sourceKind` / `sourceEditable` / `stylesheetOrder` / source内`sourceOrder` / `inherited`を保持します。direct companion / inline winnerは既存declarationだけを最小差分更新できます。read-only project / linked / embedded winnerへのsetは、active media scope、`!important`、specificityを満たす安全なnode-scoped companion overrideを構成できる場合だけ許可します。安全なspecificityを構成できなければ`css-specificity-override-unsafe`、read-only winnerだけのremoveは`read-only-css-winner`、shorthand由来longhandのremoveは`shorthand-css-removal-unsupported`、set後のwinner postconditionを満たせない場合は`css-mutation-postcondition-failed`でno-writeになります。CSS libraryを変更するのは明示的なproject-level design token操作だけです。

登録済みリソースの検証と生成では `.ogp` の `repositoryRoot` を共通の読込範囲とし、`cssLibrary` は読み取り専用です。単独 HTML の読込範囲はその親ディレクトリです。生成前には入力 HTML と空の同名 CSS を対で評価します。`.ogp` には元のファイル名を記録します。HTML の参照には UTF-8 の相対 URL を使い、ファイル名の日本語、空白、`#`、`%` などをパーセントエンコードしてから属性値をエスケープします。プレビューではパスを一度だけデコードし、スナップショットに登録した名前で照合します。エンコードされたディレクトリ区切りや相対移動は受け付けません。シンボリックリンクは未作成の子孫でも実在する親から解決します。登録する HTML は `htmlRoot` から実ファイルまでの相対パスを指定します。原稿や途中のディレクトリがリンクで実際のパスと異なる場合は、読み込みや移動を中止します。共有 CSS を同名 CSS として上書きする作成要求は拒否します。ページやコンポーネントの新規作成では、別のパスでも登録済みの HTML や同名 CSS と実際の保存先が重なる場合は上書きできません。

アプリで HTML のファイル名を変えると、同じ実ファイルを使う全カードの登録、同名 CSS、参照元の `link`、変更前後の編集履歴を同期します。HTML を解析し、`base` に対して該当ファイルに解決される参照だけを更新します。クエリやフラグメント、コメント内の例、スクリプトの文字列は保ちます。静的ビルドでも同じ URL 生成処理を使います。同名 CSS 自体がシンボリックリンクなら、その参照先への書き込み、移動、削除は中止します。共有 CSS とプロジェクトの登録ファイルはページ資源の書き込み先にできません。

コンポーネントの先頭の直下 `template` と宣言的 Shadow DOM では、`style` と `link` をホスト単位で区別します。`:host` と `:host(複合セレクター)` はそのホスト、`::slotted(複合セレクター)` は対応する slot に直接割り当てられた要素、`::part(名前)` はホストの内部で公開された要素にだけ適用します。通常宣言は外側、`!important` は内側のスコープが優先されます。割り当てられた子の継承元は slot です。`::before` と `::after` の生成ボックスには HTML 本体の編集先を割り当てません。展開前の `og-instance` に別文書の内部ルールを書き戻すこともありません。未対応の疑似要素や不正な引数は引き続き診断します。

Google Fonts は選択時にのみ CSS2 の定義を取得し、検査した `@font-face` を `htmlRoot/assets/fonts/` に保存します。CSS 自体を配布対象に含め、必要なフォントファイルは表示時に取得します。プロジェクトを開く操作、検証、ビルドはフォント配信サービスに接続しません。既存の外部リンクを自動変換しません。

外部・root外・読取不能stylesheet、未解決`@import`、malformed CSS、未対応layer/property/selectorはsource-wide incomplete provenanceとしてwarning `incomplete-css-provenance` と既知source inspectionを返し、すべてのCSS mutationを`incomplete-css-provenance-write-blocked`でatomic no-writeにします。`@import`先を独立sourceとして解決したとは扱いません。matching `@supports` / `@container` / `@scope`等の未評価conditional、keyframes sourceとactive animation指定、headlessで確定できないCSS-wide値は、該当node/targetだけをread-onlyにし、mutation時は`incomplete-css-node-provenance`も返します。`@keyframes`定義だけはsource-wide incompleteにしません。pageの`hasIncompleteCSSProvenance`は該当nodeを集約しますが、完全な別nodeまでwrite-blockする意味ではありません。

選択したエンジンの computed style は現在の描画値、CSS source AST は authored value と書き戻し provenance です。Appはcomputed `display` / `position` / `visibility` / `content-visibility`とancestorを含むrendered hiddenを観測し、標準`hidden` attributeのauthored有無とは別に扱います。Inspector はcomputedとauthoredを別々に保持し、computed value を見ただけで source declaration を上書きしません。編集時は勝者の authored declaration が安全ならその value range だけを置換し、shorthand / longhand や条件scopeを暗黙に変えず、provenance がない場合だけ既存の安全な selector または明示した新規 rule へ declaration を追加します。

たとえば `padding:14px 20px` は Inspector では top / right / bottom / left として解決できますが、保存時は実際に勝った authored selector の `padding` shorthand provenance を尊重します。`width:min(100%,560px)`、`background:linear-gradient(...)`、`border:1px solid rgba(...)`、`box-shadow:0 18px 44px rgba(...)` も同様に、標準 CSS source のまま保持します。

### Transform Composition Contract

永続的な変形は標準 CSS の individual transform property `scale` / `rotate` と、`transform` / `transform-origin` に保持します。水平 flip は `scale: -1 1`、垂直 flip は `scale: 1 -1` です。これらはブラウザの標準 transform model に従って合成され、OpenGraphite は flip のために `transform` 文字列を合成したり、`scale` の編集で sibling declaration の `rotate` / `transform` を上書きしたりしません。書き戻しは要求された property の authored provenance だけを最小差分で更新します。

drag は session 中だけ individual `translate` を適用し、終了時に元の runtime value へ戻します。reorder の補間は Web Animations API を使います。どちらも project-authored transform property を一時 state の保存先にせず、HTML、companion CSS、static build へ serialize しません。

locale typography は翻訳 resource ではなく標準 CSS の正本です。default font は document / page root selector の `font-family`、locale override は同じ selector scope の `:lang(<BCP47>)` rule、子要素固有 font は通常の `font-family` override として保存します。cascade と inheritance が最終値を決め、既知 locale の固定 allowlist は設けません。外部 Web font が必要な場合、読み込みは HTML `<head>` の stylesheet link に残します。

Inspector と agent interface は CSS source 上の selector、at-rule scope、specificity、source order、inheritance、`!important`、declaration provenance と、選択したエンジンの computed `font-family` を分離します。locale rule の編集は既存 declaration の value range を優先して最小差分で書き戻し、別 selector や default scope へ暗黙移動しません。

`--og-padding-top`、`--og-border-color`、`--og-shadow-blur` のような個別編集用の分解変数は、現行契約では正本にしません。CSS として特殊すぎる独自表現は避け、標準 property の shorthand、長さ、色、`min()` / `max()` / `clamp()`、`linear-gradient()` などを優先して扱います。

Inspector が通常 UI として編集できない CSS 値は、無理に代替入力欄へ落とし込まず編集対象にしません。OpenGraphite はリポジトリの正本 HTML / CSS と同期してプレビューすることを目的にし、OpenGraphite 経由ではない編集や他ライブラリの CSS も許容します。`OpenGraphite.css` の編集契約に入らない値は、ブラウザ表示ではそのまま反映されますが、編集は別経路で行う前提です。HTML の inline `style` に editable design value を残すことは、companion CSS が存在する source では validation error です。

## Design Token Contract

page / document theme の正本は root selector に置く標準 `background` / `color` declaration です。muted、accent、foreground などの共有値が必要な project は、通常の CSS custom property を任意に定義し、それを標準 declaration から参照します。OpenGraphite は theme token の名前、カテゴリ、意味、fallback を予約しません。

Project 全体で共有する design token は、`.ogp` の `cssLibrary` が指す CSS file の `:root` rule に CSS custom property として保存します。token は `--color-accent`、`--space-medium`、`--radius-small` のような project-defined の原子的な値であり、OpenGraphite は `OpenGraphite.contract.json` の `designTokens.selector` と `designTokens.namePattern` に従って抽出・編集します。

```css
:root {
  --color-accent: #f5f7f8;
  --space-medium: 16px;
}
```

Design token は node-scoped な companion CSS declaration ではありません。node の見た目は既存の標準 `#id`、安全な authored selector、または注釈済みnodeの `[data-og-internal-id="..."]` rule に標準 CSS property として保存し、その値として `var(--color-accent)` や `var(--space-medium)` を参照できます。このため token の変更は、参照している複数 page / component preview へ CSS cascade として反映されます。

CLI / MCP / Project Inspector は、design token の一覧、依存 selector、追加、値変更、削除を CSS library に対する project-level resource 操作として扱います。token 名は CSS custom property 名でなければならず、現行契約では ASCII の `^--[A-Za-z_][A-Za-z0-9_-]*$` を保存対象にします。token 値は標準 CSS の declaration value として保存し、色、長さ、font stack、shadow、`clamp()`、`color-mix()` などを独自 IR へ分解しません。名前から OpenGraphite 固有の theme semantics を推測したり、特定 token だけを Inspector special case にしたりしません。

## `data-og-*` Attribute Contract

`data-og-*` は、source 上に必要な場合だけ保持する optional OpenGraphite annotation です。意味やコンポーネント名は標準 DOM へ、デザイン値は authored CSS の標準 property へ置き、`data-og-*` には標準 Web から一意に復元できない identity、参照、binding、編集 policy、provenance だけを残します。annotation を一つも持たない HTML も有効です。

| 属性 | 扱い | 意味 | 現在の主な値 |
| --- | --- | --- | --- |
| `data-og-id` | 任意 | ページ内で一意な、人と UI が読める協業用 identity。欠落は error ではない。 | `hero`, `title`, `primary-action` |
| `data-og-internal-id` | 任意 | 表示名や役割から独立した stable `ogref` 用 identity。欠落時は session reference を使う。 | `a4e19c02f6b8` |
| `data-og-type` | 読み取り専用の検索値 | 旧分類 hint を `legacyTypeHint` として読めるが、capability の根拠、描画 selector、新規生成には使わない。 | `page`, `frame`, `text`, `button`, `image`, `icon` |
| `data-og-component` | 任意 | component master または `<og-instance>` が参照する component ID。 | `site-header`, `feature-card` |
| `data-og-source-component-internal-id` | 任意 | component placement が参照する component canvas の内部 ID。 | `dssystemcomp01` |
| `data-og-source-node-internal-id` | 任意 | component placement が参照する source node の内部 ID。 | `hrbifdygbcig` |
| `data-og-icon-library` | 任意 | icon node が参照するアイコンライブラリ。現行のページ配置 UI は `lucide` を生成する。 | `lucide` |
| `data-og-icon-name` | 任意 | ライブラリ内の icon ID。Lucide では kebab-case 名を保持する。 | `circle`, `arrow-right` |
| `data-og-icon-source` | 任意 | icon をページ側に保持するか外部静的資源として参照するかを示す。現行の自動配置は `inline` SVG を保持する。 | `inline`, `cdn`, `library` |
| `data-og-text-source` | 任意 | text node の本文が HTML 直書きか外部 binding 由来かを示す。 | `binding` |
| `data-i18n-key` | 任意 | text binding 型 localization で翻訳リソースを参照する key。 | `home.hero.lead` |
| `data-og-text-variant-eng` | 任意 | `data-i18n-key` を持つ binding text の英語 fallback / sample variant。推奨正本は locale JSON。 | `Edit with AI` |
| `data-og-locked` | 任意 | ノードの編集をロックする永続的な編集状態。`true` のとき選択表示と編集操作がロック状態として扱われる。 | `true` |

この表は source に永続化できる annotation だけを列挙します。component の variant、slot assignment、公開 styling hook、ARIA role は標準 `variant` / `slot` / `part` / `role` 属性です。editor / runtime の一時状態は `data-og-*` attribute として公開 contract に加えず、[Runtime-Private Editor State Contract](#runtime-private-editor-state-contract) に従います。

### `data-og-id`

`data-og-id` は、長期の協業で役立つ optional な表示 ID です。存在する場合は同じ HTML ページ内で一意である必要があります。欠落 node も標準 `id`、tag、accessible name、DOM path などから Layers / Inspector の session label を得ます。

Layers、Inspector、Canvas は annotation status と reference stability を表示できます。Agent / CLI / MCP は stable annotation がある場合は typed `ogref`、ない場合は locator と content hash を伴う session-scoped reference を返します。

### `data-og-internal-id`

`data-og-internal-id` は、表示名や意味から切り離された optional な内部不変 ID です。存在する場合は typed agent reference の node 部分に使います。OpenGraphite は読み込み時、inspection、validation、無編集保存を理由にこの属性を補完しません。明示 adopt の apply だけが、dry-runで提示したsource revisionと同じscope/display IDを持つproposal targetへ新しい不透明 ID を保存できます。

### Operation Capability と属性による検索

OpenGraphite は node を単一の編集プリミティブへ分類しません。標準 tag、DOM の direct text / children、native control、link、ARIA role、media / SVG / mask 実体、project root、resolved `display` などを evidence として、操作ごとに次の capability を複数返します。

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

同じ node が、たとえば direct text を持つ native button として `edit-text` と `edit-control` の両方を持てます。未知の標準 element や Custom Element も evidence のある操作だけを受け取り、曖昧な `page` / `frame` / `text` enum へ強制しません。Agent graph はraw value昇順のdeterministicな `capabilities` 配列と、`isProjectResourceRoot`、`isNativeControl`、`isCustomElement`、`isLink`、`hasDirectText`、`hasElementChildren`、`hasMediaContent`、`hasSVGContent`、`hasMaskContent`、optional `ariaRole`、optional `resolvedDisplay` を持つ `capabilityEvidence` を返します。

機械可読な正本は`OpenGraphite.contract.json`のtop-level `capabilityPolicy`です。`operations`は上記11 raw valueの昇順配列、`evidenceFields`は上記11 field、`legacyTypeAttribute`は`data-og-type`、`legacyReadOnlyHint`は`true`、`generated`は`false`、`queryMatch`は`all`です。Rust はこの JSON をビルドに取り込みます。

App、CLI、MCP は同じ配列をoperation gateに使います。child insertion / receptionは`receive-children`、inline text sessionは`edit-text`、link / media / icon / native control Inspectorは対応する`edit-*`、layout Inspectorは`edit-layout`、Canvas dragは`drag-position`、flow reorderは`reorder-flow`、group操作は`group` / `ungroup`を要求します。legacy hintから不足capabilityを補ったり、単一capabilityだけを選んで他を捨てたりしません。

`data-og-type` が原稿にある場合だけ、その値を照会結果の `legacyTypeHint` として返します。`node query --type` はこの属性の値を比較します。属性の有無も内容も操作許可や描画には使いません。

### Media Rendering Contract

media wrapper は選択、サイズ、overflow などの frame を持ち、描画値は実体 element に保存します。`img` / `video` の fit は実体 selector の標準 `object-fit`、inline SVG の線幅は `svg` または SVG descendant selector の標準 `stroke-width`、CSS mask は mask child の `mask-image` / `-webkit-mask-image` が正本です。

Inspector で wrapper を選択した場合も DOM relation から実体 `img` / `video` / `svg` / mask child を解決し、その element に適用された CSS source trace と 選択したエンジンの computed style を表示します。書き戻しは実体 declaration の selector / at-rule / specificity / `!important` provenance を維持し、wrapper に OpenGraphite helper を作りません。

### Icon Source Contract

UI icon や装飾 icon の描画実体は標準 SVG / mask / image です。OpenGraphite は DOM relation と実体から `edit-icon` capabilityを算出し、`data-og-icon-*` metadataは出自の追跡にだけ使います。

初期対応ライブラリは Lucide です。Canvas の icon ツールは次のような inline SVG を生成し、ページ HTML 側にそのまま保持します。

```html
<Icon
  data-og-id="icon"
  data-og-icon-library="lucide"
  data-og-icon-name="circle"
  data-og-icon-source="inline"
  data-og-internal-id="icon-node">
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" aria-hidden="true">
    <circle cx="12" cy="12" r="10"></circle>
  </svg>
</Icon>
```

```css
[data-og-internal-id="icon-node"] {
  width: 24px;
  height: 24px;
}

[data-og-internal-id="icon-node"] > svg {
  stroke-width: 1.75;
}
```

`data-og-icon-source="inline"` は、配布 HTML が CDN や JavaScript runtime なしで icon を描画できる形です。`cdn` は `lucide-static` の SVG URL を CSS mask として保持し、`library` は実装側 icon loader など、静的に解決できる外部資源を使うための metadata として予約します。どの方式でも `data-og-icon-library` と `data-og-icon-name` は人間とAIが icon の出自を追跡するために残します。

CDN mask の source は通常の child と標準 CSS で表します。mask かどうかは `mask-image` / `-webkit-mask-image` の authored / computed value から導出し、専用 attribute を要求しません。

```html
<Icon
  data-og-icon-library="lucide"
  data-og-icon-name="sparkles"
  data-og-icon-source="cdn">
  <span aria-hidden="true" class="sparkles-mask"></span>
</Icon>
```

```css
.sparkles-mask {
  background-color: currentColor;
  -webkit-mask-image: url("https://cdn.example/icons/sparkles.svg");
  mask-image: url("https://cdn.example/icons/sparkles.svg");
}
```

Icon wrapper のサイズは companion CSS 上の `width` / `height`、色は `color` です。inline SVG の線幅は実体の `stroke-width`、CDN mask URL は child の両 mask property に保存します。`data-og-icon-library` / `data-og-icon-name` / `data-og-icon-source` は描画に使う switch ではなく、AI と人が icon の出自と再取得方法を追跡する optional provenance として維持します。

### Standard Layout And Positioning

layout の正本は authored CSS と browser の computed style です。OpenGraphite は `display`、`flex-direction`、`grid-template-*`、`grid-auto-*`、`gap`、alignment、各 child の `position` / inset を読み、Flex、Grid、Block、absolute、flow と positioned child の混在、project-defined layoutをそのまま扱います。単一の親 enumへ縮約しません。

Inspector の layout operation は DOM semantics と現在の computed `display` から capability を決めます。Flex方向の変更は勝者である `display` / `flex-direction` declaration、Grid編集はgrid declaration、位置編集は対象child自身の `position` / inset provenanceへ書き戻します。親をflowへ変える操作でchildのauthored absolute declarationを削除する必要がある場合は、対象となる各childのdiffを明示し、無関係なnested declarationや寸法を変更しません。

responsive layout は authored `@media` の selector / condition / source orderを保持します。headless inspectionは明示されたactive media conditionだけを解決へ反映し、プレビューは実viewportでcomputed resultを観測します。未知rule、inactive rule、commentを再serializeや削除の対象にしません。

### Standard `role` と visual variant

ARIA には標準の `role` を使用します。見た目の違いは class、コンポーネントの selector、host の `variant` 属性などで表します。配置は要素名 `og-placement` から判定します。

## Reference And Slot Contract

部品を使うページでは `<link rel="opengraphite-components" href="./_components/feature-card.html">` のように定義元のファイルを指定し、原稿表示用の `OpenGraphite.runtime.js` を読み込みます。アプリから挿入すると必要な参照が追加されます。`validate` は登録ページに限り、参照されたマスターを静的出力と同じ手順で展開して確認します。部品のキャンバス自体は静的出力の対象外で、自身の定義の見本も置けます。

component master は Collection 内の source file に、hyphenを含む標準Custom Element hostとその直下の`<template>`として置きます。hostの`data-og-component`は`.ogp` component registryと`<og-instance>`を結ぶOpenGraphite固有の安定参照です。master判定は登録resource、hyphenated host、template ownershipから行い、種別attributeを要求しません。Pages側は`<og-instance data-og-component="...">`で参照し、子要素の標準`slot`属性でtemplate内の`<slot name="...">`へ内容を渡します。template内の相対`href` / `src`はpageではなくcomponent master source fileのURLを基準に解決し、HTTP runtime、`file://` Canvas preview、screenshotで同じstylesheetとassetを参照します。

```html
<feature-card
  data-og-id="feature-card-master"
  data-og-component="feature-card"
  part="root"
  variant="availability">
  <template>
    <article part="surface">
      <slot name="title"><h2>Fallback title</h2></slot>
      <slot>Fallback body</slot>
    </article>
  </template>
</feature-card>

<og-instance data-og-id="availability-card" data-og-component="feature-card">
  <span slot="title">Availability-ready card</span>
  <p>First body node</p>
  <p>Second body node</p>
</og-instance>
```

```css
feature-card {
  display: flex;
  flex-direction: column;
}

feature-card[variant~="availability"]::part(surface) {
  border-color: currentColor;
}
```

named slotは`<slot name="title">fallback</slot>`、default slotは`<slot>fallback</slot>`で表します。instance側で同じ`slot`名を持つ複数elementはdocument orderのまま同じslotへ割り当てられ、割り当てがない場合だけslot内部のfallbackが表示されます。instance固有なのはlight DOM contentと通常のhost attributeであり、shadow treeの構造と内部CSSはmaster由来です。分岐はhostの`variant` token、class、別master、またはslotへ渡す子構造で表します。

instance側のslot contentは`<span slot="title">...</span>`のように直接渡します。複数nodeは同じslot属性をそれぞれに付けます。`<template slot="...">`はtemplate要素自身が割り当てられるだけでcontentを表示しないため、複数node wrapperが必要なら`<div slot="..." style="display: contents">`など通常のlight DOM elementを使います。

```html
<og-instance data-og-id="code-viewer-a" data-og-component="code-viewer">
  <div slot="preview" style="display: contents">
    <PreviewCard data-og-id="preview-card">
      <PreviewText data-og-id="preview-text">
        Instance specific preview
      </PreviewText>
    </PreviewCard>
  </div>
</og-instance>
```

標準`part`はshadow tree内部の公開styling hookです。page CSSは`feature-card::part(surface)`のように利用し、runtimeとstatic buildの両方でbrowserの`::part()` semanticsへ委ねます。runtimeはmaster templateをopen Shadow DOMへcloneし、static buildは同じtemplateへ`shadowrootmode="open"`、`shadowrootclonable`、`shadowrootserializable`を付けたDeclarative Shadow DOMを出力します。document orderで最大32段まで再帰展開し、循環参照は`component-expansion-cycle`として失敗します。循環はマスターの定義からたどれる依存関係で判定します。ページからスロットに渡した同じ部品は循環になりません。スロット経由でも、定義が直接または別の部品を介して自分自身を参照する場合は循環です。再renderは既存展開を置換して増殖せず、serialize時はauthored`<og-instance>` sourceを復元します。

`og-instance` を展開するときは、インスタンス側の `id`、`class`、`lang`、`aria-*`、`data-*`、`hidden` などを生成ホストに反映します。空文字と未指定の属性を区別し、`style` はマスターの宣言の後ろに追加します。`data-og-id`、`data-og-internal-id`、`data-og-component` は展開時の識別に使うので、通常属性として上書きしません。静的出力では外側の `slot` もホストへ引き継ぎます。マスター内の相対 URL は配置先のページから参照できるように変換し、ページが上書きした相対 URL は維持します。

## Placement Contract

component placement は、Collection 内の component canvas にある既存 component node を、同じ component canvas 上へ別状態で並べるための永続 HTML node です。Chapter / Pages には配置できず、公開 page の構造ではなく編集用の表示です。`.ogp` の page / component card ではなく、通常の OpenGraphite node と同じ DOM 階層に置きます。表示用に生成された clone は直接編集対象にしません。

placement hostは要素名だけで判定できる`<og-placement>`として表します。`data-og-source-component-internal-id`は参照元component canvas、`data-og-source-node-internal-id`は参照元nodeを指します。現在の実装では、参照元componentはplacementが置かれているcomponent canvasと一致し、参照元nodeは同じcomponent HTML内に存在する必要があります。placement hostはLayers上で開閉できる参照表示として扱い、内部に表示されるclone nodeは選択できますが実体を持ちません。clone nodeへのInspector / Canvas編集は同じ`data-og-internal-id`を持つ参照元component nodeに保存され、全placementに同期されます。placement側に明示した標準CSS propertyは、component companion CSS上のplacement host ruleとして保存し、そのplacementだけの表示枠overrideとして扱います。

```html
<og-placement
  data-og-id="code-viewer-preview-placement"
  data-og-internal-id="67a2e12dbed8"
  data-og-source-component-internal-id="dssystemcomp01"
  data-og-source-node-internal-id="hrbifdygbcig">
</og-placement>
```

```css
[data-og-id="code-viewer-preview-placement"] {
  display: flex;
  flex-direction: column;
}
```

placement に `width` / `height` などの明示 override がない場合、表示フレームは参照先 component node の標準サイズ、companion CSS declaration、内容の自然な bounds に従います。placement に同名 CSS property を明示した場合は、その placement だけが参照先 root の標準サイズを上書きします。component master の `width` は component CSS の標準サイズであり、instance override は page CSS、placement override は component CSS の placement host rule に保存します。

参照元の内部 ID は同じキャンバス内で一意にします。マスター全体のほか、マスターの `template` 内で編集できる見出しなどの要素も参照できます。見本には参照元と同じスコープのスタイルシートを読み込みます。見本を含む要素や見本の内側は参照できません。マスターを削除するときは、先に参照を外します。参照が切れる構造変更は保存前に拒否し、手動で壊れた参照は `validate` で診断できます。

placement 単位の mock injection は HTML ではなく、`.ogp` の canvas `previewContext.placementMocks` へ保存します。HTML は component / placement が持つ構造、参照、標準サイズ、個別デザイン override を正本として持ち、`.ogp` は preview のためだけに注入する runtime parameter を持ちます。`placementMocks` の key は placement host の `data-og-internal-id` を第一候補、`data-og-id` を fallback として解決します。両方の key が存在するときは internal ID 側だけを使い、display ID 側の field を merge しません。

```json
{
  "previewContext": {
    "fieldMocks": {
      "selectedLanguage": "ja"
    },
    "placementMocks": {
      "placement-code-internal": {
        "host.variant": "code"
      },
      "placement-preview-internal": {
        "host.variant": "preview"
      },
      "placement-loading-internal": {
        "host.class": "is-loading",
        "host.aria-busy": "true"
      },
      "placement-collapsed-internal": {
        "host.variant": "collapsed",
        "host.aria-expanded": "false"
      }
    }
  }
}
```

`previewContext.fieldMocks` は canvas 全体へ注入する mock state です。`previewContext.placementMocks` は指定 placement の clone を表示するときだけ追加で注入し、同名 field では placement 側を優先します。state field は `host.<attribute>` を使い、通常の host attribute、`aria-*`、`variant` などへ投影します。attribute 名は lowercase に正規化し、`^[a-z_:][a-z0-9_.:-]*$` に一致する名前だけを受理します。`host.class` は source の class を置換せず、空白区切り token を追加します。標準 boolean attribute は `0` / `false` / `no` / `off` を不在、それ以外を present-empty として扱います。`data-og-*`、event handler の `on*`、`id`、`style`、`slot`、`part` は identity、provenance、code 実行、projection、styling hook を壊すため注入できません。`host.*` 以外の project-defined field は runtime context / preview-state event には残せますが、clone の DOM state へは投影しません。

project runtime、App Canvas、CLI / MCP screenshot はこの一時 state を生成 clone にだけ適用し、component の authored `:host([variant~="preview"])`、`:host(.is-loading)` などの CSS と browser computed style に表示判断を委ねます。source master、placement host、serialized HTML は変更せず、static build にも `.ogp` preview state を出力しません。Sample project は `host.variant`、`host.class`、`host.aria-busy`、`host.aria-expanded` を使った code / preview / loading / collapsed の状態例を同期します。

編集画面と撮影用ページでは、展開済みのマスターとその open Shadow DOM を配置ごとの Shadow DOM に複製します。複製はレイヤーや計測対象の正本ノードを増やしません。複製内の要素を選択した場合はマスター側の要素を編集します。最初の計測では Shadow DOM 内の画像やスタイルシートも読み込み待ちの対象です。

## Canvas Object Reference Contract

Canvas Object Reference は `ogref:node` / `ogref:component-node` が指す任意階層 node を、Chapter / Collection キャンバス直下へ別 viewport として配置する `.ogp` 専用 metadata です。component placement と異なり、HTML 内に host node や clone を作らず、配置先 segment と参照元 segment が異なっていても構いません。

Pages canvas は `chapters[].references[]`、Components canvas は `collections[].references[]` に、配置 ID、typed node reference ID、canonical world frame だけを保存します。配置 viewport からの編集は参照元 HTML / companion CSS へ反映し、参照表示を page card や HTML object の子へ格納しません。詳細は [CanvasObjectReferences.md](CanvasObjectReferences.md) を正本とします。

## Text Binding Contract

`data-og-text-source="binding"` は、text node の表示テキストが HTML 本文だけでなく locale resource や runtime state から差し替えられることを示します。`data-i18n-key` はその翻訳単位を識別する標準的な key です。fallback content は HTML 内に残し、JavaScript や build 処理が使えない場合にもページ単体で読める状態を保ちます。

このbinding metadataは描画selectorではありません。長い語やURLの折返しは、対象selectorまたは継承元へ置く標準 `overflow-wrap` / `word-break` declarationが正本です。`data-og-text-source`の有無だけでdistributed CSSがwrapを変更しません。

locale text の推奨正本は実装側の resource、標準構成では `public/locales/<locale>.json` の flat key JSON です。HTML に同梱する `data-og-text-variant-<locale>` は lightweight fallback / sample として残せますが、OpenGraphite runtime がこの属性を正本として解決することはありません。実装 runtime が表示のために作る一時 DOM 変更と fallback provenance は runtime-private object に保持し、保存 HTML へ残しません。

### I18n Runtime Resources

i18n 設定の正本は `.ogp` ではなく実装ファイルです。OpenGraphite は page HTML の `script` / `type="module"` script から辿れる範囲で `i18n.init({...})` を検出し、`lng`、`fallbackLng`、`backend.loadPath` を表示します。`backend.loadPath: "/locales/{{lng}}.json"` のような literal は editable resource path として扱い、`import.meta.env.VITE_I18N_LOAD_PATH` や関数式などの dynamic expression は external / read only として扱います。

表示言語の一時指定を `selectedLanguage` に渡します。指定がないときは配置の見本データに従います。標準の `public/i18n.js` が文書の言語と訳文を解決し、DOM に反映します。言語ファイルの基準はスクリプトの所在です。プレビューでは設定から選択中の言語とフォールバックを求め、未参照の翻訳フォルダ全体は公開しません。

公開ページで HTML の言語タグと翻訳ファイル名を分ける場合、`i18n.js` を読み込む script に `data-resource-locale` を指定できます。公開サイトの `site.js` は `?lang=eng` を開いたときに文書を `lang="en"` とし、翻訳を `eng.json` から読みます。プレビューではこの指定を無視し、編集対象の言語を維持します。

言語別の書体はルートの `font-family` と同じ範囲の標準 `:lang(<BCP47>)` に保存します。プレビューでは表示用の文書の `lang` / `dir` を切り替え、選択したエンジンから適用後の `font-family` を読み取ります。

Inspector から文書の言語と方向、書体、デザイントークンのほか、翻訳の設定、キー、各言語の値を編集できます。詳細は [表示と保存先](InspectorDependencyUI.md)、[CLI](OgkilnCLI.md)、[MCP](OpenGraphiteMCP.md) を参照してください。

### Resolved Text Editing

標準キャンバスの直接編集では、現在表示した原稿と保存先を照合します。翻訳キーがあり、表示元が JSON なら該当言語の値を、HTML の代替文なら選択した要素の属性を編集します。画面の通知だけでは保存先を確定せず、選択、文書版、言語、実際の値の一致を確認します。

本文がそのまま表示されている場合は HTML 本文を更新します。表示と保存元が一致しない場合や、訳文にマークアップがある場合は、直接入力による上書きを避けて Inspector で保存先を確かめます。

Inspector は active preview で解決された variant だけでなく、解決に使える field/value の variation ごとの text を表示し、現在 preview していない variant も編集できるようにします。たとえば `selectedLanguage` が `ja` / `eng` を取り得る場合、Canvas 上の直接編集は現在解決中の `ja` text を更新し、Inspector では `ja` と `eng` の text を個別に編集できます。

Preview Mock State は「どの variant を表示するか」を決める editor preview 用の一時 state です。Mock State の値そのものは text resource ではなく、HTML document attribute / metadata や locale resource の保存先とも分離します。

### Document Attributes

`<html lang>` と `<html dir>` は preview mock ではなく HTML 正本の document attribute です。Literal の場合は `lang` / `dir` 属性へそのまま保存します。実装側の state に bind する場合でも `lang="selectedLanguage"` のように変数名を HTML 属性へ直接入れず、`lang` / `dir` には fallback 値を残し、OpenGraphite metadata で参照 field を保存します。

- `data-og-lang-source="literal|binding"`: `lang` の解決方式。
- `data-og-lang-field`: `data-og-lang-source="binding"` のとき参照する runtime field 名。
- `data-og-dir-source="literal|auto|binding"`: `dir` の解決方式。`auto` は resolved lang から `ltr` / `rtl` を推定する。
- `data-og-dir-field`: `data-og-dir-source="binding"` のとき参照する runtime field 名。

```html
<html
  lang="ja"
  dir="ltr"
  data-og-lang-source="binding"
  data-og-lang-field="selectedLanguage"
  data-og-dir-source="auto">
```

## Visibility And Lock Contract

永続的なHTML非表示は標準boolean `hidden` attributeです。通常の`hidden`の非表示はbrowserのUA stylesheetへ委ね、`OpenGraphite.css`にglobal hidden selectorや`display: none !important`を重ねません。CSSによる表示状態はauthored `display` / `visibility` declarationとして保持し、両者を同じ値へ潰しません。graphのsource stateは`hidden` attributeを、source traceは`display` / `visibility`の候補と勝者を、選択したエンジンの computed styleは現在の描画結果をそれぞれ分離して返します。`hidden="until-found"`は通常のboolean hiddenへ正規化せず、標準semanticsを保持します。

`data-og-locked="true"` は、ノードを編集ロック状態として扱う永続状態です。ロックされたノードは通常の編集操作を拒否し、選択表示はロック状態として区別します。

## Runtime-Private Editor State Contract

選択、直接編集、ドラッグ、並べ替え、寸法変更の途中経過はセッションの状態です。選択枠はキャンバスの前面に描きます。システムでの直接編集は入力中だけ `contenteditable` を使い、変換確定後の本文を編集命令へ渡します。

Normal、Flow、Focus の表示とエンジンの選択は独立しています。Focus ではカードまたは対象要素の領域を表示します。いずれも原稿の `OpenGraphite.css` や選択用の属性を必要としません。

component runtime の展開済み判定、生成 node と source の対応、slot provenance、clone / error state も JavaScript object / `WeakMap` などの runtime-private registry に保持します。必要な provenance は runtime API 内で参照できても source attribute ではなく、agent graph、serialization、static build へ露出しません。

## Rendering Contract

`OpenGraphite.css` は 各プレビュー と通常ブラウザの両方で共有するproject tokenと、標準Webから復元できない限定的affordanceだけを提供します。標準elementや未知のHTMLを広域selectorでtheme化せず、type reset / type別既定値も持ちません。ページ固有のdisplay、spacing、色、typography、media sizing、icon描画、border、shadowはsemantic tag、class、ARIA、実体selector、同名companion CSSが担います。editor の選択、直接編集、Focus、drag、reorder、frame preview は キャンバスの前面レイヤー と runtime-private state が担い、配布 CSS に session selector や helper custom property を要求しません。

共有描画規則は標準HTMLの既定表示を破壊しない低詳細度の限定affordanceに留めます。page / componentのlayout、responsive rule、visibility、text wrapはproject-authored stylesheetが担います。Custom Elementなどtype-specificなdisplay baselineが必要な場合も同名companion CSSで対象typeへ限定し、通常の`hidden`をauthor ruleで上書きしないguardを付けます。`hidden="until-found"`だけはbrowserがreveal可能なboxを保てる側へ含め、UAの`content-visibility` semanticsへ委ねます。

```css
:where(feature-card):where(:not([hidden]), [hidden="until-found" i]) {
  display: block;
}

.feature-stack {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}
```

ページをシステム、WebKit、Chromium で描画します。システムでは Mac が WKWebView、Windows が WebView2 を使います。付箋や手書き注釈、参照カードの配置はキャンバス側の責務です。ページの DOM や CSS には追加しません。

## Editor Behavior Contract

OpenGraphite のエディタは、HTML / companion CSS の上に編集体験を重ねる薄いレイヤーです。

- 対象 HTML と companion CSS を、選択した描画エンジンに渡す。
- resource の通常の DOM node を annotation の有無にかかわらず Layers に反映し、annotation status と reference stability を区別する。
- 選択状態をキャンバス、Layers、Inspector で同期する。
- 確定した変更を同一の版から各ビューに反映する。
- Inspector の design value 編集を companion CSS へ、構造・参照編集を HTML へ反映する。
- Chapter / Collection の注釈を WebView card 群の前面へ重ね、`.ogp` だけへ保存する。
- typed node reference を Chapter / Collection canvas 直下の viewport として表示し、配置 frame は `.ogp`、編集内容は参照元 HTML / companion CSS へ保存する。
- HTML 内の自然なスクロールやブラウザ挙動をできるだけ尊重する。

公開ページへ影響する OpenGraphite 機能は、最終的に HTML と CSS に説明可能な形で落ちることを優先します。公開成果物へ影響しない注釈と参照 viewport の配置情報は `.ogp` に明示的に隔離し、この境界を越えて HTML / CSS / runtime / build へ漏らしません。
