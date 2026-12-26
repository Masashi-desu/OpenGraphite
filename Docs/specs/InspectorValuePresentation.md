# Inspector Value Presentation

右カラムの Inspector で扱う値、操作できる条件と実測値の見せ方を定義します。翻訳や外部資源を使う欄は [保存先の仕様](InspectorDependencyUI.md) に従います。

## Responsibility Boundary

編集操作面の責務は、Canvas と Inspector で分けます。

| 面 | 責務 |
| --- | --- |
| プレビュー（Canvas） | 対象そのものを掴んで動かす直接操作。選択枠、ハンドル、ドラッグによる配置とサイズ変更。 |
| Inspector（右カラム） | 値の一覧、値の意味の説明、値の入力。 |

Inspector には、編集対象を模した操作可能な面を置きません。具体的には、要素や包含ブロックを表す枠を描いてその上をクリック・ドラッグさせる UI（ボックスモデル図、整列パッド、XY パッド、角度ダイヤルなど）を作りません。同じ操作が Canvas 側にも存在するため、どちらが正しい操作面なのかが曖昧になり、選択枠との見分けもつかなくなるためです。

外観・書体の見本は読み取り専用です。プロジェクトの URL を製品 UI 内で開いたり、見本の寸法から CSS の値を逆算して保存したりしません。

## Capability-Gated Sections

Inspector sectionは保存済みの単一node typeではなく、選択nodeのoperation capabilityで表示可否を決めます。標準tag、native control、ARIA、direct text、children、media / SVG / mask実体、resolved `display`などから共有Coreが算出したraw value昇順の`drag-position`、`edit-control`、`edit-icon`、`edit-layout`、`edit-link`、`edit-media`、`edit-text`、`group`、`receive-children`、`reorder-flow`、`ungroup`を使います。同じnodeに複数sectionが同時に現れ得ます。

child insertion / receptionは`receive-children`、text / link / media / icon / native control sectionは対応する`edit-*`、layout sectionは`edit-layout`、Canvas dragは`drag-position`、flow reorderは`reorder-flow`、group commandは`group` / `ungroup`をそれぞれ要求します。App独自のtype switchやfallback enumは持ちません。

`capabilityEvidence` は選択要素に対する操作の根拠を返します。`data-og-type` の有無は権限を変えません。

## Width and Overflow

`AppUI/CSS/app-ui.css` の `--inspector-width` と `AppUI/public/editor.css` のメディア条件を使います。標準幅は 298 px、ウィンドウ幅 1,080 px 以下では 254 px です。利用者のパネル幅は表示設定に保存します。幅 860 px 以下では右カラムを初期状態で畳みます。

入力行の構造は `_components/field.html` と同名 CSS にあります。ラベル、可変幅の入力欄と詳細ボタンが同じ行に入り、単位や辺ごとの編集をダイアログに分けます。長い適用元、式、参照 ID は折り返しまたは入力欄内のスクロールで確認できます。

## Input Controls

値は CSS を直接入力できる欄で扱います。候補には CSS キーワードや適用可能なトークンが出ます。定型値には選択ボタン、小さな数値の増減にはラベルのドラッグを使えます。

`Client/values.js` が入力を欠落なく組み立て直せる場合に限り、詳細ボタンから項目単位で編集できます。例えば余白と角丸は四辺・四隅、影は位置・ぼかし・広がり・色、`clamp()` は最小・推奨・最大に分けます。複数の影や複雑な数式には元の CSS を表示します。

### Numeric Scrubbing

- ラベルを 3 CSS px ドラッグするごとに 1 段階変化します。
- Shift で 10 倍、Option / Alt で 1/10 の幅になります。整数値には最小の刻みがあります。
- 単位はドラッグ前の値から引き継ぎます。無指定時だけ項目ごとの単位を補います。
- `calc()` や keyword など数値として解釈できない値はドラッグ対象外とし、値を書き換えない。
- `OGValues.scrub` がプロパティと単位から粒度、範囲、負値の可否を決めます。
- ドラッグ中は UI 状態だけを更新し、確定は操作終了時に 1 回だけ行う。書き戻しと undo 履歴が操作単位と一致する。

## Read-only Previews

`Client/properties.js` の `sampleFor` は選択中の要素の背景、角丸、境界線、影、文字色、書体、行高と文字間隔を小さな見本に適用します。表示用の文字サイズを 10–28 px に抑えます。外部画像や未解決の変数を含む指定は見本へ持ち込みません。正確な大きさと画像はキャンバスの対象そのもので確認します。

## Option Controls

`text-align`、`flex-direction`、`object-fit`、`animation-play-state`、`scale` の選択ボタンは値を読み上げ名に持ちます。選択中の値をもう一度押すと指定の削除を要求します。継承値やブラウザの既定値をボタンの選択状態に変換しません。共有元の削除が禁止されている場合は書き込みを拒否します。

## Media And Icon Targets

media / icon wrapper を選択しても、Inspector の描画 property は DOM relation から求めた実体 element を対象にします。`object-fit` は descendant `img` / `video`、`stroke-width` は inline `svg` または SVG descendant、`mask-image` / `-webkit-mask-image` は mask child の authored declaration と computed style を表示します。wrapper 自身の `width` / `height` / `color` と、child の描画 property は別行・別 provenance として扱います。

書き戻しは CSS source trace が指す selector と declaration を使います。direct inline / companion winnerは既存declarationを最小差分更新し、read-only project / linked / embedded winnerへのsetはactive media scopeとpriorityを保つ安全なcompanion overrideに限定します。安全なspecificityを構成できない場合は `css-specificity-override-unsafe`、winner再評価が要求値にならない場合は `css-mutation-postcondition-failed` でno-writeにします。read-only winnerだけのremoveは `read-only-css-winner`、longhandがshorthandから解決されているremoveは `shorthand-css-removal-unsupported` になり、元sourceや他subpropertyを変更しません。computed value を wrapper の新規 custom propertyへ複製しません。icon の library / name / source metadata は再取得用 provenance であり、値入力 UI の描画 switch にはしません。

## Web Fonts

Google Fonts を適用すると、ノードとロケール別のどちらでも、選択した書体の CSS2 応答を検査し、`@font-face` だけを `assets/fonts/google-<key>.css` に保存します。HTML の `head` から相対 URL で参照し、選択した `font-family` は元の編集先に保存します。同じリクエストの定義を再利用できる場合は通信しません。取得した書体の一覧が要求と一致しない場合は保存せず、保存先の既存ファイルを上書きしません。取得に失敗した場合や、取得中に選択先・HTML・同名 CSS が変わった場合も編集を適用しません。

フォントファイルはブラウザが `fonts.gstatic.com` から読み込みます。別の配信元を使う場合はプロジェクト内の読取可能な CSS を指定します。手入力した外部スタイルシートを信頼する例外はありません。

## Authored And Computed CSS

Inspector の authored source はproject library、companion CSS、local linked stylesheet、embedded `<style>`、inline `style`を別sourceとして追跡します。source candidateのidentity/kind/editability/orderはAgent graphの `sourceID` / `sourceKind` / `sourceEditable` / `stylesheetOrder` / `sourceOrder` / `inherited` に従います。AppがWebKitから取得する `computedStyle` は現在viewportと実runtimeの表示結果であり、authored valueや書き戻し先へ逆算しません。

Rust のheadless値は全stylesheet candidateと親の継承値を合成した後にcustom property / `var()`を一度だけ解決します。`var()`を含む対応shorthandはraw shorthand provenanceを維持し、最終置換後にlonghand componentを解決するため、Inspectorはcomputed componentを別declarationへ暗黙コピーしません。CSS-wide単一identifierのescapeはsemanticに復号しますが、authored spellingは表示・保存用traceに保持します。

選択情報には実測サイズと「ブラウザの計算値」を表示します。`display`、`position`、`visibility`、`content-visibility` を確認できます。計算値は現在のエンジンから読み取ります。エンジンで見えた値だけを CSS の保存先の判定に使いません。

読めないスタイルシート、解決不能な import、構文の欠落、評価できない条件などによって適用元を保証できないときは、Rust が `incomplete-css-provenance` と `hasIncompleteCSSProvenance` を返します。影響範囲を限定できる場合は対象を絞ります。

`revert` / `revert-layer`は同じauthor origin内の前candidateへ戻さず、継承propertyでは親computed値を表示し、非継承propertyではauthor値を除いてUA fallbackへ委ねたうえで該当propertyをread-onlyにします。Rust の対応CSS値grammarはkeywordだけでなくgeometry、標準unit、typed math、grid track、数値propertyも検証します。無効・未対応なauthored sourceはraw表示を保ったままnode-level incompleteにし、明示した無効値、top-level `;`による別declaration、またはtop-level `!important`のvalue注入は`invalid-css-property-value`でatomicに書込前拒否します。構文上有効な`env()` / `anchor()` / `anchor-size()`はraw authored valueを表示しますが、headlessで安全なresolved winnerを確定できないため該当CSS controlをread-onlyにします。`hidden="until-found"`のheadless fallbackは`content-visibility:hidden`ですが、authored `initial` / `unset` / `visible`はresolved `visible`として表示し、標準`hidden` source intentは変更しません。

不完全な対象もcomputed値と既知authored candidateは表示しますが、該当node/targetのInspector CSS set/remove、複数node CSS編集、Canvas layout CSS操作はread-onlyにし、source bytesを変更しません。Rust の編集 API へ到達した場合も `incomplete-css-provenance-write-blocked` でatomic no-writeになり、node-level guardでは `incomplete-css-node-provenance` も返します。標準`hidden`等のCSS provenanceに依存しないattribute編集は別経路のため維持します。

## Transform Composition

水平反転は `scale: -1 1`、垂直反転は `scale: 1 -1` です。`scale`、`transform-origin` は個別の CSS 宣言として扱い、独立した `rotate` や `transform` の書き換えは行いません。ドラッグ中に使った位置や拡大率は描画状態です。確定した編集命令だけをファイルに保存します。

## Alignment Axes

軸の表示はエンジンの `display`、`writing-mode`、`flex-direction`、`position` に従います。未計測のときは Rust が解決した表示値を使います。

| 表示 | 横書きでの主な項目 |
|---|---|
| Flex の row 系 | 横の主軸は `justify-content`、縦の交差軸は `align-items` |
| Flex の column 系 | 縦の主軸は `justify-content`、横の交差軸は `align-items` |
| Grid | 列・行・整列。Flex の方向は非表示 |
| 通常のフロー | 整列を有効にする方法を補足 |
| `position` が `static` 以外 | 上・右・下・左の指定 |

縦書きではインライン方向が縦になります。ブラウザが返した値は未指定欄のプレースホルダーに使い、複数選択で元の値が異なるときは「複数の値」と表示します。

## 実装と確認

- `AppUI/OpenGraphiteUI.ogp` の Inspector、Field が表示の正本です。製品固有の処理は `Client/inspector.js` と `Client/properties.js`、値の分解と計算は `Client/values.js` にあります。
- `Core/og-core/src/css/` が適用元と編集可否を判断します。`Client/document.js` が実際のページの計算値を返します。
- `Tests/Client/values.test.mjs` では数値、複合値と軸の判定を検査します。`Tests/Host/Editor_test.swift` の `propertyParts`、`layoutContext`、`lessonStyles`、`fontsAndPreferences`、`design` では実際の入力、保存、表示と Undo を照合します。
