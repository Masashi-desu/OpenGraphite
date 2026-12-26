import AppKit
import WebKit

/// 論理名（日本語）: 操作画面とキャンバスの読み込み管理
/// 概要: ローカルのメインフレームだけに通信用の入口を許可し、利用者の HTML を別の描画領域に隔離します。
@MainActor
final class WebSurface: NSObject, WKNavigationDelegate, WKScriptMessageHandler {
    /// 論理名（日本語）: 描画領域の種類
    /// 概要: 製品の操作画面、キャンバス、操作権限を持たないデザイン確認画面を区別します。
    enum Role { case panel, canvas, check }

    let view: WKWebView
    private let file: URL
    private let role: Role
    private let handlerName = "openGraphite"
    private var pending = [String]()
    private(set) var ready = false
    var onMessage: ((Int, [String: Any]) -> Void)?
    var onFailure: ((String) -> Void)?
    var onReady: (() -> Void)?

    /// 論理名（日本語）: WebView の生成
    /// 処理概要: 描画領域ごとに保存領域、読み込み範囲、通信先を独立させます。
    /// - Parameters:
    ///   - file: ビルド済みの起点 HTML。
    ///   - role: この領域に許可する処理。
    init(file: URL, role: Role) {
        self.file = file.standardizedFileURL
        self.role = role
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.preferences.javaScriptCanOpenWindowsAutomatically = false
        config.preferences.isElementFullscreenEnabled = false
        view = WKWebView(frame: .zero, configuration: config)
        super.init()
        view.navigationDelegate = self
        view.allowsBackForwardNavigationGestures = false
        view.allowsMagnification = false
        if role != .check { config.userContentController.add(self, name: handlerName) }
        #if DEBUG
        view.isInspectable = true
        #endif
    }

    /// 論理名（日本語）: 表示資源の読み込み
    /// 処理概要: 当該 HTML と同じディレクトリに限って読み取りを許可します。
    func load() {
        ready = false
        view.loadFileURL(file, allowingReadAccessTo: file.deletingLastPathComponent())
    }

    /// 論理名（日本語）: 通信の切断
    /// 処理概要: ウィンドウを閉じるときにスクリプトの受け口と未送信データを解放します。
    func close() {
        view.stopLoading()
        view.navigationDelegate = nil
        view.configuration.userContentController.removeScriptMessageHandler(forName: handlerName)
        pending.removeAll()
        view.removeFromSuperview()
        ready = false
        onReady = nil
        onMessage = nil
        onFailure = nil
    }

    /// 論理名（日本語）: ホストからの通知
    /// 処理概要: データをスクリプト本体と分けて渡し、起動直後の通知を読み込み完了まで保持します。
    /// - Parameter message: 返信またはイベントの JSON 文字列。
    func send(_ message: String) {
        guard ready else { pending.append(message); return }
        view.callAsyncJavaScript("window.OGHost.receive(JSON.parse(message))",
                                 arguments: ["message": message], in: nil, in: .page,
                                 completionHandler: nil)
    }

    /// 論理名（日本語）: イベントの配送
    /// 処理概要: JSON として表現できるデータだけを同一ウィンドウの描画領域に送ります。
    /// - Parameters:
    ///   - name: イベント名。
    ///   - data: 関連データ。
    func event(_ name: String, _ data: Any) {
        let packet: [String: Any] = ["event": name, "data": data]
        if let bytes = try? JSONSerialization.data(withJSONObject: packet) {
            send(String(decoding: bytes, as: UTF8.self))
        }
    }

    /// 論理名（日本語）: 送信元の検査
    /// 処理概要: サブフレームと正規の画面以外からの命令を破棄し、許可した画面に要求を振り分けます。
    /// - Parameters:
    ///   - userContentController: 登録したハンドラの所有者。
    ///   - message: 送信元情報と JSON を収めた要求。
    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard role != .check, message.name == handlerName, message.webView === view,
              message.frameInfo.isMainFrame, view.url?.standardizedFileURL == file,
              message.frameInfo.request.url?.standardizedFileURL == file,
              let body = message.body as? String, body.utf8.count <= 32 * 1024 * 1024,
              let packet = try? JSONSerialization.jsonObject(with: Data(body.utf8)) as? [String: Any],
              let id = packet["id"] as? Int, id >= 0, let request = packet["request"] as? [String: Any] else { return }
        onMessage?(id, request)
    }

    /// 論理名（日本語）: 遷移の制御
    /// 処理概要: メイン文書の置き換えを拒否し、キャンバス内の読み取り専用プレビューだけを許可します。
    /// - Parameters:
    ///   - webView: 対象の WebView。
    ///   - action: 読み込み先とフレーム。
    /// - Returns: 遷移の許可または取り消し。
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        guard let frame = action.targetFrame, let url = action.request.url else { return .cancel }
        if frame.isMainFrame { return url.standardizedFileURL == file ? .allow : .cancel }
        guard role == .canvas else { return .cancel }
        if url.absoluteString == "about:blank" { return .allow }
        return url.scheme == "http" && url.host == "127.0.0.1" && url.port != nil &&
            url.user == nil && url.password == nil && url.pathComponents.count >= 4 &&
            url.pathComponents[1].count == 32 && url.pathComponents[2].count == 64 ? .allow : .cancel
    }

    /// 論理名（日本語）: 読み込みの完了
    /// 処理概要: ページ内の通信処理が起動した後に、保持したイベントを順番に送ります。
    /// - Parameters:
    ///   - webView: 読み込み済みの WebView。
    ///   - navigation: 完了した遷移。
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard webView.url?.standardizedFileURL == file else { return }
        let probe = role == .check
            ? "document.body?.dataset.ready === 'true' && !window.OGHost"
            : "typeof window.OGHost?.receive === 'function'"
        webView.evaluateJavaScript(probe) { [weak self] value, _ in
            guard let self, self.view.navigationDelegate === self else { return }
            guard value as? Bool == true else {
                self.onFailure?("画面の起動に失敗しました。\(self.file.lastPathComponent)")
                return
            }
            self.ready = true
            let messages = self.pending
            self.pending.removeAll()
            messages.forEach(self.send)
            self.onReady?()
        }
    }

    /// 論理名（日本語）: 読み込みエラーの通知
    /// 処理概要: Web 画面が使えない状態でもネイティブの復旧入口から診断を表示します。
    /// - Parameters:
    ///   - webView: 対象の WebView。
    ///   - navigation: 失敗した遷移。
    ///   - error: 読み込み失敗の原因。
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        if (error as NSError).code != NSURLErrorCancelled { onFailure?(error.localizedDescription) }
    }

    /// 論理名（日本語）: 表示中の文書読み込みエラー
    /// 処理概要: 描画開始後の失敗も、開始前と同じ復旧経路に通知します。
    /// - Parameters:
    ///   - webView: 対象の WebView。
    ///   - navigation: 失敗した遷移。
    ///   - error: 読み込み失敗の原因。
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        self.webView(webView, didFailProvisionalNavigation: navigation, withError: error)
    }

    /// 論理名（日本語）: 描画プロセスの終了
    /// 処理概要: 既存の表示を無効にして、再読み込みが必要であることを伝えます。
    /// - Parameter webView: プロセスが終了した領域。
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        ready = false
        onFailure?("WebKit の描画プロセスが終了しました。")
    }
}
