# デスクトップ版の検証記録

2026-12-26、OpenGraphite 0.1.0 の開発ビルドを使用。対象は macOS と Windows 11 x64。構成と権限の分離は [アーキテクチャ](../Architecture.md)、操作例は [プレビューの教材](../../public/tutorial-preview-engines.html) と [自分自身のデザインの教材](../../public/tutorial-design-opengraphite.html) に記載した。

**ローカルでの実行範囲**　Mac ではネイティブアプリ、CLI、MCP、3 方式の描画を実行した。Windows は Mac でのクロスビルド、パッケージ検査と試験手順の整備まで。Windows の OS 導入や配布物の公開は行っていない。ブランチへの push で実行される CI の結果は GitHub Actions で確認する。以下で Windows 用の試験を「用意」と記す箇所は、実行結果に含めない。

非表示の WebView を使う操作試験では、保存と描画の完了を別々に確認する。参照部品への CSS 変更は履歴への反映後、更新済みの計測リビジョンと選択枠を待つ。Redo の連打では 5 回の保存を直列に処理するため、履歴の末尾に達してから付箋とガイドを確認し、保存した原稿のバイト列も照合する。これらの待機上限は応答時間の性能基準には使わない。

## 実装計画に対する確認

| 項目 | 結果と検証箇所 |
|---|---|
| OG-01　比較基準 | `b043e11` の CLI と Mac の Release ビルドを分離して保存。旧教材・部品・追加のメディア条件でグラフ、静的出力、編集、時間とメモリを比較。Windows の MSVC ジョブとデスクトップ試験を用意した。 |
| OG-UI-01　最初の制作 | 旧版の OpenGraphite で [UI 原稿](../../AppUI/OpenGraphiteUI.ogp) の部品を作成。選択部品の間隔、保存、Undo、Redo と配置先を実際に確認。 |
| OG-02　共通 API | Rust ワークスペース、CLI、`og-ffi` と Swift、C++ ホストをビルド。ハンドル、エラー返却、解放、非 ASCII パスは Rust と Mac で実行。Windows 用の同一 ABI の試験もリンクした。 |
| OG-03　ページ生成 | HTML と同名 CSS の生成、参照、コンポーネント、スタイル編集、静的展開を `og-core` に集約。旧形式を変換する命令や別実装への切替は設けない。 |
| OG-04　保存と復旧 | `og-storage` で書込直前の変更、ロック、3 件目の失敗、準備・置換中の中断からの再開、HTML、親ディレクトリ、同名 CSS のリンク保護、Undo 直前の保存先変更、復旧前の外部編集、監視の重複・欠落を試験。Windows 固有のファイル占有試験は Windows で行う。 |
| OG-UI-02　製品ビルド | `Scripts/build_client.py` で静的展開と必須操作の検査。不正な原稿の拒否、再生成の一致、両 OS の `Client` と `Examples` の内容一致を確認。 |
| OG-05　操作画面 | Mac でページ作成・複製配置・改名、レイヤー、直接編集、Inspector、履歴、ガイド、注釈、参照、Flow、Focus、スクロールを確認。ペンは合成した入力サンプルで確認した。 |
| OG-06　検証エンジン | 追加パックの検査、遅延起動、異常応答、停止と再起動を試験。選択中の実行ファイルと版を識別し、標準に戻った後の追加子プロセスが 0 であることを計測した。 |
| OG-07　切替と計測 | Mac で標準 → WebKit → Chromium → WebKit → 標準を実行。モード、選択、倍率、参照、原稿と履歴の保持、動画やアニメーションの更新を確認。 |
| OG-08　ツールと配布 | Rust 版 `ogkiln`、標準撮影ヘルパー、MCP、サンプルと UI 原稿の検証、Mac Universal と Windows x64 の製品用 ZIP、別の Windows 試験用 ZIP を確認。 |
| OG-UI-03　次の改善 | 新しい Mac アプリのヘルプから同じデザインを開き、Inspector で編集、再構築、Undo、Redo、再読込を実行。Windows の同じ往復は `Windows/Tests.cpp` で試験できる。 |
| OG-09　教材と判定 | Tutorials 12 本を登録し、同名 CSS とメタデータを同期。Mac の 72 条件を実行。Windows の 72 条件は [Windows の試験手順](../../Windows/README.md) から再現できる。 |

## 品質ゲート

`./Scripts/quality_gate.sh` を標準構成と検証パック導入済みの構成で実行した。パックを有効にした回の内訳を示す。

| 対象 | 検証結果 |
|---|---|
| Rust | 書式、Clippy、通常 63 件と実エンジン 4 件が通過。通常実行で除外される 4 件は同じゲートの別実行で確認した |
| Mac ホスト | Swift Testing で操作試験 20 件を実行。性能用の 1 件は通常ゲートの集計から除き、別の Release 計測で実行した |
| クライアント・MCP | Node.js の試験 33 件が通過 |
| CLI と静的生成 | コマンドと撮影の検査 73 件が通過。製品の UI と再生成した資源が一致 |
| プロジェクト | サンプル 32 グラフ、4,228 ノード、UI 原稿 14 グラフ、774 ノード。両方とも診断 0 件。グラフ数には追加メディア条件を含む |
| 教材 | ページ 12 件、部品 3 件の HTML、同名 CSS と登録の同期を確認 |

## OpenGraphite で OpenGraphite を改善する

Welcome、Editor、Settings の 3 原稿を計 5 箇所に配置し、8 つの部品を共用する。ツールバーにある描画エンジン選択の実体は [engine-picker.html](../../AppUI/public/_components/engine-picker.html) と [同名 CSS](../../AppUI/public/_components/engine-picker.css)。コンポーネントの見本とアプリの操作を分けている。

1. 初回は既存 CLI で間隔を 6 px から 5 px にし、既存アプリの編集モデルと実際の Web キャンバスで 5 px から 4 px に変更。幅は 104 px から 102 px になった。Undo で CSS の元バイト列を復元し、Redo と再読込後にツールバーの配置先でも 4 px を確認した。これが製品原稿の値。
2. 新しいアプリの「ヘルプ」から「OpenGraphite のデザインを開く」を選び、バージョン別のコピーで Editor のインスタンスから Components へ移動。`EditorTests.design()` は実際の Inspector に 8 px を入力して CSS と再構築した画面を検査する。システム表示の実測は 102.33 × 32 px から 110.33 × 32 px。Undo で CSS と外観を戻し、Redo と再読込も確認した。
3. 動作を付けた製品 UI を新たに生成するのは製品ビルド時。ユーザーが開いたプロジェクトに製品の命令を渡さない。確認ウィンドウでは言語・配色などの見本を変更できる。再度ヘルプから開いても利用者が変更したコピーを上書きしない。

画面検証は一時プロファイルと表示しないアプリウィンドウを用いる。`TEST_RUNNER_OG_SCREENSHOTS` を指定してテストすると、パネルとキャンバスの実際の WKWebView スナップショットが記録される。`editor-*.png` はこの 2 面をホストの配置座標で合成したもの。デスクトップ全体や OS のウィンドウ装飾は写らない。


## 描画結果の判定

`Scripts/verify_previews.py` が Tutorials の全 12 ページを 1,180 px と 720 px で開き、PNG と測定 JSON を組にして保存する。OS 標準は各 OS の撮影ヘルパーを使う。部品教材 3 件はページの参照先として使い、単独の画面数には加えない。

| Mac で応答したエンジン | 1,180 px | 720 px | 同じエンジン選択部品の実測 |
|---|---:|---:|---:|
| WKWebView 22625.1.29.11.28 | 12 / 12 | 12 / 12 | 102.33 × 32 px |
| WebKit 27.2、ビルド 2413 | 12 / 12 | 12 / 12 | 102.33 × 32 px |
| Chromium 161.0.8219.4、ビルド 1260 | 12 / 12 | 12 / 12 | 104.69 × 32 px |

- 合計 72 / 72。各条件の測定ノード数の合計は 3,402。エンジン情報、原稿のリビジョン、ビューポート、画像寸法、要素の境界と意図しない重なり、診断を検査した。実行前後の対象ファイルの変更は 0。画素の差は許容し、比較時は OS、バージョン、幅を揃える。WebKit と Chromium はどちらも Playwright 1.66.1 用に固定した検証パックを使った。
- ページ側の「操作」とエディタ側の「選択」は別に試験する。Shadow DOM、スロット、`::part()`、メディア条件、相対 URL、折返し、スクロール、クリック、ホバー、フォーム、別フォントの適用を対象とした。外部フォントを許可した測定では、標準と両パックで 32 px の Inter のテスト文字列が幅 252 px になった。試験中にネットワークを使うケースは必須ゲートと分離している。
- `Tests/Fixtures/stripes.webm` は試験専用の無音動画。Mac の標準表示では、初回の選択枠が 80 × 48 px になった後に 0.5 秒へシークし、文書全体の寸法が同じまま選択枠が 160 × 48 px に更新されることを確認する。両パックでは再生と停止、CSS アニメーションの開始と停止を確認した。追加エンジンでは前の応答完了後に 90 ms 以上空け、操作中の 1 枚に限り画像を順次取得する。直接のテキスト入力、ドラッグによる編集、連続再生の滑らかさを調べる場合はシステム表示を選ぶ。

## 正本と編集結果の照合

- 比較用の同一入力に対し、旧 CLI と新 CLI で 8 通りのページ作成を実行。日本語のファイル名、絵文字、結合文字、深い階層、HTML の特殊文字、言語指定、改行、SVG を含め、8 件とも HTML と同名 CSS がバイト単位で一致した。`.ogp` には元のパスを保存し、HTML からの参照はファイル名を URL に変換する。空白、`#`、`%23` を含むページと部品を作成し、実際に HTTP で両方の CSS を取得するテストを追加した。
- 変更前のサンプルで 16 ページ登録、9 部品登録、メディア条件を変えた 4 件を比較。29 件すべてでノード数が一致し計 4,087 ノード。静的出力 47 ファイルは内容が一致した。グラフには新たに扱う CSS 値と宣言の追跡結果に差がある。
- 旧テストから抽出して入力を重複排除した 184 グラフのうち 181 件で JSON が一致。差のあった 3 件は、壊れた style 要素の由来を確定できないとする診断、子に継承しない `mask-image` の判定、廃止した変換処理に関する警告の除去による。
- 編集比較 36 件で終了コードと診断が一致。HTML は 31 件、CSS は 34 件が同じバイト列で、挿入と移動の字下げや複製後のスタイルの独立性に差がある。対象の登録を示す参照や CSS 情報を含む完全な JSON は 20 件が一致した。
- トークン・言語関連 18 件では 17 件で JSON が一致し、操作後の全ファイルは 9 件で一致。JSON の整形の保持、共通翻訳ランタイム、登録・配置の違いを含む。これらは比較用スナップショットに対する実測で、旧テストの全件一致や変換互換性を保証する値ではない。

## 標準版と検証パックの容量

製品に同梱する `Client` は 23 ファイル、340,175 バイト。編集可能な UI 原稿は 31 ファイル、128,539 バイト、教材を含む Sample は 64 ファイル、4,765,954 バイト。ファイル長の合計を用いた。OS 別ビルドのこれら 3 ディレクトリは内容が一致した。

- Mac は arm64 / x86_64 の Universal 版。アプリ、`ogkiln`、`ogcapture` とライセンスをまとめた開発用 ZIP は約 13.4 MiB。ローカル用のアドホック署名を検証し、展開後に 2 プロジェクトの診断 0 件と 720 × 900 px の標準撮影を確認した。Developer ID 署名や公証済みのリリースではない。
- Windows x64 は LLVM-MinGW による実行ファイル、WebView2Loader、CLI、撮影ヘルパー、データとライセンスを含め約 9.3 MiB の ZIP。マニフェスト記載の 126 ファイルを検査した。別 ZIP の検証用ホストは製品に入らない。Mac ではこの試験用 ZIP を展開し、Mac 版 CLI を明示して共通の検証スクリプトを確認した。MSVC 向けには Rust テストの型検査と静的 CRT 用の `og_ffi.lib` 生成まで実施した。
- 両方の製品から Electron、ブラウザ本体、制御用 Node.js を除外。追加パックは利用者が導入する。Mac arm64 での展開後の使用量は共通部分約 155 MiB、WebKit 約 309 MiB、Chromium 約 379 MiB。両方入れた場合は合計約 843 MiB。


## Mac の実測

Apple M2 Max、macOS 27.0.1、arm64。Release、`ENABLE_TESTABILITY=YES`、試行ごとにプロセスと利用者領域を分離した。[画面計測](../../Tests/Host/EditorPerformance_test.swift) は 1・2・10 ページを各 3 回実行し、時間と常駐メモリは中央値を採用した。教材 01 のフレームを選択し、幅を約 299 px から 296 px に変える。2 枚目以降には 01 に戻る検証用リンクを一時コピー内で追加する。

### 標準表示

| 枚数 | Welcome 準備 | 開く → レイヤー選択可能 | 変更 → CSS 書込 | 変更 → 再計測 | 全体表示操作 → 全ページ | Flow 切替 → リンク表示 |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 337 ms | 246 ms | 15.3 ms | 125 ms | 1.9 ms | 1.5 ms |
| 2 | 330 ms | 254 ms | 15.1 ms | 121 ms | 2.0 ms | 1.7 ms |
| 10 | 331 ms | 291 ms | 15.7 ms | 123 ms | 227 ms | 2.5 ms |

Welcome はウィンドウ初期化から操作可能まで。プロジェクトを開く時刻はその後で、選択中のシートと対応レイヤーが揃うまでを計った。再計測の終点は新しいリビジョンで選択枠に 296 px が反映された時点。全体表示はその時点で読み込み済みのページを再利用する。Flow ではそれぞれ 0、1、9 本のリンクを確認した。

| 枚数 | Welcome | 選択可能 | 編集後 | 全体表示 | Flow |
|---:|---:|---:|---:|---:|---:|
| 1 | 213 MiB | 337 MiB | 402 MiB | 401 MiB | 408 MiB |
| 2 | 211 MiB | 340 MiB | 413 MiB | 412 MiB | 423 MiB |
| 10 | 211 MiB | 349 MiB | 421 MiB | 479 MiB | 480 MiB |

メモリはアプリの RSS、子孫プロセス、ウィンドウ生成後に増えた WebKit XPC の RSS の合計。共有ページの重複や同時に起動した別アプリの影響を受ける近似値。1 ページ条件のウィンドウ生成前は約 92 MiB。Welcome ではパネル 1 面で本体約 128 MiB、WebKit 約 85 MiB。編集時はキャンバスが加わり、選択可能時に本体約 141 MiB、WebKit 約 194 MiB。各列は個別の中央値を丸めている。検証用プロセスは全件 0。

同一機材で `b043e11` の Release を 1 回測定した。教材 01 の同じ 89 ノードを対象に、レイヤー準備まで 652 ms、書き込みまで 25 ms、変更反映まで 161 ms。合算 RSS は準備時約 414 MiB、編集後約 525 MiB。旧版は既存の編集モデルと非表示キャンバス、新版は操作パネルを準備した後のプロジェクト読込から測っている。測定開始位置やウィンドウ条件が異なるため、アプリ全体の起動速度の倍率には換算しない。

### スクロールと描画間隔

非表示の Mac アプリでホイール入力から座標変化を観測するまでを、最初の 5 回を除いて各条件 30 回 × 3 試行計測した。90 回の 95 パーセンタイルは 1・2・10 ページの順に、通常表示 0.65 / 1.33 / 0.82 ms、Flow 0.52 / 0.72 / 0.70 ms だった。これは入力処理とレイアウトの時間。

別に [描画間隔の計測](../../Scripts/benchmark_frames.cjs) で製品のキャンバスに標準表示の画像と測定値を読み込み、独立したヘッドレス環境でパンを再生した。1,200 × 800、DPR 2、最初の 10 回を除く 90 フレーム。通常表示と Flow で WebKit は中央値 17 ms、95 パーセンタイル 18～19 ms、Chromium は中央値 16.7 ms、95 パーセンタイル 16.7～16.8 ms。実際のパネルとホストの通信やハードウェアへの表示を含む FPS は計測対象外。


### 追加パックの選択

同じ条件で導入済みの 2 パックを一時領域に複製し、WebKit → Chromium → システムを 2 周した。数値は選択から「対象 1 枚 / 全ページと Flow リンク」が揃うまでの秒数。初回にはファイル検査と起動を含み、ダウンロードやコピーは含めない。再訪でもエンジンは起動し直す。

| 枚数 | WebKit 初回 | WebKit 再訪 | Chromium 初回 | Chromium 再訪 | 最後の標準復帰 |
|---:|---:|---:|---:|---:|---:|
| 1 | 5.59 / 5.59 | 1.39 / 1.39 | 3.13 / 3.13 | 1.11 / 1.11 | 0.22 / 0.23 |
| 2 | 5.58 / 5.93 | 1.38 / 1.74 | 3.18 / 3.45 | 1.10 / 1.34 | 0.22 / 0.26 |
| 10 | 5.66 / 8.66 | 1.55 / 4.56 | 3.13 / 5.59 | 1.15 / 3.57 | 0.19 / 0.59 |

| 枚数 | WebKit 初回の合算 RSS | Chromium 初回の合算 RSS | 最後の標準復帰 |
|---:|---:|---:|---:|
| 1 | 944 | 1248 | 440 |
| 2 | 1005 | 1262 | 453 |
| 10 | 1141 | 1420 | 535 |

メモリは MiB。各段階で全シートが揃ってから採取した。最後のシステム表示では全試行で追加子プロセスが 0 に戻った。OS 側の WebView と画像キャッシュは残り得るため、常駐メモリは切替前と同じ値には戻らない。

## 再現方法

リポジトリ直下で [ビルド環境](../../README.md#build) を用意する。次のコマンドは作業中のプロジェクトを直接変更しない。品質ゲートは起動中の OpenGraphite を終了するため、実行前に編集内容を保存する。

```sh
./Scripts/quality_gate.sh
./Scripts/ogkiln screenshot page SampleProject/OpenGraphiteSample.ogp \
  --page-id tutorial-preview-engines --width 720 --height 900 \
  --output build/verification/standard.png --engine system --json
python3 -B Scripts/verify_previews.py --engine system
python3 -B Scripts/benchmark_macos.py --repeat 3
```

追加パックを使う試験では、設定または [CLI](../../README.md#preview-engines) から両方を用意する。`OG_TEST_PREVIEW` はゲートが複製する導入済みパックの場所。通常の CLI は `OPENGRAPHITE_STATE_HOME` 配下を参照する。

```sh
packs="${OPENGRAPHITE_STATE_HOME:-$HOME/Library/Application Support/OpenGraphite}/Preview"
./Scripts/ogkiln engine list --json
OG_TEST_PREVIEW="$packs" TEST_RUNNER_OG_SCREENSHOTS="$PWD/build/verification/macos-ui" \
  ./Scripts/quality_gate.sh
python3 -B Scripts/verify_previews.py
python3 -B Scripts/benchmark_macos.py --packs "$packs" --repeat 3 \
  --output build/verification/performance-packs
```

`build/verification/macos/results.json` の `expected`、`passed`、`changed` を確認する。同じ場所にエンジンごとの PNG と測定値がある。`performance/results.json` と `performance-packs/results.json` の `samples` は各試行、`summary` は集計値。エンジン別に比較する際は同じバージョンの組を使う。

ヘッドレスのフレーム計測だけに `playwright-core@1.66.1` が必要。次は Mac arm64 版の例。`NODE_PATH` は同モジュールを入れた開発用の `node_modules` を指定する。

```sh
base="$packs/1.66.1/macosx_11_0_arm64"
python3 -B Scripts/build_client.py --cli Core/target/release/ogkiln \
  --output build/verification/frame-app --without-examples
client=build/verification/frame-app/Client
node Scripts/benchmark_frames.cjs "$client" build/verification/macos webkit "$base/webkit/pw_run.sh"
node Scripts/benchmark_frames.cjs "$client" build/verification/macos chromium \
  "$base/chromium/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
```

### Windows の確認範囲

[試験手順と要件](../../Windows/README.md) に、製品と試験用 ZIP の組、MSVC によるネイティブビルド、WebView2 単独の 24 件、両パックを使う 72 件、手動の確認項目を記した。Windows ホストはウィンドウ型 WebView2 と子ウィンドウのクリッピングでパネルを避ける。Windows 上の起動、実際のロック動作、IME、100 / 125 / 150 % 表示、支援技術、ペン機器の動作は今回の Mac 上の結果から判定できない。Mac の Intel 実機、実ペンでの筆圧や傾き、読み上げ順の実機確認もこの記録には含めない。
