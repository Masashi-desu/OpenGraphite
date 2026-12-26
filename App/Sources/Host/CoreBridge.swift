import Foundation
import WebKit

/// 論理名（日本語）: ウィンドウ専用の編集コア
/// 概要: 長さ付き UTF-8 JSON を C ABI で渡し、ウィンドウ内の操作を受信順に処理します。
final class CoreBridge: @unchecked Sendable {
    private let queue = DispatchQueue(label: "dev.opengraphite.window", qos: .userInitiated)
    private let handle: OpaquePointer

    /// 論理名（日本語）: セッション生成
    /// 処理概要: 配布資源の場所と WKWebView の実際のビルド番号をコアに通知します。
    /// - Parameter resources: アプリの Resources ディレクトリ。
    init?(resources: URL) {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.1.0"
        let build = Bundle(for: WKWebView.self).object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? ""
        let config = ["resources": resources.path, "version": version, "system": "WKWebView \(build)"]
        guard let bytes = try? JSONSerialization.data(withJSONObject: config),
              let window = bytes.withUnsafeBytes({ og_new($0.bindMemory(to: UInt8.self).baseAddress, $0.count) }) else {
            return nil
        }
        handle = window
    }

    deinit {
        og_drop(handle)
    }

    /// 論理名（日本語）: 要求の実行
    /// 処理概要: 読み書きと検証ブラウザの制御をメインスレッドから分離し、成否を問わず返却領域を解放します。
    /// - Parameters:
    ///   - request: 操作名と引数。
    ///   - completion: メインスレッドで結果を受け取る処理。
    func submit(_ request: [String: Any], completion: @escaping @MainActor (String) -> Void) {
        guard let input = try? JSONSerialization.data(withJSONObject: request) else {
            DispatchQueue.main.async { completion(#"{"ok":false,"error":"Invalid JSON"}"#) }
            return
        }
        queue.async { [self] in
            let output = input.withUnsafeBytes { og_call(handle, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
            defer { og_free(output) }
            let reply = String(decoding: UnsafeBufferPointer(start: output.bytes, count: output.len), as: UTF8.self)
            DispatchQueue.main.async { completion(reply) }
        }
    }
}
