import AppKit
import SwiftUI
import Testing
import WebKit
@testable import OpenGraphite

/// 論理名（日本語）: キャンバスのプレビュー読み込みテストスイート
/// 概要: スクロール、倍率、選択、Flowに応じたページの初回描画と再利用を確認します。
@MainActor
@Suite("キャンバスのプレビュー読み込みテストスイート")
struct CanvasPagePreviewTests {
    /// 論理名（日本語）: 画面内外のページ作成関数
    /// 処理概要: 横に十分離れた4ページを用意します。
    /// - Returns: 左から順に並んだページ。
    private func pages() -> [OpenGraphitePage] {
        (0..<4).map { index in
            OpenGraphitePage(
                id: "page-\(index)", internalID: "card-\(index)", path: "card-\(index).html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: Double(index * 4000), y: 0, width: 400, height: 300)
            )
        }
    }

    /// 論理名（日本語）: プレビュー範囲移動テスト
    /// 概要: 注釈余白、スクロール原点、倍率、先読み領域と画面外の選択を組み合わせて確認します。
    @Test("スクロールと倍率に応じて未表示のページだけを追加する")
    func testPreviewAdditionsUseWorldCoordinates() {
        // コンディション：2倍表示で2枚目の右端だけが画面の直前にある（Given）
        let pages = pages()
        let viewport = CanvasViewportState(
            visibleOrigin: CGPoint(x: 10412, y: 1560), hostingOrigin: CGPoint(x: 100, y: 120),
            viewportSize: CGSize(width: 1000, height: 600)
        )
        let origin = CGPoint(x: -640, y: -640)

        // 検証内容：通常表示、画面外選択、Flow、計測前で必要なWebViewを解決する（When）
        let nearby = CanvasPagePreviewResolver.additions(
            pages: pages, loaded: ["card-0"], selectedID: nil, needsLinks: false, viewport: viewport, origin: origin, zoom: 2
        )
        let selected = CanvasPagePreviewResolver.additions(
            pages: pages, loaded: ["card-0", "card-1"], selectedID: "card-3", needsLinks: false,
            viewport: viewport, origin: origin, zoom: 2
        )
        let flow = CanvasPagePreviewResolver.additions(
            pages: pages, loaded: ["card-0"], selectedID: nil, needsLinks: true, viewport: viewport, origin: origin, zoom: 2
        )
        let initial = CanvasPagePreviewResolver.additions(
            pages: pages, loaded: [], selectedID: "card-2", needsLinks: false,
            viewport: CanvasViewportState(), origin: origin, zoom: 1
        )

        // 期待値：先読み・即時選択・全リンクの対象を区別し、表示済みのページは要求しない（Then）
        #expect(nearby == ["card-1"])
        #expect(selected == ["card-3"])
        #expect(flow == ["card-1", "card-2", "card-3"])
        #expect(initial == ["card-0", "card-2"])
    }

    /// 論理名（日本語）: 実ビュー階層のプレビュー列挙関数
    /// 処理概要: 表示していないテスト用ビューにSwiftUIが生成した各WebViewを返します。
    /// - Parameter view: 探索元のネイティブビュー。
    /// - Returns: ページごとに生成されたWebView。
    private func previews(in view: NSView) -> [WKWebView] {
        if let web = view as? WKWebView { return [web] }
        return view.subviews.flatMap { previews(in: $0) }
    }

    /// 論理名（日本語）: テスト用キャンバス配置関数
    /// 処理概要: 編集画面と同じ環境を注入したキャンバスを非表示ウィンドウに取り付けます。
    /// - Parameters:
    ///   - store: 検証対象の編集ストア。
    ///   - frame: プレビューの表示領域。
    /// - Returns: テスト終了まで保持するウィンドウとホストビュー。
    private func mountCanvas(store: EditorStore, frame: CGRect) -> (NSWindow, NSView) {
        let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: true)
        let canvas = CanvasPaneView(isSidebarVisible: false, isInspectorVisible: false, sidebarWidth: 0, inspectorWidth: 0)
        let host = NSHostingView(rootView: canvas.environmentObject(store).environmentObject(store.magnification))
        host.frame = frame
        window.contentView = host
        return (window, host)
    }

    /// 論理名（日本語）: プレビュー準備待機関数
    /// 処理概要: 指定数のWebViewが読み込まれるまで描画を進めます。
    /// - Parameters:
    ///   - count: 想定するページ数。
    ///   - host: エディターのホストビュー。
    /// - Returns: 準備完了時または待機終了時のWebView一覧。
    private func awaitPreviews(_ count: Int, in host: NSView) async throws -> [WKWebView] {
        for _ in 0..<150 {
            host.layoutSubtreeIfNeeded()
            let views = previews(in: host)
            if views.count >= count, views.allSatisfy({ $0.url != nil && !$0.isLoading }) { return views }
            try await Task.sleep(for: .milliseconds(20))
        }
        return previews(in: host)
    }

    /// 論理名（日本語）: 実教材の表示と寸法保存テスト
    /// 概要: 共通CSSと同名CSSを読み込む教材で、初回表示、レイヤーの取得、幅の保存とズームを計測します。
    @Test("実教材の表示と幅の保存を確認し、ズームしてもプレビューを保持する")
    func testSamplePreviewAndInspectorWidth() async throws {
        // コンディション：実教材の複製を開き、対象要素の初期幅と選択に使うレイヤー情報を取得する（Given）
        let sample = try CanvasPerformanceSample()
        defer { sample.cleanUp() }
        let store = EditorStore()
        let start = DispatchTime.now().uptimeNanoseconds
        let page = try sample.openTutorial(in: store)
        let (window, host) = mountCanvas(store: store, frame: CGRect(x: 0, y: 0, width: 1200, height: 800))
        defer { window.contentView = nil }
        let query = #"document.querySelector('[data-og-internal-id="tutobjframedemo"]')?.offsetWidth"#
        var active: WKWebView?
        var initialWidth = 0
        for _ in 0..<500 {
            host.layoutSubtreeIfNeeded()
            if let view = previews(in: host).first(where: { $0.url?.lastPathComponent == page.path }),
               !view.isLoading, view.alphaValue == 1,
               let width = try? await view.evaluateJavaScript(query) as? Int, width > 0 {
                active = view
                initialWidth = width
                break
            }
            try await Task.sleep(for: .milliseconds(10))
        }
        let firstLayout = DispatchTime.now().uptimeNanoseconds
        let preview = try #require(active)
        for _ in 0..<300 where !store.nodes.contains(where: { $0.internalID == "tutobjframedemo" }) {
            try await Task.sleep(for: .milliseconds(10))
        }
        await store.waitForNodeSourceEnrichment()
        let node = try #require(store.nodes.first { $0.internalID == "tutobjframedemo" })
        let ready = DispatchTime.now().uptimeNanoseconds
        print(String(format: "CANVAS_PERF sample-layout=%.3fms sample-layers=%.3fms views=%d",
                     Double(firstLayout - start) / 1_000_000, Double(ready - start) / 1_000_000, previews(in: host).count))

        // 検証内容：選択したフレームの詳細を受け取り、Inspectorの幅を確定してWebKitまでの時間を記録する（When）
        store.selectNode(id: node.id)
        for _ in 0..<300 where store.selectedNode?.computedStyle.display != "flex" {
            try await Task.sleep(for: .milliseconds(10))
        }
        try #require(store.selectedNode?.computedStyle.display == "flex")
        let targetWidth = initialWidth == 296 ? 298 : 296
        let update = DispatchTime.now().uptimeNanoseconds
        store.updateCSSVariable(key: "width", value: "\(targetWidth)px")
        let saved = DispatchTime.now().uptimeNanoseconds
        try #require(store.lastError == nil)
        var renderedWidth: Int?
        for _ in 0..<300 where renderedWidth != targetWidth {
            try await Task.sleep(for: .milliseconds(10))
            guard !preview.isLoading, preview.alphaValue == 1 else { continue }
            renderedWidth = try? await preview.evaluateJavaScript(query) as? Int
        }
        let rendered = DispatchTime.now().uptimeNanoseconds
        print(String(format: "CANVAS_PERF sample-write=%.3fms sample-updated-layout=%.3fms",
                     Double(saved - update) / 1_000_000, Double(rendered - update) / 1_000_000))

        // 無限スクロール用の余白を含めず、実際に拡大・縮小するキャンバス本体を測る。
        let document = try #require(preview.enclosingScrollView?.documentView)
        let content = try #require(document.subviews.first { preview.isDescendant(of: $0) })
        let initialSize = content.frame.size
        let initialZoom = store.magnification.zoom
        let zoomStart = DispatchTime.now().uptimeNanoseconds
        for next in [1.0, 1.25, 1.5, 1.25, 1.0, initialZoom] {
            let previous = content.frame.size
            store.magnification.zoom = next
            for _ in 0..<300 where content.frame.size == previous {
                host.layoutSubtreeIfNeeded()
                try await Task.sleep(for: .milliseconds(1))
            }
            try #require(content.frame.size != previous)
        }
        print(String(format: "CANVAS_PERF zoom-x6=%.3fms",
                     Double(DispatchTime.now().uptimeNanoseconds - zoomStart) / 1_000_000))

        // 期待値：保存した幅と表示が一致し、倍率を戻した後も同じWebViewとページを保持する（Then）
        let core = OpenGraphiteAgentCore(contract: .loadDefault(startingAt: sample.root))
        let graph = try core.pageGraph(projectURL: sample.projectURL, pageID: page.id)
        #expect(graph.nodes.first { $0.internalID == node.internalID }?.cssVariables["width"] == "\(targetWidth)px")
        #expect(renderedWidth == targetWidth)
        #expect(content.frame.size == initialSize)
        #expect(previews(in: host).contains { $0 === preview })
        #expect(store.selectedPage?.internalID == page.internalID)
        #expect(store.historyItems.count == 1)
        #expect(!window.isVisible)
    }

    /// 論理名（日本語）: 非表示ウィンドウの実プレビュー生成テスト
    /// 概要: 画面外カードを初回起動せず、スクロール、選択、Flowで順に起動して既存のWebViewを保持します。
    @Test("実エディターで必要なカードからWebViewを起動し既存の表示を維持する")
    func testCanvasStartsOnlyNearbyWebViews() async throws {
        // コンディション：専用のローカルプロジェクトと画面に出さないエディターを用意する（Given）
        let fixture = try EditorStoreHistoryFixture()
        defer { fixture.cleanUp() }
        let pages = pages()
        try fixture.writeProject(pages: pages)
        for page in pages {
            let url = fixture.publicURL.appendingPathComponent(page.path)
            let html = """
            <link rel="stylesheet" href="\(page.internalID).css">
            <main data-og-id="box" data-og-internal-id="box-\(page.internalID)">\(page.id)</main>
            """
            let css = """
            main { width: 42px; }
            @media (min-width: 380px) { main { width: 86px; } }
            """
            try html.write(to: url, atomically: true, encoding: .utf8)
            try css.write(to: url.deletingPathExtension().appendingPathExtension("css"), atomically: true, encoding: .utf8)
        }
        let store = EditorStore()
        store.openProject(at: fixture.projectURL)
        let frame = CGRect(x: 0, y: 0, width: 1200, height: 800)
        let (window, host) = mountCanvas(store: store, frame: frame)
        defer { window.contentView = nil }
        let initial = try await awaitPreviews(1, in: host)
        let first = try #require(initial.first)
        let scroll = try #require(first.enclosingScrollView)

        // 検証内容：少し離れたカードへスクロールし、さらに別のカードを選び、最後に全リンクを表示する（When）
        let moved = CGPoint(x: 4_000 * store.magnification.zoom, y: 0)
        scroll.contentView.scroll(to: moved)
        scroll.reflectScrolledClipView(scroll.contentView)
        let scrolled = try await awaitPreviews(2, in: host)
        store.selectPage(internalID: pages[3].internalID)
        let selected = try await awaitPreviews(3, in: host)
        for _ in 0..<150 where store.nodes.first?.internalID != "box-card-3" {
            try await Task.sleep(for: .milliseconds(20))
        }
        await store.waitForNodeSourceEnrichment()
        let initialWidth = store.nodes.first?.cssVariables["width"]
        let active = try #require(selected.first { $0.url?.lastPathComponent == "card-3.html" })
        store.selectNode(id: "box")
        let started = DispatchTime.now().uptimeNanoseconds
        store.updateCSSVariable(key: "width", value: "112px")
        let written = DispatchTime.now().uptimeNanoseconds
        let savedCSS = try String(contentsOf: fixture.publicURL.appendingPathComponent("card-3.css"), encoding: .utf8)
        var renderedWidth: Int?
        for _ in 0..<300 where renderedWidth != 112 {
            try await Task.sleep(for: .milliseconds(10))
            guard !active.isLoading, active.alphaValue == 1 else { continue }
            renderedWidth = try? await active.evaluateJavaScript("document.querySelector('main')?.offsetWidth") as? Int
        }
        let rendered = DispatchTime.now().uptimeNanoseconds
        print(String(format: "CANVAS_PERF preview-write=%.3fms preview-layout=%.3fms",
                     Double(written - started) / 1_000_000, Double(rendered - started) / 1_000_000))
        store.previewDisplayMode = .flow
        let all = try await awaitPreviews(4, in: host)

        // 期待値：最初の1枚から順に増え、前のWebViewを作り直さず全4枚を参照できる（Then）
        #expect(!window.isVisible)
        #expect(initial.count == 1)
        #expect(scrolled.count == 2)
        #expect(selected.count == 3)
        #expect(initialWidth == "86px")
        #expect(savedCSS.contains("main { width: 42px; }"))
        #expect(savedCSS.contains("main { width: 112px; }"))
        #expect(renderedWidth == 112)
        #expect(store.lastError == nil)
        #expect(all.count == 4)
        #expect(all.contains { $0 === first })
        #expect(Set(all.compactMap { $0.url?.lastPathComponent }) == Set(pages.map(\.path)))
    }

    /// 論理名（日本語）: 実プレビューの外部同期テスト
    /// 概要: 実ファイルの同時更新、HTMLだけの更新、Undo後の本文と適用済みの幅をWebKitで確認します。
    @Test("外部保存で更新したHTMLとCSSを表示し、本文の差し替えとUndoの後も幅を保つ")
    func testMountedPreviewFollowsExternalChangesAndUndo() async throws {
        // コンディション：ファイル監視とプレビューを両方有効にした非表示のエディターを用意する（Given）
        let fixture = try EditorStoreHistoryFixture()
        defer { fixture.cleanUp() }
        let original = """
        <meta charset="utf-8"><link rel="stylesheet" href="index.css">
        <main data-og-id="box" data-og-internal-id="box-id">初期</main>
        """
        try original.write(to: fixture.htmlURL, atomically: true, encoding: .utf8)
        try fixture.writeCompanionCSS("main { width: 42px; }")
        let store = EditorStore(monitorsExternalChanges: true)
        store.openProject(at: fixture.projectURL)
        let page = try #require(store.selectedChapterPages.first)
        store.selectPage(internalID: page.internalID)
        let frame = CGRect(x: 0, y: 0, width: 900, height: 600)
        let (window, host) = mountCanvas(store: store, frame: frame)
        defer { window.contentView = nil }
        let views = try await awaitPreviews(1, in: host)
        let preview = try #require(views.first)

        /// 論理名（日本語）: キャンバスと編集情報の同期待機関数
        /// 処理概要: WebKitの表示とストアの本文が両方一致するまで、上限付きで待機します。
        /// - Parameters:
        ///   - text: ページに表示される本文。
        ///   - width: CSSの適用後に期待する幅。
        /// - Returns: 両方が一致した場合はtrue。
        func matches(_ text: String, width: Int) async throws -> Bool {
            for _ in 0..<200 {
                if !preview.isLoading, preview.alphaValue == 1,
                   store.nodes.first(where: { $0.internalID == "box-id" })?.fallbackTextContent == text {
                    let script = "(() => { const e = document.querySelector('main'); return e?.textContent + '/' + e?.offsetWidth; })()"
                    if let value = try? await preview.evaluateJavaScript(script) as? String,
                       value == "\(text)/\(width)" { return true }
                }
                try await Task.sleep(for: .milliseconds(15))
            }
            return false
        }
        let initial = try await matches("初期", width: 42)
        try #require(initial)

        // 検証内容：同一URLのHTMLとCSSを置換し、本文だけを再置換してから一回取り消す（When）
        let first = original.replacingOccurrences(of: "初期", with: "同時")
        let second = first.replacingOccurrences(of: "同時", with: "本文")
        let started = DispatchTime.now().uptimeNanoseconds
        try first.write(to: fixture.htmlURL, atomically: true, encoding: .utf8)
        try fixture.writeCompanionCSS("main { width: 71px; }")
        let both = try await matches("同時", width: 71)
        let elapsed = Double(DispatchTime.now().uptimeNanoseconds - started) / 1_000_000
        print(String(format: "CANVAS_PERF external-write-to-layout=%.3fms", elapsed))
        try #require(both)
        let firstToken = store.reloadToken(for: fixture.htmlURL)
        try second.write(to: fixture.htmlURL, atomically: true, encoding: .utf8)
        let textOnly = try await matches("本文", width: 71)
        try #require(textOnly)
        store.undoDocumentChange()
        let restored = try await matches("同時", width: 71)

        // 期待値：まとめた外部変更で再読込は一度だけ発生し、本文のUndo後も最新のCSSを表示する（Then）
        #expect(!window.isVisible)
        #expect(firstToken == 1)
        #expect(store.reloadToken(for: fixture.htmlURL) == firstToken)
        #expect(restored)
        #expect(try String(contentsOf: fixture.htmlURL, encoding: .utf8) == first)
        #expect(try fixture.readCompanionCSS() == "main { width: 71px; }")
        #expect(store.lastError == nil)
    }
}
