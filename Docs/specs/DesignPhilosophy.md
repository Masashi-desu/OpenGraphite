# OpenGraphite Design Philosophy

OpenGraphite は、Web 標準ファイルを編集可能な正本として扱うデザインアプリです。デザインツール内の独自 IR を最終成果物へ変換するのではなく、Web で配布される source files そのものを開き、読み取り、編集し、保存します。

## Core Principle

Web 標準の source files が公開成果物の正本です。通常の page DOM は HTML が担い、共通描画は CSS、参照展開は必要に応じて runtime または build、キャンバス配置、preview state、公開成果物に含めない協業用注釈は project metadata が担います。

OpenGraphite は HTML / CSS / Web Components / project runtime が既に表している描画や振る舞いへ、独自属性による別の「正しさ」を追加しません。DOM semantics、CSS cascade、computed style、Custom Elements、`template` / `slot` / `part`、通常の host attribute が公開成果物の挙動を決め、Canvas、Layers、Inspector、CLI、MCP はその同じ実装を読み取る薄い編集面として動作します。

OpenGraphite annotation を持たない HTML も通常の Web resource として扱います。`data-og-id` / `data-og-internal-id` は AI と人が長期に同じ node を指す必要がある場合だけ付与する optional identity であり、resource の open、preview、inspection、無編集保存を adoption とみなしません。既存の標準 `id` や安全な selector で十分な場合はそれを優先し、永続的な agent reference が必要になった時だけ dry-run と source diff を確認できる明示 adoption を行います。

この原則をアプリ自身にも適用します。`AppUI/OpenGraphiteUI.ogp` を開いて操作画面を作り、部品を再利用し、保存した内容を同じ編集コアでビルドします。OS ごとの違いはウィンドウや入力、ファイル操作の境界に閉じます。

`OpenGraphite.app` が表示している source files と、ブラウザで表示する HTML/CSS/JS は同じリポジトリ内の Web 標準ファイルです。編集結果は独自デザイン IR へ複製せず、開いている source files へ直接反映されます。

component 参照を使う場合、Pages の source HTML は軽い参照を保持できます。小規模なプロジェクトは runtime で表示時に展開し、性能や SEO を重視する場合は build で静的 HTML を生成できます。これは `.fig` や `.pen` のような別正本を作るものではなく、Web 標準 source files から決定的に生成される配布形態です。

この方針により、OpenGraphite の成果物はアプリに閉じません。HTML、CSS、画像、locale resource などの Web 標準ファイルがそのまま成果物になり、リポジトリ上でレビュー、配布、ホスティングできます。

## Repository-Synchronized Interface

OpenGraphite は、リポジトリに置かれた HTML、CSS、画像、実装 runtime、project metadata を正本として読み取り、その内容をアプリ内の表示と編集状態へ同期します。Canvas、Layers、Inspector は独自のコピーではなく、リポジトリ上のファイル構造と現在値を反映するインターフェースです。

この同期モデルにより、ユーザーと AI は同じリポジトリ内容を見ながら協業できます。AI がコードやドキュメントとして変更した内容は OpenGraphite 上の表示に反映され、OpenGraphite で行った編集はリポジトリの正本ファイルへ戻ります。OpenGraphite は、デザインツール、コードエディタ、AI エージェントが同じ成果物を扱うためのインターフェース体験を提供します。

## In-App Cache Synchronization

ウィンドウごとに一つの編集セッションを持ち、作業中の入力やドラッグを画面へ反映します。確定操作は同じ版を参照して順番に処理し、キャンバス、レイヤー、Inspector の内容を揃えます。確定前に外部で原稿が変わった場合は競合を伝え、先に書き込まれた内容を保護します。

選択、ズーム、検証用エンジン、パネルの開閉はセッションの状態です。表示確認のための切り替えは原稿を変更しません。

## Responsibility Principles

OpenGraphite は、意味、編集情報、デザイン値、描画規則、project metadata を分離します。

- 標準 HTML の tag、attribute、ARIA、DOM content は、意味と操作 capability の根拠を担う。
- node は単一typeへ分類せず、project root、native / custom element、link、direct text、children、media / SVG / mask、ARIA、computed displayのevidenceから操作ごとのcapabilityを複数持てる。legacy type hintは意味や描画を上書きしない。
- 標準 CSS source は authored value、selector、cascade、responsive / state scope、書き戻し provenance を担い、選択したエンジンの computed style は現在の描画値を担う。
- Custom Elements、`template`、`slot`、`part`、host attribute と project runtime は component の構造と振る舞いを担う。
- `data-og-id` / `data-og-internal-id` は optional な協業 identity、`data-og-component` と source internal ID は標準 DOM だけから復元できない component / node reference を担う。
- その他の永続 `data-og-*` は、標準 Web から復元できない binding、編集 policy、resource provenance に限定する。
- `OpenGraphite.css` は OpenGraphite annotation のない resource に描画既定値を強制せず、project token と標準 Web から復元できない限定的な affordance だけを共有する。legacy compatibility readerやglobal hidden ruleの責務を配布CSSへ持たせない。
- `.ogp` は、source files の複製ではなく、プロジェクト解決、一覧、キャンバス配置、preview metadata、Chapter / Collection 単位の協業用注釈を担う。
- 現行のファイル形式を直接読み書きします。開いたときに標準 HTML に注釈を自動追加したり、既存の宣言を別の表現に置き換えたりしません。

class、標準 `id`、tag selector、attribute selector は通常の authored CSS として同等に読み取ります。OpenGraphite は特定 selector 形式を主要な正本へ昇格させず、selector の specificity、source order、inheritance、`!important`、at-rule scope を保持したまま、既存 declaration または安全な新規 rule へ最小差分で書き戻します。

詳細な属性、CSS 値、runtime、build、preview mock、text resource の境界は [SourceOfTruthContract.md](SourceOfTruthContract.md) に定義します。

## Project Metadata Principle

`.ogp` は source files の代替表現ではありません。DOM 構造、本文、主要なデザイン値を `.ogp` に複製しないことを原則とします。

`.ogp` が持つべき情報は、リポジトリ解決、ページや Collection の一覧、キャンバス配置、表示サイズ、zoom 初期値、editor preview 用 metadata、Chapter / Collection の前面に置く付箋・手書き注釈の範囲に留めます。注釈は DOM やデザイン値の複製ではなく、メモ、レビュー資料、AI へのマルチモーダル指示として editor 内だけで使う project metadata です。公開リポジトリで共有できるように、永続化する path は相対参照を基本とし、ユーザー固有の絶対パスを正本へ固定しません。

注釈の保存 schema、座標、Sidecar、agent access、成果物との境界は [CanvasAnnotations.md](CanvasAnnotations.md) を正本とします。

## Reference Principle

component instance は master の構造を共有し、差分は明示された slot、page companion CSS 上の instance override、または runtime / locale resource として source に保持します。生成 DOM は正本ではありません。

同じ考え方で、component placement の表示 clone も正本ではありません。clone を直接分岐編集するのではなく、保存対象を参照元 node、placement host の表示枠 override、または preview mock metadata へ分けます。

この原則により、再利用と個別差分の境界が file 上で説明可能になります。instance や placement の見た目が異なる場合でも、何が共有で何が個別差分なのかを source files から追跡できます。

## Rendering Principle

アプリの操作画面は OS 標準の WebView で描画します。ページのプレビューではシステム、WebKit、Chromium を選べます。同じソースでも文字幅、折り返し、寸法や対応機能には差があるため、現在の表示条件で選択したエンジンの計測結果を示します。

描画規則は標準 CSS property と project-authored selector を中心に記述します。ページ固有の見た目は同名 companion CSS または page が通常参照する stylesheet に置き、app 内描画とブラウザ描画の差分は CSS と project runtime から説明できるようにします。computed style は描画結果の観測値であり、書き戻し先は source AST 上の declaration provenance から別に決定します。

## Editor Principle

OpenGraphite のエディタは、source files の上に編集体験を重ねる薄いレイヤーです。

- 操作画面の描画方式を保ったまま、キャンバス内のページだけを別エンジンで検証する。
- 通常の DOM node を Layers に反映し、annotation の有無と reference stability を区別する。
- 選択状態を Canvas、Layers、Inspector で同期する。
- 選択と作業中の入力はセッションで共有し、書き込みの確定と失敗を区別する。
- Inspector の design value 編集を companion CSS へ、構造や参照の編集を HTML へ反映する。
- Chapter / Collection の協業用注釈は WebView card 群の前面レイヤーへ表示し、`.ogp` だけへ保存する。
- HTML 内の自然なスクロールやブラウザ挙動をできるだけ尊重する。

公開ページの挙動を変える OpenGraphite 機能は、最終的に Web 標準ファイルに説明可能な形で落ちることを優先します。一方、公開成果物に含めない注釈は明示的な editor-only 例外として `.ogp` に隔離し、HTML / CSS / runtime / build 出力を変えません。

## Design Constraints

- Source files はブラウザで単独表示できること。
- `OpenGraphite.app` がなくても成果物を確認できること。
- `.xcodeproj` は生成物であり、`project.yml` を XcodeGen の正本とすること。
- 生成物、ユーザー固有の絶対パス、秘密情報を正本ファイルへ混ぜないこと。
- 独自 IR の肥大化で source-of-truth model を曖昧にしないこと。
- app 内描画とブラウザ描画の差分は CSS / runtime / contract 側で説明できるようにすること。

## Decision Heuristics

実装判断で迷った場合は、次の順で優先します。

1. 編集後の source files が、そのまま Web 成果物として読めるか。
2. 描画と振る舞いが標準 HTML / CSS / Web Components / project runtime から決まり、OpenGraphite 固有の描画正本を増やしていないか。
3. OpenGraphite metadata は、optional identity、component / node reference、binding / policy / provenance のように標準 Web から復元できない情報だけか。
4. `.ogp` が source の複製ではなく、プロジェクト管理情報に留まっているか。
5. app 内で同じ値を表示する複数経路が、永続化前の cache 現在値で同期しているか。
6. 公開リポジトリへ置いてもユーザー固有情報を含まないか。

この優先順位に反する機能は、短期的に便利でも OpenGraphite の設計思想から外れるものとして扱います。
