# Windows x64 版のビルドと動作確認

対象は Windows 11 x64 と Microsoft Edge WebView2 Evergreen Runtime。製品は `OpenGraphite.exe`、`WebView2Loader.dll`、リソース、`ogkiln.exe`、`ogcapture.exe` を同じフォルダで使用する。OS の WebView2 が操作画面と標準キャンバスを表示する。任意の描画エンジンは利用者ごとに管理する。

## Mac から作成した ZIP を試す場合

同じビルドの `OpenGraphite-<version>-windows-x64.zip` と `OpenGraphite-<version>-windows-x64-tests.zip` を空の作業フォルダで展開する。直下に `OpenGraphite\` と `OpenGraphiteTests\` が並ぶ。エディタを使う場合は `OpenGraphite\OpenGraphite.exe` を起動する。単体の実行やスクリーンショットにテスト用 ZIP は不要。

テスト用 ZIP には同じ Rust コアにリンクした専用ホスト、検証スクリプト、UI の原稿、テストと教材が入る。開発用の試験には Python 3.9 以降と Node.js 22 以降を用意する。リポジトリの取得や再コンパイルは不要。次の例は上記の作業フォルダからコマンドプロンプトで実行する。

```bat
python -B OpenGraphiteTests\Windows\verify.py --package OpenGraphite
python -B OpenGraphiteTests\Windows\verify.py --package OpenGraphite --desktop
```

最初のコマンドは PE とパッケージの構成、同梱 CLI の動作、MCP、共通クライアント、静的出力、UI の再生成を確認する。二つ目は対話可能なデスクトップで WebView2 と画面試験を追加する。テストに使う原稿とプロファイルは一時領域へ分離する。通常利用者の設定を読み込まず、追加パックのないシステム表示を検証する。

追加エンジンが必要なときだけ製品の設定で WebKit と Chromium を導入する。Windows 用の両パックを導入済みなら、テスト用コピーを指定して比較する。

```bat
python -B OpenGraphiteTests\Windows\verify.py --package OpenGraphite --desktop --packs "%LOCALAPPDATA%\OpenGraphite\Preview"
```

- 終了コード 0、`desktop.jsonl` の `ready` から `no-overwrite` までの通過、`results.json` の `passed == expected` と `changed == []` を確認する。
- 結果は `OpenGraphiteTests\build\verification\windows` にある。`--output` で別の出力フォルダを選べる。エンジン別の PNG と JSON に、使用した版、ビューポート、要素位置が残る。
- `--desktop` では教材 12 本 × 2 幅で 24 件。`--packs` も指定すると 3 エンジンで 72 件。追加エンジンの名前と実際に応答した版を照合する。画素の完全一致は合格条件に含めない。
- チェックアウトから実行する場合は、リポジトリ直下で `python -B Windows\verify.py --desktop` を使用する。既定の製品は `build\Windows`、試験用ホストは `build\WindowsTests`、結果は `build\verification\windows` に置く。

## ビルド

### macOS からクロスビルド

Rust の macOS ホスト環境と Python 3 を用意する。初回は WebView2 SDK、nlohmann/json、LLVM-MinGW を取得する。nlohmann/json のヘッダーとライセンスは、同じ公式リリースの `json.tar.xz` から取り出す。`Windows/build.py` に固定したバージョンと SHA-256 で照合して `.build/windows` にキャッシュする。

```sh
rustup target add x86_64-pc-windows-gnu x86_64-pc-windows-msvc
python3 -B Windows/build.py --zip --test-tools
cargo check --manifest-path Core/Cargo.toml --locked --workspace --tests --target x86_64-pc-windows-msvc
CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS='-C target-feature=+crt-static' \
  cargo rustc --release --locked --manifest-path Core/Cargo.toml --target x86_64-pc-windows-msvc -p og-ffi -- --print native-static-libs
python3 -B Windows/verify_package.py build/Windows
python3 -B Scripts/verify_workspace.py --compare-client build/Windows/Client
```

GNU ターゲット向けに Win32 ホスト、CLI、撮影ヘルパー、検証ホストをリンクする。MSVC ターゲットは `cargo check` でテストまで型検査し、`cargo rustc` で `Core/target/x86_64-pc-windows-msvc/release/og_ffi.lib` を生成して、`/MT` 用のリンク依存を確認する。MSVC でのアプリの最終リンクと実行は Windows 環境で確認する。両 OS の UI を同一原稿から再生成し、ファイル単位で比較する。最後の行は Mac 用 CLI が必要なので単独実行時は先に `./Scripts/ogkiln --version` を実行する。これらの検査だけでは Windows のプロセス起動、WebView2 の描画、ファイルロックやペン入力の結果は判定できない。

### Windows でネイティブビルド

Visual Studio の「C++ によるデスクトップ開発」、Windows SDK、Rust MSVC、Python 3、検証用の Node.js を用意する。リポジトリ直下で x64 Native Tools Command Prompt を使う。

```bat
rustup target add x86_64-pc-windows-msvc
cargo test --locked --manifest-path Core\Cargo.toml --workspace
python -B Windows\build.py --zip --test-tools
python -B Windows\verify.py --desktop
```

両経路とも、`project.yml` のバージョンから `version.h` を生成してから、リソースと C++ ソースをコンパイルする。初回ビルドに生成済みのヘッダーは不要。`dist` に製品 ZIP と試験用 ZIP を分けて作る。`--test-tools` を省略した場合は試験用実行ファイルを作らない。製品と試験用ホストは同じビルドから取得する。`package.json` のファイル一覧と SHA-256 を照合し、余分な DLL、開発用ランタイムや検証ブラウザの混入を検出する。署名、インストール、外部公開は行わない。

## Windows 実機での補足確認

| 操作 | 確認する結果 |
|---|---|
| 新規プロジェクトに日本語、空白、絵文字を含むパスを使う | 保存、再起動、同じページの再読込が成功し、文字化けしない |
| Windows の設定で表示倍率を 100%、125%、150% に変更し、異なる倍率のディスプレイへ移動 | レイヤー選択枠、リサイズ点、IME 変換位置が要素に重なる。パネル、設定、メニューをキャンバスが覆わない |
| 編集対象で日本語 IME の変換を確定して Ctrl+Z、Ctrl+Shift+Z | 変換中の Enter で編集を終了せず、確定値が 1 回分の履歴になる |
| ページを並べて Flow、Focus、参照、部分スクロールを切り替える | 拡大率・選択・スクロールが保たれ、動作確認用のクリックと要素選択を区別できる |
| タッチペンで筆圧を変え、なげなわ、部分消去、Undo を実行 | 注釈だけが `.ogp` で復元され、HTML と CSS に描線を保存しない |
| 一時プロジェクトの CSS を別アプリから保存、続けてファイルを排他ロックして編集 | 競合や拒否を表示し、外部保存を保持する。ロック解除後は再読込して保存できる |
| ウェルカム画面のデザインを開き、部品 `engine-picker` の間隔を 4px → 8px → Undo | 専用の確認画面にだけ反映し、再構築後に 4px に戻る。同梱原稿と実行中のパネルは不変 |
| パック切替を連打し、システムへ戻ってからアプリを閉じる | 選択中のエンジンの結果だけが表示され、試験用のドライバとブラウザが終了する |

実行時は OS ビルド、WebView2 の版、CPU、DPI、言語、入力機器と不一致のあった条件を記録する。ヘッドレス CI の成功とは分けて扱う。
