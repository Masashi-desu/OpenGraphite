# OpenGraphite のテスト記述規約

macOS ホストでは Swift Testing の `@Suite` / `@Test` を使います。共通の編集処理は Rust、クライアントの計算と MCP は Node.js、Windows のホストは C++ で検証します。同じ正本を使い、各言語のテストから条件、操作、期待値が分かるようにします。

---

## 📘 基本方針

- Swift のテストコードには論理名（日本語）と概要を `///` で明示する。
- テスト関数内部では、以下コメントを当該ステップ上部に必ず記載する。
  ```
  // コンディション：〜のとき（Given）
  // 検証内容：〜したら（When）
  // 期待値：〜になる（Then）
  ```
- Swift では `#expect()`、前提として必要な値に `#require()` を使う。ほかの言語では標準のアサーションなど、期待値と失敗理由が分かる方法を使う。
- 正常系（成功パターン）と異常系（例外パターン）の両方を用意することを推奨する。

---

## 📁 ディレクトリ構成ルール

```text
Core/<crate>/src/              Rust 単体試験
Core/<crate>/tests/            Rust 統合試験
Tests/Host/                    Swift Testing の画面・性能試験
Tests/Utilities/               試験用プロジェクト、WebView の操作
Tests/Client/                  共通画面の JavaScript 試験
Tests/Release/                 一時 Git リポジトリと通信の代替を使う公開判定の試験
MCP/OpenGraphite/              MCP のスキーマ・通信試験
Windows/Tests.cpp              C ABI・WebView2 統合試験
Scripts/verify_workspace.py    CLI と MCP の共通動作・UI 再現性
Scripts/verify_previews.py     教材の描画条件と表示結果
```

Rust では `#[test]`、JavaScript では `node:test` と `node:assert/strict` を使う。Windows の試験実行ファイルは製品 ZIP と分ける。OS に依存する試験を別の OS 上での成功と合算しない。

### 命名・構造ルール

| 項目 | 方針 |
|------|------|
| **Swift ファイル名** | 対応元のソースや機能名 + `_test.swift` |
| **Swift スイート名** | `<対象名>Tests` とする |
| **コメント形式** | 本規約準拠の日本語ドキュメントコメント |
| **テスト単位** | 各メソッドまたは機能単位ごとに1関数以上定義 |
| **異常系** | 例外・エラーを想定したテストを別関数で定義 |

---

## ✅ 正常系テストの例

```swift
/// 論理名（日本語）: サンプルテスト関連のテストスイート
/// 概要: 各テストケースでサンプル機能の基本動作とエラーハンドリングを確認します。
@Suite("サンプルテスト関連のテストスイート")
struct SampleTests {

    /// 論理名（日本語）: サンプルの基本動作テスト
    /// 概要: 正常系の動作を確認し、結果が期待値通りになることを検証します。
    @Test("サンプルテスト")
    func testSample() throws {
        // コンディション：初期状態で設定値が有効な場合
        let manager = SampleManager(isEnabled: true)

        // 検証内容：メソッドを実行した際の返り値を確認
        let result = manager.performAction()

        // 期待値：戻り値が true になる
        #expect(result == true)
    }
}

/// テスト対象の簡易サンプル実装
struct SampleManager {
    var isEnabled: Bool

    func performAction() -> Bool {
        // 有効な場合はtrue、無効ならfalseを返す
        return isEnabled
    }
}
```

---

## ❌ 異常系テストの例（例外発生時）

```swift
/// 論理名（日本語）: サンプルテスト関連のテストスイート
/// 概要: エラーが発生するケースを含めた挙動を確認します。
@Suite("サンプルテスト関連のテストスイート")
struct SampleErrorTests {

    /// 論理名（日本語）: 無効状態での例外テスト
    /// 概要: 無効な設定でメソッドを実行した際に例外が発生することを確認します。
    @Test("サンプル異常系テスト")
    func testSampleThrowsError() throws {
        // コンディション：設定値が無効（false）の場合
        let manager = SampleManager(isEnabled: false)

        // 検証内容：メソッド実行時に例外が発生するか確認
        #expect(throws: SampleError.invalidState) {
            _ = try manager.performActionWithThrow()
        }

        // 期待値：SampleError.invalidState が発生する
    }
}

/// エラー定義
enum SampleError: Error {
    case invalidState
}

/// テスト対象の簡易サンプル実装（例外発生バージョン）
struct SampleManager {
    var isEnabled: Bool

    func performActionWithThrow() throws -> Bool {
        guard isEnabled else {
            throw SampleError.invalidState
        }
        return true
    }
}
```

---

## 🧭 補足ルール

- **テストケース命名規則**: `test<対象メソッド名><条件>` の形式を推奨（例：`testPerformAction_WhenDisabled()`）。
- **コメント整形**: `//` の後に半角スペースを入れる。
- **スイートコメント**: 上部に論理名・概要を必ず記載する。
- **共通ユーティリティ**: 繰り返し使用されるテストデータ生成関数やモックは `Tests/Utilities/` に配置する。

---

## 実行と記録

1. `cargo test --locked --manifest-path Core/Cargo.toml --workspace` で共通コア、永続化、検証エンジンと C ABI を確認する。
2. macOS は `./Scripts/quality_gate.sh` を完走する。インストール済みの追加エンジンを使う場合は `OG_TEST_PREVIEW` に `Preview` の絶対パスを指定する。自動取得は行わない。画面試験は隔離した作業用プロジェクトで行う。
3. Windows は [ビルドと試験手順](../../Windows/README.md) に従い、PE の検査、CLI 試験、デスクトップでの WebView2 試験、任意パックを使う試験を区別する。
4. 見た目を変更したときは対象の教材、OS、エンジン名、ビルド、幅と文書版を記録する。性能計測は `Scripts/benchmark_macos.py` の Release ビルドで別に実施する。未実行と失敗を成功の件数に加えない。
