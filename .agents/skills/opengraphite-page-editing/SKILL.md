---
name: opengraphite-page-editing
description: "OpenGraphite リポジトリまたは OpenGraphite project の page / component HTML を編集するとき、またはOpenGraphiteの機能追加・改修・削除に合わせてTutorials教材を同期するときに使う。特に public/、public/_components/、public/locales/、.ogp に登録されたpages/components、tutorial HTML/CSS、annotation、Guide、preview metadataを更新するときに、ページ編集の思想と判断原則を確認するために使う。"
---

# OpenGraphite ページ編集

OpenGraphite 管理下の page / component HTML を編集するときの思想を示す skill である。ここには実装上の契約や操作手順を置かない。ページ編集時の判断が OpenGraphite の設計思想から外れないようにするためだけに使う。

## 責務の委譲

具体的な契約、操作、検証方法はこの skill では定義しない。必要に応じて次の資料へ委譲する。

- HTML / CSS / runtime / preview / resource の契約: `Docs/specs/SourceOfTruthContract.md`
- CLI / MCP / graph / node edit / diagnostics の契約: `Docs/specs/AgentInterface.md`
- OpenGraphite の設計思想と判断基準: `Docs/specs/DesignPhilosophy.md`
- 機能変更と `Tutorials` 教材の同期規約: `Docs/rules/TutorialSynchronizationStandards.md`
- リポジトリの build / test / quality gate / sample project の扱い: `README.md`
- `OpenGraphite.css`、optional `data-og-*`、標準 HTML/CSS、operation capability、component の説明: `opengraphite-css-contract`

この skill と詳細資料が食い違う場合は、詳細資料を優先する。この skill は方針を思い出すための入口であり、正本の代替ではない。

## 編集思想

- Web 標準の source files を正本として扱う。OpenGraphite のページ編集は、独自の中間表現を作るためではなく、最終成果物になり得る source を直接整えるために行う。
- `public/` のページ編集は、OpenGraphite が実際の Web deliverable を扱えることの自己検証でもある。ホームページやドキュメントページを例外的な手作業の成果物として扱わない。
- OpenGraphite.app、CLI、MCP、browser、AI agent は、同じリポジトリ上の source を見て協業するための入口である。どの入口を使っても、最終的な説明は source files に戻るべきである。
- 通常キャンバスは画面周辺と選択中のカードからプレビューを読み込む。離れたページの Layers や Inspector を確認するときは、そのページを選ぶ。Flow は全ページのリンクを調べる。外部保存の確認では、変更した HTML と同名 CSS、参照元に反映された内容を確認する。相対リンクは文書の有効な `base` を基準に調べる。非選択中に HTML を外部保存したページでは、次の編集を取り消すと外部保存後の状態に戻ることも確認する。通知と履歴の計測手順は `Docs/investigations/CanvasPerformance.md` を参照する。
- 生成したページの見た目と編集先を、配布先でも追跡できる形で残す。コンポーネント内のスタイルは公開範囲を守り、共有 CSS、書体の定義、同名 CSS の出典を後から確認できる状態にする。新規作成で上書きを指定する前に、保存先が登録済みの HTML や同名 CSS と重ならないことを確認する。ファイル名を変えたら、同じ HTML を使う全カード、テンプレート内の参照、静的出力の相対 URL も確認する。
- 部品を手書きの HTML に配置する場合は `link[rel=opengraphite-components]` で必要なマスターを読み込み、原稿表示用のランタイムも確認する。`ogkiln validate` と `build` は登録ページで部品が展開できるかを検査する。
- ページの見た目、構造、文言、preview state、project metadata の責務を混ぜない。便利さのために正本の境界を曖昧にしない。
- キャンバス前面の付箋と手書きは `.ogp` の collaboration annotation であり、page content ではない。注釈を実装指示として扱う場合も、明示的に source edit を実行するまでは HTML / CSS / build output へ混ぜず、実装結果は通常の Web source として保存する。
- 既存機能で自然に編集できない場合は、ページを迂回して壊れやすい例外運用を増やすのではなく、OpenGraphite 側の不足として捉える。
- 不足機能を追加するときは、短期的な作業効率よりも、source-of-truth model、Web 標準としての可読性、リポジトリ上でのレビュー可能性を優先する。
- ユーザーが観察できる機能を追加・改修・削除するときは、最も近い既存教材を更新するか独立した教材を追加し、実装、仕様、テスト、Sample `.ogp` と同じ変更単位で同期する。教材を更新しない判断は、利用者が観察できる挙動を変えない場合に限る。
- `public/`、教材、Sample、AppUI は現行の HTML、CSS と `.ogp` で編集する。読み込みだけでファイルを更新しない。未注釈の標準 HTML は対象の配置と最新の `reference` で確認・編集できる。編集後に一時参照を取り直す。永続参照が必要なときだけ `node adopt` の提案を確認し、提案が指す同じソースに明示適用する。
- アプリの画面や部品は `AppUI/OpenGraphiteUI.ogp` を開き、通常のプロジェクトと同じ Inspector または Rust 版 `ogkiln` で変更する。`Client/` に操作を実装し、製品画面の HTML / CSS はデザイン原稿に置く。確認ウィンドウで言語、配色、メニュー、寸法を確認し、Undo と再構築を試す。配布版の編集用コピーとリポジトリの原稿を区別する。
- HTML の登録・移動では、`htmlRoot` 以下でリンクを経由しない実ファイルのパスを使う。同名 CSS がシンボリックリンクの場合、リンク先の実体は他の原稿と共有されている可能性がある。改名や削除が拒否されたら参照先を確認し、リンク先を直接書き換えない。
- 表示確認は標準エンジンを基準にし、追加の WebKit と Chromium は導入済みの場合だけ選ぶ。`screenshot page` / `node` の `--details` で実際のエンジンと文書版を記録する。OS、ビルド、言語、幅、テーマ、フォントの条件を揃えて差を確認する。`Scripts/verify_previews.py` は教材一覧の一括検証に使う。再生中の動画と CSS アニメーションは「ページを操作」で選択カードの変化を調べ、滑らかさはシステム表示で確認する。
- `data-i18n-key` がある場合は `i18n inspect --key` で本文と翻訳先を区別する。言語別の JSON の変更には同じ言語の `expected` を使う。見本の切替だけで `.ogp` や訳文を書き換えない。
- class や生成物や editor-only state を、OpenGraphite が信頼する主要な編集正本へ昇格させない。
- ページ編集の完了判断は、見た目が一度整ったかではなく、OpenGraphite の正本モデルに沿って継続的に編集、検証、配布できる状態になっているかで行う。

## CLI と公開サイトの確認

- リポジトリ直下で `npm run pages` を実行すると、`ogkiln build` が生成した公開サイトだけを空きポートで確認できる。ターミナルに表示された URL を使う。原稿の変更後は Ctrl+C で停止し、再実行する。
- `node query` の `--id-contains`、`--tag`、`--text-contains`、`--capability` などで対象を探す。`--id` に完全な `ogref:node` または `ogref:component-node` を渡す場合は配置指定を省略できる。併記する場合は同じ配置を指すことを確認する。
- `--dry-run` は `node adopt` だけで使える。通常の編集を試す場合は `SampleProject`、`public`、`CSS` を同じ一時ディレクトリへコピーしてから操作する。未対応の引数は実行前に拒否される。本文にフラグ名を入力するときは `--value=--dry-run` のように指定する。
- 公開サイトは `home`、`downloads`、`docs` と各 `-eng` の配置で同じ HTML を共有する。日英の表示、狭い画面のナビゲーション、静的出力のリンクと部品を確認する。公開用の資源を追加したら `Scripts/pages.mjs` の対象を更新し、`npm run pages -- --output <空のフォルダ>` で書き出す。
- GitHub Pages には `main` への push 後に公開用の出力だけをデプロイする。公開先との比較には翻訳の絞り込み後に自動生成する `site.sha256` を使う。教材だけの変更ではこの一覧が変わらないことを確認する。アプリのバージョンやビルド番号が変わる場合は `Docs/release/README_dev_main_github.md` のリリース手順も実施する。
- 公開ドキュメントは機能ごとに単独で参照できるよう、必要なファイル、操作、確認方法を示す。教材やサンプルの ID に依存させない。コマンド例を変えたら `Scripts/verify_workspace.py` で新規プロジェクトから実行し、日英の検索と見出しへの直接リンクを確認する。
- 教材はアプリの「チュートリアル」から開く。Pages と Components の Tutorials で順序とファイル名を確認する。サンプル全体の `ogkiln build` には教材も含まれる。教材の一覧・個別リンク・専用ファイルは公開サイトから除外する。
- 公開サイトの英語版は `?lang=eng` で開く。ページの言語タグは `en`、翻訳資源とアプリでの見本の言語は `eng`。言語切替時にページ内の見出しと移動先の言語も保たれることを確認する。
- 長い文書は `screenshot page --full-page` と `screenshot node` に同じ `--width`、`--height` を渡し、`--details` の表示領域と要素の位置を照合する。画面外の切り抜きは画像の内容も確認する。

## 判断基準

迷った場合は次の順に考える。

1. 編集後の source files は、そのまま Web 成果物として読めるか。
2. 変更理由と責務境界は、リポジトリ上の資料と source から説明できるか。
3. OpenGraphite の UI、CLI、MCP、AI agent が同じ正本を扱う協業モデルを保てているか。
4. 例外的な手作業ではなく、次回以降も OpenGraphite の経路で自然に編集できるか。
5. 公開リポジトリへ置いても、ユーザー固有情報、生成物の混入、別正本化を招かないか。
6. 変更後のユーザーワークフロー、名称、制約、保存先、表示結果が対応する `Tutorials` 教材にも反映されているか。
