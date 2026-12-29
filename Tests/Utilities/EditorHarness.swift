import AppKit
import Testing
import WebKit
@testable import OpenGraphite

/// 論理名（日本語）: アプリ内画面の試験環境
/// 概要: 利用者のファイルに触れず、非表示のウィンドウ内で製品と同じ経路を実行します。
@MainActor
final class EditorHarness {
    let files = FileManager.default
    let root: URL
    let resources: URL
    let editor: EditorWindow
    let openedAt: UInt64
    let previous: String?
    var failure: String?
    var panel: WKWebView { editor.panel.view }
    var canvas: WKWebView? { editor.canvas?.view }
    var check: WKWebView? { editor.check?.view }

    /// 論理名（日本語）: 検証用領域の作成
    /// 処理概要: テスト専用プロセスの保存先を一時領域へ設定します。
    /// - Parameters:
    ///   - engines: 検証用パックを複製する場合はその保存元。
    ///   - copyResources: 破損時の動作を試すために専用の資源を用意するかどうか。
    init(engines: URL? = nil, copyResources: Bool = false) throws {
        let bundle = try #require(Bundle.main.resourceURL)
        root = files.temporaryDirectory.appendingPathComponent("OpenGraphite-\(UUID().uuidString)", isDirectory: true)
        try files.createDirectory(at: root, withIntermediateDirectories: false)
        if copyResources {
            resources = root.appendingPathComponent("Resources", isDirectory: true)
            try files.createDirectory(at: resources.appendingPathComponent("Examples"), withIntermediateDirectories: true)
            for name in ["Client", "Examples/AppUI"] {
                try files.copyItem(at: bundle.appendingPathComponent(name), to: resources.appendingPathComponent(name))
            }
        } else {
            resources = bundle
        }
        if let engines {
            try files.copyItem(at: engines, to: root.appendingPathComponent("Preview"))
        }
        previous = getenv("OPENGRAPHITE_STATE_HOME").map { String(cString: $0) }
        setenv("OPENGRAPHITE_STATE_HOME", root.path, 1)
        openedAt = DispatchTime.now().uptimeNanoseconds
        editor = try #require(EditorWindow(resources: resources))
        editor.onFailure = { [weak self] in self?.failure = $0 }
    }

    /// 論理名（日本語）: 試験の終了
    /// 処理概要: 試験用のウィンドウとファイルを破棄し、環境変数を戻します。
    func close() {
        editor.close()
        if let previous { setenv("OPENGRAPHITE_STATE_HOME", previous, 1) }
        else { unsetenv("OPENGRAPHITE_STATE_HOME") }
        try? files.removeItem(at: root)
    }

    private let query = """
        const find = (selector, root = document) => {
          const target = root.querySelector(selector);
          if (target) return target;
          for (const host of root.querySelectorAll('*')) {
            if (!host.shadowRoot) continue;
            const child = find(selector, host.shadowRoot);
            if (child) return child;
          }
        };
        const get = id => find('#' + id);
        const click = id => get(id).click();
        const set = (input,value) => {
          input.focus(); input.value = value;
          input.dispatchEvent(new Event('input', {bubbles:true}));
          input.dispatchEvent(new Event('change', {bubbles:true}));
          input.blur();
        };
        """

    /// 論理名（日本語）: 表示状態の取得
    /// 処理概要: DOM の操作結果を文字列として返します。
    /// - Parameters:
    ///   - script: テストから渡す式。
    ///   - view: 調査する表示領域。省略すると操作画面。
    /// - Returns: 評価した結果。
    @discardableResult
    func js(_ script: String, in view: WKWebView? = nil) async throws -> String {
        let expression = "(() => { \(query)\nreturn String((\(script))); })()"
        return try await (view ?? panel).evaluateJavaScript(expression) as? String ?? ""
    }

    /// 論理名（日本語）: 操作結果の待機
    /// 処理概要: 実際の DOM と読み込み状態を検査し、失敗時は観測できた診断を残します。
    /// - Parameters:
    ///   - condition: 満たすべき条件。
    ///   - view: 再生成される可能性がある描画領域。
    ///   - seconds: タイムアウト秒数。
    ///   - interval: 状態を検査する間隔（ミリ秒）。
    func wait(_ condition: String, in view: @autoclosure () -> WKWebView?, seconds: Int = 10, interval: Int = 20) async throws {
        let start = ContinuousClock.now
        while start.duration(to: .now) < .seconds(seconds) {
            editor.window?.contentView?.layoutSubtreeIfNeeded()
            if failure != nil { break }
            if let target = view(), target.url != nil, !target.isLoading,
                (try? await js("Boolean(\(condition))", in: target)) == "true" { return }
            try await Task.sleep(for: .milliseconds(interval))
        }
        print("Timeout", condition, failure ?? "")
        for target in [panel, canvas, check].compactMap({ $0 }) {
            let info = """
                JSON.stringify({ready:document.body.dataset.ready, title:document.title, script:typeof window.OGHost,
                gap:find('input[data-property=gap]')?.value, hidden:document.hidden,
                selection:get('selection-info')?.textContent, transform:get('world')?.style.transform,
                active:find('.sheet.active')?.dataset?.engine, revision:find('.sheet.active')?.dataset?.revision,
                history:[...(get('timeline')?.querySelectorAll('.entry') ?? [])].map(e => e.getAttribute('aria-current')),
                flow:get('flow')?.dataset?.links,
                focus:find('.sheet.active')?.style.clipPath, rect:find('.outline')?.getBoundingClientRect(),
                requests:[...document.querySelectorAll('.sheet')].map(s => [s.dataset?.instance,s.dataset?.engine]),
                errors:['welcome-error','status','inspector-error','message','save-state'].map(key => get(key)?.innerText),
                text:document.body.innerText.slice(0,350), frames:[...document.querySelectorAll('iframe')].map(f => f.src.split('/').pop())})
                """
            let state = try? await js(info, in: target)
            print(target.url?.lastPathComponent ?? "", target.frame, state ?? "")
        }
        throw NSError(domain: "OpenGraphiteTests", code: 1, userInfo: [NSLocalizedDescriptionKey: condition])
    }

    /// 論理名（日本語）: 画面の記録
    /// 処理概要: 明示した検証先があるときだけ、各 WebView の表示を PNG として保存します。
    /// - Parameters:
    ///   - name: 記録名。
    ///   - target: 出力元の表示領域。
    func snapshot(_ name: String, _ target: WKWebView?) async throws {
        guard let folder = ProcessInfo.processInfo.environment["OG_SCREENSHOTS"], let target else { return }
        let url = URL(fileURLWithPath: folder, isDirectory: true)
        try files.createDirectory(at: url, withIntermediateDirectories: true)
        let image = try await target.takeSnapshot(configuration: nil)
        try save(image, to: url.appendingPathComponent(name + ".png"))
    }

    /// 論理名（日本語）: 操作画面とキャンバスの同時記録
    /// 処理概要: 非表示ウィンドウの二つの WebView から取得した内容を、ネイティブの配置どおり重ねて記録します。
    /// - Parameter name: 出力する記録名。
    func snapshotEditor(_ name: String) async throws {
        guard let folder = ProcessInfo.processInfo.environment["OG_SCREENSHOTS"], let canvas else { return }
        let target = URL(fileURLWithPath: folder, isDirectory: true)
        try files.createDirectory(at: target, withIntermediateDirectories: true)
        try await wait("""
            [...document.querySelectorAll(".sheet")].every(card => {
              const r = card.getBoundingClientRect();
              if (card.hidden || !r.width || !r.height || r.bottom <= 0 || r.right <= 0 ||
                  r.top >= innerHeight || r.left >= innerWidth) return true;
              const content = card.querySelector("iframe, img");
              return card.dataset.engine && content && (content.tagName === "IFRAME" || content.naturalWidth);
            })
            """, in: canvas, seconds: 42)
        let area = canvas.convert(canvas.bounds, to: panel)
        try #require(!canvas.isHiddenOrHasHiddenAncestor && panel.bounds.contains(area))
        try #require(canvas.superview?.layer?.mask == nil)
        let chrome = try await panel.takeSnapshot(configuration: nil)
        let content = try await canvas.takeSnapshot(configuration: nil)
        try #require(area == canvas.convert(canvas.bounds, to: panel))
        let bounds = panel.bounds
        let frame = NSRect(x: area.minX, y: panel.isFlipped ? bounds.maxY - area.maxY : area.minY,
                           width: area.width, height: area.height)
        let image = NSImage(size: bounds.size, flipped: false) { rect in
            chrome.draw(in: rect)
            content.draw(in: frame)
            return true
        }
        try save(image, to: target.appendingPathComponent(name + ".png"))
    }

    /// 論理名（日本語）: 試験画像の書き出し
    /// 処理概要: 非表示の検証環境で取得した画像を PNG に変換します。
    /// - Parameters:
    ///   - image: 実際の WebView の記録。
    ///   - url: 拡張子を含む保存先。
    private func save(_ image: NSImage, to url: URL) throws {
        let tiff = try #require(image.tiffRepresentation)
        let png = try #require(NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]))
        try png.write(to: url, options: .atomic)
    }
}

extension EditorHarness {
    /// 論理名（日本語）: 非公開の試験プロジェクトを開く
    /// 処理概要: ユーザーのファイルに触れず、任意のページと同名の CSS を生成して開きます。
    /// - Parameters:
    ///   - html: 先頭ページの HTML。
    ///   - css: 先頭ページのスタイル。
    ///   - extra: 追加するページの HTML。
    ///   - assets: ページと同じ階層に配置する試験資源。
    ///   - projectName: ファイル名が動作に影響しないことを検査するための名前。
    /// - Returns: 作成したプロジェクトのディレクトリ。
    @discardableResult
    func fixture(_ html: String, css: String = "", extra: [String] = [],
                 assets: [URL] = [], projectName: String = "動作確認") async throws -> URL {
        let folder = root.appendingPathComponent("検証 project", isDirectory: true)
        let publicDir = folder.appendingPathComponent("public", isDirectory: true)
        let project = folder.appendingPathComponent(projectName + ".ogp")
        try FileManager.default.createDirectory(at: publicDir, withIntermediateDirectories: true)
        try Data().write(to: folder.appendingPathComponent("style.css"))
        for file in assets {
            try files.copyItem(at: file, to: publicDir.appendingPathComponent(file.lastPathComponent))
        }
        var pages: [[String: Any]] = []
        for (index, source) in ([html] + extra).enumerated() {
            let name = "page\(index)"
            try Data(source.utf8).write(to: publicDir.appendingPathComponent("\(name).html"))
            try Data((index == 0 ? css : "").utf8).write(to: publicDir.appendingPathComponent("\(name).css"))
            pages.append(["id": name, "internalID": "identifier\(index)", "path": "\(name).html",
                          "canvas": ["width": 480, "height": 320, "x": (index % 4) * 580, "y": (index / 4) * 410]])
        }
        let model: [String: Any] = [
            "name": "動作確認", "version": "0.1.0", "repositoryRoot": ".", "htmlRoot": "public", "cssLibrary": "style.css",
            "chapters": [["id": "chapter", "internalID": "testchapter", "pages": pages]]
        ]
        try JSONSerialization.data(withJSONObject: model, options: [.sortedKeys, .prettyPrinted]).write(to: project)
        try await wait("document.body.dataset.ready === 'true'", in: panel)
        editor.openProject(project)
        try await wait("!get('editor').hidden && find('[data-node]')", in: panel)
        try await wait("find('.sheet.active[data-engine=system] iframe')", in: canvas)
        return folder
    }

    /// 論理名（日本語）: カード内の入力操作
    /// 処理概要: 開いているページの CSS 座標から現在の表示倍率でポインター入力を送ります。
    /// - Parameters:
    ///   - x: 始点の水平位置。
    ///   - y: 始点の垂直位置。
    ///   - dx: 水平方向の移動量。
    ///   - dy: 垂直方向の移動量。
    ///   - repeatCount: タップ回数。
    ///   - selector: 入力を受け取るキャンバス要素。
    func pointer(_ x: Int, _ y: Int, dx: Int = 0, dy: Int = 0, repeatCount: Int = 1,
                 on selector: String = ".sheet.active .sheet-body") async throws {
        let input = """
            (() => {
               const target = find('\(selector)');
               const sheet = find('.sheet.active'), r = sheet.getBoundingClientRect();
               const scale = r.width / parseFloat(sheet.style.width);
               const post = (name, x, y) => target.dispatchEvent(new PointerEvent(name, {
                 clientX: r.x + x * scale, clientY: r.y + y * scale, pointerId: 91, bubbles: true, cancelable: true
               }));
               for (let i = 0; i < \(repeatCount); ++i) {
                 post('pointerdown', \(x), \(y));
                 if (\(dx) || \(dy)) post('pointermove', \(x + dx), \(y + dy));
                 post('pointerup', \(x + dx), \(y + dy));
               }
            })()
            """
        try await js(input, in: canvas)
    }
}
