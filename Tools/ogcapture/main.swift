import AppKit
import WebKit

/// 論理名（日本語）: 標準エンジンの画像取得
/// 概要: ogkiln が渡した一時 URL を非永続の WKWebView で描画し、計測結果と PNG を返します。
@MainActor
private final class Capture: NSObject, WKNavigationDelegate {
    private var allowedURL: URL?
    private var failure: Error?

    /// 論理名（日本語）: 描画エラーの作成
    /// 処理概要: ホスト側の診断を CLI へ渡せる形式にします。
    /// - Parameter message: 診断メッセージ。
    /// - Returns: ローカライズ済みエラー。
    private func error(_ message: String) -> NSError {
        NSError(domain: "OpenGraphite.Capture", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
    }

    /// 論理名（日本語）: プレビューの読み込み範囲
    /// 処理概要: 準備した文書を離れる遷移や新しいウィンドウを拒否します。
    /// - Parameters:
    ///   - webView: 読み込み中のビュー。
    ///   - action: 遷移先。
    /// - Returns: 許可または取り消し。
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        action.targetFrame?.isMainFrame == true && action.request.url == allowedURL ? .allow : .cancel
    }

    /// 論理名（日本語）: 読み込み失敗の記録
    /// 処理概要: 実行中の計測を終了できるように読み込み失敗を伝えます。
    /// - Parameters:
    ///   - webView: 読み込み対象。
    ///   - navigation: 開始した遷移。
    ///   - error: 失敗の原因。
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        failure = error
    }

    /// 論理名（日本語）: 本文の読み込み失敗
    /// 処理概要: 応答の受信開始後に発生したエラーもタイムアウトにせず報告します。
    /// - Parameters:
    ///   - webView: 読み込み対象。
    ///   - navigation: 失敗した遷移。
    ///   - error: 失敗の原因。
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        failure = error
    }

    /// 論理名（日本語）: Web コンテンツの終了検知
    /// 処理概要: 描画プロセスの異常終了を読み込み待ちと区別します。
    /// - Parameter webView: 影響を受けた描画ビュー。
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        failure = error("描画プロセスが終了しました。")
    }

    /// 論理名（日本語）: ビューポートの検査
    /// 処理概要: 通常表示とページ全体の両方に同じ画像サイズ上限を適用します。
    /// - Parameter source: 幅と高さを含む辞書。
    /// - Returns: CSS ピクセル単位の表示寸法。
    private func size(_ source: [String: Any]) throws -> CGSize {
        guard let width = source["width"] as? Double, let height = source["height"] as? Double,
              (1...32767).contains(width), (1...32767).contains(height),
              ceil(width) * ceil(height) <= 33_554_432 else {
            throw error("画像の寸法が範囲外です。")
        }
        return CGSize(width: ceil(width), height: ceil(height))
    }

    /// 論理名（日本語）: 等倍 PNG の生成
    /// 処理概要: Retina の有無にかかわらず 1 CSS px ごとに 1 画素の PNG に統一します。
    /// - Parameters:
    ///   - image: WebKit のスナップショット。
    ///   - size: 出力寸法。
    /// - Returns: 等倍 PNG のバイト列。
    private func png(_ image: NSImage, size: CGSize) throws -> Data {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil),
              let context = CGContext(data: nil, width: Int(size.width), height: Int(size.height),
                                      bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw error("出力画像を確保できません。")
        }
        context.draw(cg, in: CGRect(origin: .zero, size: size))
        guard let bitmap = context.makeImage(),
              let data = NSBitmapImageRep(cgImage: bitmap).representation(using: .png, properties: [:]) else {
            throw error("PNG の変換に失敗しました。")
        }
        return data
    }

    /// 論理名（日本語）: 標準ブラウザでの計測と撮影
    /// 処理概要: 共通のプレビュー処理が完了したことを確認し、選択位置と画像を取得します。
    /// - Parameter request: 一時 URL、寸法、選択キーを含む入力。
    /// - Returns: 実際の描画方式、計測値、画像。
    func run(_ request: [String: Any]) async throws -> [String: Any] {
        guard let raw = request["url"] as? String, let url = URL(string: raw),
              url.scheme == "http", url.host == "127.0.0.1", url.port != nil,
              url.user == nil, url.password == nil, url.pathComponents.count >= 4,
              url.pathComponents[2] == request["revision"] as? String else {
            throw error("一時プレビューの URL が不正です。")
        }
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.preferences.javaScriptCanOpenWindowsAutomatically = false
        let viewport = try size(request)
        let browser = WKWebView(frame: CGRect(origin: .zero, size: viewport), configuration: config)
        browser.navigationDelegate = self
        if let theme = request["theme"] as? String, theme == "dark" || theme == "light" {
            browser.appearance = NSAppearance(named: theme == "dark" ? .darkAqua : .aqua)
        }
        allowedURL = url
        browser.load(URLRequest(url: url))
        let start = ContinuousClock.now
        while true {
            if let failure { throw failure }
            if start.duration(to: .now) > .seconds(18) {
                let state = try? await browser.evaluateJavaScript(
                    "[document.readyState, typeof window.OGMeasure, document.hidden, !!window.OpenGraphiteRuntime].join(', ')")
                throw error("ページの計測がタイムアウトしました。\(state as? String ?? "応答なし")")
            }
            if (try? await browser.evaluateJavaScript("window.OGMeasure?.ready === true")) as? Bool == true { break }
            try await Task.sleep(for: .milliseconds(25))
        }
        let data = try await browser.callAsyncJavaScript(
            "return window.OGMeasure.snapshot(selection)",
            arguments: ["selection": request["selection"] as? [Any] ?? []], in: nil, contentWorld: .page)
        guard let measurement = data as? [String: Any], let document = measurement["size"] as? [String: Any] else {
            throw error("文書の寸法を取得できません。")
        }
        let bounds = request["fullPage"] as? Bool == true ? try size(document) : viewport
        if bounds != viewport {
            browser.setFrameSize(bounds)
            try await Task.sleep(for: .milliseconds(80))
        }
        let snapshot = WKSnapshotConfiguration()
        snapshot.rect = CGRect(origin: .zero, size: bounds)
        let image = try await browser.takeSnapshot(configuration: snapshot)
        let version = Bundle(for: WKWebView.self).object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "WKWebView"
        return [
            "image": try png(image, size: bounds).base64EncodedString(),
            "measurement": measurement,
            "actual": ["engine": "system", "name": "WKWebView", "version": version]
        ]
    }
}

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
Task { @MainActor in
    do {
        let input = FileHandle.standardInput.readDataToEndOfFile()
        let request = try JSONSerialization.jsonObject(with: input) as? [String: Any] ?? [:]
        let capture = Capture()
        let result = try await capture.run(request)
        withExtendedLifetime(capture) {}
        FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: result))
    } catch {
        let reply = ["error": error.localizedDescription]
        FileHandle.standardOutput.write((try? JSONSerialization.data(withJSONObject: reply)) ?? Data())
    }
    exit(0)
}
application.run()
