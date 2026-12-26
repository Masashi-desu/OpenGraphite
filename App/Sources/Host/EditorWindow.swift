import AppKit
import UniformTypeIdentifiers
import WebKit
import QuartzCore

/// 論理名（日本語）: HTML と共通の座標系
/// 概要: 操作画面から受け取った矩形を左上原点のまま配置します。
private final class SurfaceContainer: NSView {
    override var isFlipped: Bool { true }
    private var cutout: CGPath?

    /// 論理名（日本語）: キャンバスの切り抜き
    /// 処理概要: 操作画面のポップアップと重なった部分だけを透明にし、背後の表示を維持します。
    /// - Parameter area: キャンバス左上から測った CSS ピクセル単位の矩形と角丸。
    func exclude(_ area: [String: Double]?) {
        guard let area, let x = area["x"], let y = area["y"],
              let right = area["right"], let bottom = area["bottom"], right > x, bottom > y else {
            cutout = nil
            layer?.mask = nil
            return
        }
        let rect = CGRect(x: x, y: y, width: right - x, height: bottom - y)
        let radius = max(0, min(area["radius"] ?? 0, min(rect.width, rect.height) / 2))
        let hole = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
        cutout = hole
        let path = CGMutablePath()
        path.addRect(bounds)
        path.addPath(hole)
        let shape = CAShapeLayer()
        shape.frame = bounds
        shape.path = path
        shape.fillRule = .evenOdd
        layer?.mask = shape
    }

    /// 論理名（日本語）: ポップアップへの入力転送
    /// 処理概要: 切り抜きと同じ形の範囲だけ、下の操作画面でイベントを受け取れるようにします。
    /// - Parameter point: 親ビューから見た入力位置。
    /// - Returns: キャンバス側の入力先。切り抜きの中では nil。
    override func hitTest(_ point: NSPoint) -> NSView? {
        if let cutout, cutout.contains(convert(point, from: superview)) { return nil }
        return super.hitTest(point)
    }
}

/// 論理名（日本語）: プロジェクトウィンドウ
/// 概要: OS 標準のダイアログ、クリップボード、操作画面とキャンバスの合成を担当します。
@MainActor
final class EditorWindow: NSWindowController, NSWindowDelegate {
    let panel: WebSurface
    private(set) var canvas: WebSurface?
    private(set) var check: WebSurface?
    private var checkWindow: NSWindow?
    private var candidate: WebSurface?
    private let root = SurfaceContainer()
    private let canvasArea = SurfaceContainer()
    private let bridge: CoreBridge
    private let client: URL
    var onClose: (() -> Void)?
    var onFailure: ((String) -> Void)?

    /// 論理名（日本語）: 編集ウィンドウの初期化
    /// 処理概要: 最初は操作画面だけを読み込み、プロジェクトを開くまでキャンバスの作成を遅延します。
    /// - Parameter resources: 読み込み元のアプリ資源。
    init?(resources: URL) {
        guard let core = CoreBridge(resources: resources) else { return nil }
        bridge = core
        client = resources.appendingPathComponent("Client", isDirectory: true)
        panel = WebSurface(file: client.appendingPathComponent("index.html"), role: .panel)
        let window = CanvasWindow(contentRect: NSRect(x: 0, y: 0, width: 1360, height: 880),
                              styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: true)
        super.init(window: window)
        window.title = "OpenGraphite"
        window.contentMinSize = NSSize(width: 680, height: 480)
        window.isReleasedWhenClosed = false
        window.delegate = self
        root.frame = window.contentView?.bounds ?? .zero
        window.contentView = root
        panel.view.autoresizingMask = [.width, .height]
        panel.view.frame = root.bounds
        root.addSubview(panel.view)
        panel.onMessage = { [weak self] id, input in self?.handle(id, input) }
        panel.onFailure = { [weak self] message in self?.report(message) }
        window.center()
        panel.load()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// 論理名（日本語）: キャンバスの取得
    /// 処理概要: 専用 WebView を必要時に作成し、キャンバスからの通知は操作画面でだけ処理します。
    /// - Returns: このウィンドウ専用のキャンバス。
    private func surface() -> WebSurface {
        if let canvas { return canvas }
        let surface = WebSurface(file: client.appendingPathComponent("canvas.html"), role: .canvas)
        canvasArea.wantsLayer = true
        canvasArea.isHidden = true
        root.addSubview(canvasArea)
        surface.view.autoresizingMask = [.width, .height]
        canvasArea.addSubview(surface.view)
        surface.onMessage = { [weak self] _, message in
            guard message["op"] as? String == "host.notify", let data = message["data"] as? [String: Any] else { return }
            self?.panel.event("canvas", data)
        }
        surface.onFailure = { [weak self] message in self?.report(message) }
        (window as? CanvasWindow)?.surface = surface
        canvas = surface
        surface.load()
        return surface
    }

    /// 論理名（日本語）: キャンバス領域の更新
    /// 処理概要: HTML の実測値をウィンドウの範囲内に切り詰め、表示領域を合わせます。
    /// - Parameter request: 左上原点の矩形と表示状態。
    private func place(_ request: [String: Any]) {
        guard request["visible"] as? Bool == true,
              let x = request["x"] as? Double, let y = request["y"] as? Double,
              let width = request["width"] as? Double, let height = request["height"] as? Double else {
            (window as? CanvasWindow)?.cancelTablet()
            canvasArea.isHidden = true
            return
        }
        let rect = CGRect(x: x, y: y, width: width, height: height).intersection(root.bounds)
        guard !rect.isEmpty else {
            (window as? CanvasWindow)?.cancelTablet()
            canvasArea.isHidden = true
            return
        }
        let web = surface().view
        canvasArea.frame = rect
        web.frame = canvasArea.bounds
        canvasArea.exclude(request["exclude"] as? [String: Double])
        canvasArea.isHidden = false
    }

    /// 論理名（日本語）: 結果通知
    /// 処理概要: 対象の要求番号に完了を通知します。片方向の通知には返信しません。
    /// - Parameters:
    ///   - id: 要求番号。
    ///   - reply: Rust または OS からの JSON。
    private func reply(_ id: Int, _ reply: String = #"{"ok":true,"data":null}"#) {
        if id > 0 { panel.send("{\"id\":\(id),\"reply\":\(reply)}") }
    }

    /// 論理名（日本語）: ホスト操作の振り分け
    /// 処理概要: 信頼済みの操作画面で選ばれた要求を分類し、パスを伴う操作は OS の選択結果に限定します。
    /// - Parameters:
    ///   - id: 返信を対応づける番号。
    ///   - request: 操作と入力値。
    private func handle(_ id: Int, _ request: [String: Any]) {
        guard let op = request["op"] as? String else { return }
        switch op {
        case "host.frame": place(request)
        case "host.canvas":
            if let value = request["data"] as? [String: Any] {
                (window as? CanvasWindow)?.configureTablet(value)
                surface().event("panel", value)
            }
        case "host.pickOpen", "host.pickCreate":
            pick(create: op == "host.pickCreate", id: id)
            return
        case "host.fonts":
            let fonts = NSFontManager.shared.availableFontFamilies
            if let data = try? JSONSerialization.data(withJSONObject: ["ok": true, "data": fonts]) {
                reply(id, String(decoding: data, as: UTF8.self))
            } else {
                reply(id, #"{"ok":false,"error":"書体の一覧を取得できません。"}"#)
            }
            return
        case "host.copy":
            if let text = request["text"] as? String {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
            }
        case "host.title":
            window?.title = request["title"] as? String ?? "OpenGraphite"
        case "host.appearance":
            let theme = request["theme"] as? String
            window?.appearance = theme == "dark" ? NSAppearance(named: .darkAqua)
                : theme == "light" ? NSAppearance(named: .aqua) : nil
        case "host.check":
            bridge.submit(["op": "buildUI"]) { [weak self] output in
                if let result = try? JSONSerialization.jsonObject(with: Data(output.utf8)) as? [String: Any],
                   let value = result["data"] as? [String: Any], let path = value["file"] as? String {
                    self?.showDesign(URL(fileURLWithPath: path))
                }
                self?.reply(id, output)
            }
            return
        case "host.endCheck":
            closeDesign()
        case "open", "create", "buildUI", "showUI", "closeUI":
            reply(id, #"{"ok":false,"error":"OS からの操作が必要です。"}"#)
            return
        default:
            if op == "close" {
                closeDesign()
                (window as? CanvasWindow)?.cancelTablet()
                canvas?.close()
                canvas = nil
            }
            bridge.submit(request) { [weak self] output in self?.reply(id, output) }
            return
        }
        reply(id)
    }

    /// 論理名（日本語）: 標準のプロジェクト選択
    /// 処理概要: 既存の .ogp を選択するか、作成場所と名前を指定してコアに渡します。
    /// - Parameters:
    ///   - create: 新規作成する場合に真。
    ///   - id: 応答先の要求番号。
    private func pick(create: Bool, id: Int) {
        guard let window else { return }
        let dialog: NSSavePanel = create ? NSSavePanel() : NSOpenPanel()
        dialog.allowedContentTypes = [UTType(filenameExtension: "ogp") ?? .data]
        dialog.canCreateDirectories = true
        if create { dialog.nameFieldStringValue = "OpenGraphiteProject.ogp" }
        dialog.beginSheetModal(for: window) { [weak self] result in
            guard result == .OK, let url = dialog.url else { self?.reply(id); return }
            self?.bridge.submit(["op": create ? "create" : "open", "path": url.path]) { [weak self] in self?.reply(id, $0) }
        }
    }

    /// 論理名（日本語）: Finder 経由のプロジェクト読み込み
    /// 処理概要: OS で開いたファイルのセッションを画面の準備後に送信します。
    /// - Parameter url: 選択された .ogp。
    func openProject(_ url: URL) {
        bridge.submit(["op": "open", "path": url.path]) { [weak self] in self?.panel.event("opened", $0) }
    }

    /// 論理名（日本語）: デザイン確認用のウィンドウ
    /// 処理概要: 検証に成功した資源だけを、製品の操作権限がない別の WebView に読み込みます。
    /// - Parameter url: 検証済み UI の起点。
    private func showDesign(_ url: URL) {
        candidate?.close()
        let inspection = WebSurface(file: url, role: .check)
        candidate = inspection
        inspection.onFailure = { [weak self, weak inspection] reason in
            guard let self, let inspection else { return }
            if self.candidate === inspection {
                inspection.close()
                self.candidate = nil
            } else if self.check === inspection {
                self.closeDesign()
            } else { return }
            self.panel.event("error", reason)
        }
        inspection.onReady = { [weak self, weak inspection] in
            guard let self, let inspection, self.candidate === inspection else { return }
            let preview = self.checkWindow ?? NSWindow(contentRect: CGRect(x: 0, y: 0, width: 1180, height: 740),
                styleMask: [.titled, .resizable, .closable], backing: .buffered, defer: true)
            if self.checkWindow == nil { preview.center() }
            preview.title = "OpenGraphite · デザインの確認"
            preview.isReleasedWhenClosed = false
            preview.delegate = self
            self.check?.close()
            preview.contentView = inspection.view
            self.check = inspection
            self.checkWindow = preview
            self.candidate = nil
            self.bridge.submit(["op": "showUI", "file": url.path]) { _ in }
            if self.window?.isVisible == true { preview.orderFront(nil) }
        }
        inspection.load()
    }

    /// 論理名（日本語）: デザイン確認の終了
    /// 処理概要: 読み込み中と表示中の WebView を破棄し、確認画面の自動更新を停止します。
    /// - Parameter alreadyClosing: 確認ウィンドウの終了通知から呼び出された場合は true。
    private func closeDesign(alreadyClosing: Bool = false) {
        guard checkWindow != nil || candidate != nil else { return }
        checkWindow?.delegate = nil
        if !alreadyClosing { checkWindow?.close() }
        checkWindow = nil
        check?.close()
        check = nil
        candidate?.close()
        candidate = nil
        bridge.submit(["op": "closeUI"]) { _ in }
        panel.event("checkClosed", NSNull())
    }

    /// 論理名（日本語）: 読み込み失敗の通知
    /// 処理概要: アプリの操作画面が利用できない場合にもネイティブの復旧操作を提示します。
    /// - Parameter message: 診断の内容。
    private func report(_ message: String) {
        if let onFailure { onFailure(message); return }
        guard let window, window.isVisible, window.attachedSheet == nil else { return }
        let alert = NSAlert()
        alert.messageText = "OpenGraphite"
        alert.informativeText = message
        alert.addButton(withTitle: "再読み込み")
        alert.addButton(withTitle: "閉じる")
        alert.beginSheetModal(for: window) { [weak self] result in
            if result == .alertFirstButtonReturn { self?.restore() }
            else { self?.close() }
        }
    }

    /// 論理名（日本語）: 画面の復旧
    /// 処理概要: コア側の履歴を維持し、製品の操作画面を読み直して現在の文書を再表示します。
    func restore() {
        (window as? CanvasWindow)?.cancelTablet()
        canvas?.close()
        canvas = nil
        panel.load()
        bridge.submit(["op": "state"]) { [weak self] result in
            if result.contains(#""ok":true"#) { self?.panel.event("opened", result) }
        }
    }

    /// 論理名（日本語）: ウィンドウ終了処理
    /// 処理概要: 確認画面と描画領域を解放し、検証プロセスを終了します。
    /// - Parameter notification: ウィンドウ終了の通知。
    func windowWillClose(_ notification: Notification) {
        if let preview = notification.object as? NSWindow, preview === checkWindow {
            closeDesign(alreadyClosing: true)
            return
        }
        closeDesign()
        (window as? CanvasWindow)?.cancelTablet()
        canvas?.close()
        panel.close()
        bridge.submit(["op": "close"]) { _ in }
        onClose?()
    }
}
