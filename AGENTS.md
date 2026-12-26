# Codex グローバルカスタムプロンプト

- 返信は特段の指示がない限りすべて自然な日本語で行うこと。
- 技術用語やコマンド名は必要に応じて原語（英語）を併記してよい。
- ユーザーが別言語での回答を明示的に求めた場合のみ、その指示に従う。
- ログやコード片など引用部分は原文を尊重しつつ、必要があれば簡潔な日本語の補足を加える。
- リポジトリ直下の `README.md` を参照し、プロジェクトの規約について記述があった場合は厳守する。

## OpenGraphite 作業ルール

- `project.yml` を XcodeGen の正本として扱い、`OpenGraphite.xcodeproj` は生成物として直接編集しない。
- Swift コードを追加・変更する場合は `Docs/rules/DocumentCommentStandards.md` に従い、主要な型と関数へ `///` ドキュメントコメントを付与する。
- テストを追加・変更する場合は `Docs/rules/TestingStandards.md` に従い、Swift Testing の `@Suite` / `@Test` と Given/When/Then コメントを用いる。
- ユーザーが観察できる機能を追加・改修・削除する場合は `Docs/rules/TutorialSynchronizationStandards.md` に従い、対応する `Tutorials` 教材、同名 companion CSS、Sample `.ogp` metadata を同じ変更単位で同期する。
- TODO 文書を追加・更新する場合は `Docs/operations/TODO/GOVERNANCE.md` と `Docs/operations/TODO/TEMPLATE.md` に従い、残タスクだけを直列化して管理する。
- 作業指示、利用者向け説明、エージェント向け知識、仕様、開発規約、運用手順、リリース手順、自動化定義、検証入口は、実装と同じリポジトリ資源として扱う。
- 挙動、正本モデル、ディレクトリ責務、検証ハーネス、リリース手順を変える場合は、関連する実装、テスト、資料、skill、workflow を同じ変更単位で更新する。
- 1つの挙動変更に必要な資源を、理由なく別々のコミットへ分断しない。
- コード、設定、ドキュメント生成に関わる変更を完了する前に、品質ゲート `./Scripts/quality_gate.sh` を必ず完走させる。
- 品質ゲートが失敗した状態で作業を完了してはならない。外部要因で実行できない場合のみ、理由と未確認範囲を明記してユーザーへ報告する。

## ディレクトリ責務

| 場所 | 管理対象 |
|---|---|
| `Core/og-core/` | 現行の .ogp、HTML、CSS、翻訳、部品、編集、履歴、静的出力、プレビューの入力 |
| `Core/og-storage/` | 保存、復旧、競合、監視、OS ごとのパスと置換処理 |
| `Core/og-ffi/` | C ABI、ウィンドウごとの状態、利用者の編集用コピーとデザイン確認用の一時出力 |
| `Core/og-preview/`、`Preview/` | 追加パックの固定カタログ、整合性確認、起動、制御、終了 |
| `Core/ogkiln/`、`Scripts/ogkiln` | 共通コアを使う CLI と開発用ラッパー |
| `App/Sources/Host/`、`App/Resources/` | AppKit、WKWebView、ダイアログ、メニュー、OS 入力とアプリ資源 |
| `Tools/ogcapture/` | macOS 標準エンジンの CLI 撮影ヘルパー |
| `Windows/` | Win32、WebView2、撮影、ネイティブ試験、ビルド、梱包と検証 |
| `AppUI/` | OpenGraphite 自身の編集可能な正本。`OpenGraphiteUI.ogp`、ページ、同名 CSS、共通部品、トークン |
| `Client/` | 製品専用の UI 操作、キャンバス、入力処理、計測コードとバインディング定義 |
| `Scripts/`、`script/` | ビルド、品質ゲート、起動、配布、署名、計測、検証とリリース補助 |
| `Tests/Host/`、`Tests/Utilities/`、`Tests/Client/`、`Core/*/tests/` | Swift Testing、ブラウザに依存しない JS 検査、Rust 統合試験。Rust 単体試験は対象 crate に置く |
| `MCP/OpenGraphite/` | `ogkiln` に委譲する MCP サーバー、試験と資料 |
| `CSS/`、`public/`、`SampleProject/` | 配布 CSS、公開サイト、教材、同名 CSS、部品、静的資源、翻訳、サンプルの登録情報 |
| `Docs/`、`.agents/skills/`、`.github/workflows/` | 仕様、規約、運用、リリース、調査、作業知識と CI |
| `project.yml`、`Configs/` | macOS 構成と製品バージョン、ローカル設定 |
| `OpenGraphite.xcodeproj/`、`Core/target/`、`.build/`、`build/`、`dist/`、`.temp/` | 生成物、ビルドキャッシュ、試験記録、配布物、一時出力 |

## ハーネス対応

- 製品の見た目は `AppUI/OpenGraphiteUI.ogp` で編集する。該当する Pages / Components を開き、正本への変更、`ogkiln validate`、生成後の画面を確認する。生成済み `Client/index.html` や OS 固有ホストへの外観の複製を避ける。
- HTML、同名 CSS、Web 標準セレクター、`.ogp` の配置に関する変更は、アプリ自身のデザインと公開サイトの両方で検証する。編集 API は Rust、OS 固有処理はホストまたはターゲットごとの実装に置く。
- 製品の操作権限と作業中の HTML を分離する。公開用 `OpenGraphite.runtime.js` にファイル操作を持たせない。標準版には追加ブラウザや Node.js を同梱しない。利用者の明示操作なしにパックをインストールしない。
- `./Scripts/quality_gate.sh` は実行中アプリの停止、Rust の整形と静的検査、コア試験、XcodeGen、Swift Testing、CLI ビルド、両プロジェクトの診断、教材同期、MCP、共通クライアント、CLI、標準撮影と製品再生成を順に検査する。
- 追加パックを検査するときは `OG_TEST_PREVIEW` を導入済みの `Preview` ディレクトリに向ける。`Scripts/verify_previews.py` は全教材をエンジンと幅ごとに撮影し、出力と正本の不変性を調べる。
- Windows の確認手順は `Windows/README.md` を使用する。Mac のクロスビルド、Windows の CLI 試験、対話デスクトップの画面試験は実行結果を分けて記録する。
