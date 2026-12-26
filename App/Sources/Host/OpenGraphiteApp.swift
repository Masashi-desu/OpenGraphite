import AppKit

/// 論理名（日本語）: OpenGraphite の macOS アプリケーション
/// 概要: ネイティブのアプリケーションメニューと独立したプロジェクトウィンドウを管理します。
@main
@MainActor
final class OpenGraphiteApp: NSObject, NSApplicationDelegate {
    private var editors = [EditorWindow]()
    private var active: EditorWindow? {
        editors.first { $0.window?.isKeyWindow == true } ?? editors.last
    }

    /// 論理名（日本語）: アプリケーション起動
    /// 処理概要: テストでは利用者の画面にウィンドウを表示せずに AppKit を準備します。
    static func main() {
        let app = NSApplication.shared
        let delegate = OpenGraphiteApp()
        app.delegate = delegate
        app.setActivationPolicy(delegate.testing ? .prohibited : .regular)
        withExtendedLifetime(delegate) { app.run() }
    }

    private var testing: Bool {
        ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil || NSClassFromString("XCTestCase") != nil
    }

    /// 論理名（日本語）: 初期表示
    /// 処理概要: Finder 経由の初期ファイルがない場合にホームを表示します。
    /// - Parameter notification: アプリ起動完了の通知。
    func applicationDidFinishLaunching(_ notification: Notification) {
        guard !testing else { return }
        installMenu()
        if editors.isEmpty { newWindow() }
        NSApp.activate(ignoringOtherApps: true)
    }

    /// 論理名（日本語）: 最終ウィンドウを閉じた際の終了判定
    /// 処理概要: 通常利用では全ウィンドウの終了に合わせてアプリを終了します。
    /// - Parameter sender: 起動中のアプリ。
    /// - Returns: 終了するときに真。
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { !testing }

    /// 論理名（日本語）: Finder から開く
    /// 処理概要: 指定されたプロジェクトごとに新しいウィンドウを作成します。
    /// - Parameters:
    ///   - application: アプリケーション。
    ///   - urls: 選択されたファイル一覧。
    func application(_ application: NSApplication, open urls: [URL]) {
        guard !testing else { return }
        for url in urls where url.isFileURL && url.pathExtension.lowercased() == "ogp" {
            newWindow()?.openProject(url)
        }
    }

    /// 論理名（日本語）: ウィンドウ作成
    /// 処理概要: 新しいコアを生成し、最後のウィンドウと重ならない位置に配置します。
    /// - Returns: 作成したウィンドウ。初期化できない場合は nil。
    @discardableResult
    private func newWindow() -> EditorWindow? {
        guard let resources = Bundle.main.resourceURL, let editor = EditorWindow(resources: resources) else {
            let alert = NSAlert()
            alert.messageText = "OpenGraphite を初期化できませんでした。"
            alert.informativeText = "アプリの資源とユーザーデータの保存先を確認してください。"
            alert.runModal()
            return nil
        }
        if let previous = active?.window?.frame {
            editor.window?.cascadeTopLeft(from: NSPoint(x: previous.minX + 18, y: previous.maxY - 24))
        }
        editors.append(editor)
        editor.onClose = { [weak self, weak editor] in self?.editors.removeAll { $0 === editor } }
        editor.showWindow(nil)
        return editor
    }

    /// 論理名（日本語）: メニュー操作の配送
    /// 処理概要: OS 固有のコマンドは直接実行し、編集操作はアクティブな操作画面に伝えます。
    /// - Parameter sender: 選択されたメニュー項目。
    @objc private func performAction(_ sender: NSMenuItem) {
        guard let command = sender.representedObject as? String else { return }
        switch command {
        case "window": newWindow()
        case "restore": active?.restore()
        default: active?.panel.event("command", command)
        }
    }

    /// 論理名（日本語）: メニューの構成
    /// 処理概要: ファイル選択、システムのテキスト操作、ヘルプと画面復旧用のコマンドを用意します。
    private func installMenu() {
        let bar = NSMenu()
        NSApp.mainMenu = bar

        /// 論理名（日本語）: サブメニュー追加
        /// 処理概要: メニューバーへ項目を追加します。
        /// - Parameter title: 表示名。
        /// - Returns: 追加したメニュー。
        func group(_ title: String) -> NSMenu {
            let menu = NSMenu(title: title)
            let parent = NSMenuItem()
            bar.addItem(parent)
            parent.submenu = menu
            return menu
        }

        /// 論理名（日本語）: 操作項目の追加
        /// 処理概要: 編集操作とキーボードショートカットを対応づけます。
        /// - Parameters:
        ///   - menu: 追加先。
        ///   - label: 表示名。
        ///   - name: 共通の操作名。
        ///   - key: キー文字。
        ///   - flags: 修飾キー。
        func add(_ menu: NSMenu, _ label: String, _ name: String, _ key: String = "",
                 _ flags: NSEvent.ModifierFlags = .command) {
            let item = menu.addItem(withTitle: label, action: #selector(performAction(_:)), keyEquivalent: key)
            item.keyEquivalentModifierMask = flags
            item.target = self
            item.representedObject = name
        }

        let app = group("OpenGraphite")
        app.addItem(withTitle: "OpenGraphite について", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        add(app, "設定…", "settings", ",")
        app.addItem(.separator())
        app.addItem(withTitle: "OpenGraphite を隠す", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        app.addItem(withTitle: "OpenGraphite を終了", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")

        let file = group("ファイル")
        add(file, "新規プロジェクト…", "new-project", "n")
        add(file, "新規ウィンドウ", "window", "n", [.command, .shift])
        add(file, "プロジェクトを開く…", "open-project", "o")
        add(file, "サンプルを開く", "sample", "o", [.command, .shift])
        add(file, "再読み込み", "reload", "r")
        file.addItem(withTitle: "ウィンドウを閉じる", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")

        let edit = group("編集")
        add(edit, "取り消す", "undo", "z")
        add(edit, "やり直す", "redo", "z", [.command, .shift])
        edit.addItem(.separator())
        edit.addItem(withTitle: "カット", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "コピー", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "ペースト", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "すべてを選択", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")

        let view = group("表示")
        add(view, "全体を表示", "fit", "0")
        add(view, "拡大", "zoom-in", "=")
        add(view, "縮小", "zoom-out", "-")
        add(view, "履歴", "toggle-history")
        add(view, "描画エンジン", "engine-picker")
        add(view, "デザインのビルド結果を確認", "check", "b", [.command, .shift])

        let window = group("ウィンドウ")
        window.addItem(withTitle: "最小化", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        NSApp.windowsMenu = window
        let help = group("ヘルプ")
        add(help, "OpenGraphite のデザインを開く", "design")
        add(help, "チュートリアルを開く", "sample")
        add(help, "操作画面を再読み込み", "restore")
        NSApp.helpMenu = help
    }
}
