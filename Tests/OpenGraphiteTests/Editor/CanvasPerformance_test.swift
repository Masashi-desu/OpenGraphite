import Foundation
import Testing
@testable import OpenGraphite

/// 論理名（日本語）: キャンバス性能試験用サンプル
/// 概要: 編集処理と画面のテストが、同じ教材をそれぞれ独立した一時ディレクトリで操作できるようにします。
struct CanvasPerformanceSample {
    let root: URL
    var projectURL: URL { root.appendingPathComponent("SampleProject/OpenGraphiteSample.ogp") }

    /// 論理名（日本語）: 検証用サンプル複製関数
    /// 処理概要: 教材と参照資源を複製し、途中で失敗した場合には作成済みのファイルを除去します。
    /// - Throws: 一時領域の作成または複製に失敗した場合のファイルエラー。
    init() throws {
        let fileManager = FileManager.default
        let repository = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        root = fileManager.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try fileManager.createDirectory(at: root, withIntermediateDirectories: true)
        do {
            for path in ["CSS", "public", "SampleProject", "OpenGraphite.contract.json"] {
                try fileManager.copyItem(at: repository.appendingPathComponent(path), to: root.appendingPathComponent(path))
            }
        } catch {
            cleanUp()
            throw error
        }
    }

    /// 論理名（日本語）: 実ページ選択関数
    /// 処理概要: 一時プロジェクトを開き、両試験で同じ教材を選択します。
    /// - Parameter store: 検証中の編集ストア。
    /// - Returns: 選択した教材のページ定義。
    /// - Throws: サンプルに対象の章またはページが存在しない場合のテストエラー。
    @MainActor
    func openTutorial(in store: EditorStore) throws -> OpenGraphitePage {
        store.openProject(at: projectURL)
        let chapters = store.loadedProject?.project.chapters ?? []
        let chapter = try #require(chapters.first { $0.id == "tutorials" })
        let page = try #require(chapter.pages.first { $0.id == "tutorial-objects" })
        store.selectChapter(internalID: chapter.internalID)
        store.selectPage(internalID: page.internalID)
        return page
    }

    /// 論理名（日本語）: 教材複製の後片付け関数
    /// 処理概要: この試験で作成した一時ディレクトリを除去します。
    func cleanUp() {
        try? FileManager.default.removeItem(at: root)
    }
}

/// 論理名（日本語）: キャンバス操作性能の回帰テストスイート
/// 概要: 一時複製した実プロジェクトで解析、保存、同期と選択を計測し、結果の整合性を検証します。
@MainActor
@Suite("キャンバス操作性能の回帰テストスイート")
struct CanvasPerformanceTests {
    /// 論理名（日本語）: 操作時間計測関数
    /// 処理概要: 同じ処理を指定回数実行し、初回と中央値をミリ秒で記録します。
    /// - Parameters:
    ///   - label: 計測名。
    ///   - count: 反復回数。
    ///   - operation: 実行番号を受け取る測定対象。
    /// - Returns: 最後に実行した処理の結果。
    private func measure<Value>(_ label: String, count: Int = 3, _ operation: (Int) throws -> Value) rethrows -> Value {
        var times: [Double] = []
        /// 論理名（日本語）: 単一試行の計測関数
        /// 処理概要: 呼び出し前後の単調時計の差を記録します。
        /// - Parameter index: 試行番号。
        /// - Returns: 対象操作の実行結果。
        func run(_ index: Int) throws -> Value {
            let start = DispatchTime.now().uptimeNanoseconds
            let value = try operation(index)
            let nanoseconds = DispatchTime.now().uptimeNanoseconds - start
            times.append(Double(nanoseconds) / 1_000_000)
            return value
        }
        var value = try run(0)
        for index in 1..<count { value = try run(index) }
        print(String(format: "CANVAS_PERF %@ first=%.3fms median=%.3fms n=%d",
                     label, times[0], times.sorted()[count / 2], count))
        return value
    }

    /// 論理名（日本語）: 実ページの解析・保存・同期計測テスト
    /// 概要: 実ページの再取得、Inspectorの情報、寸法と本文の保存、無変更同期とCSS依存通知の結果を確認します。
    @Test("実ページの再解析・一括保存・無変更同期の処理時間を記録する")
    func testCanvasSampleOperations() throws {
        // コンディション：実サンプルと契約を隔離した一時ディレクトリに複製する（Given）
        let sample = try CanvasPerformanceSample()
        defer { sample.cleanUp() }
        let project = sample.projectURL
        let core = OpenGraphiteAgentCore(contract: .loadDefault(startingAt: sample.root))
        let store = EditorStore()
        let page = try sample.openTutorial(in: store)
        let target = try #require(store.htmlSyncTarget(for: page, segment: .pages))
        let cssURL = OpenGraphiteCompanionCSSDocument.companionURL(forHTMLURL: target.htmlURL)
        let html = try String(contentsOf: target.htmlURL, encoding: .utf8)
        let css = try Data(contentsOf: cssURL)

        // 検証内容：2ページの初回解析と再取得を測り、教材上で参照、同期、寸法と本文の保存を順に行う（When）
        let graph = try measure("graph") { _ in
            try core.pageGraph(projectURL: project, pageID: "tutorial-objects")
        }
        let docsCount = try measure("graph-docs") { _ in
            try core.pageGraph(projectURL: project, pageID: "docs").nodes.count
        }
        let inspector = measure("inspector", count: 5) { _ in
            (
                context: store.selectedHTMLDocumentContext,
                typography: store.selectedLocaleTypography,
                page: store.selectedI18nRuntimeInspection,
                project: store.projectI18nRuntimeInspection
            )
        }
        let before = store.reloadToken(for: target.htmlURL)
        measure("dependency", count: 5) { _ in store.refreshProjectDependencyFromDiskIfChanged(at: cssURL) }
        let notified = store.reloadToken(for: target.htmlURL)
        let synced = measure("unchanged-x20", count: 5) { _ in
            (0..<20).allSatisfy { _ in store.syncHTML(html, target: target) }
        }
        let beforeEdit = store.historyItems.count
        let result = measure("save-width-height") { index in
            store.applyHTMLObjectEditPayload([
                "operation": "setCSSVariables", "nodeInternalID": "tutobjframedemo",
                "values": ["width": "\(321 + index)px", "height": "\(241 + index)px"]
            ], target: target)
        }
        let saved = try core.pageGraph(projectURL: project, pageID: "tutorial-objects")
        let frame = try #require(saved.nodes.first { $0.internalID == "tutobjframedemo" })
        let afterDimensions = store.historyItems.count
        let originalText = try #require(saved.nodes.first { $0.internalID == "tutobjtextdemo" }?.textContent)
        let text = measure("save-text") { index in
            store.applyHTMLObjectEditPayload([
                "operation": "setTextContent", "nodeInternalID": "tutobjtextdemo",
                "previousValue": index == 0 ? originalText : "edited \(index - 1)", "value": "edited \(index)"
            ], target: target)
        }
        let edited = try core.pageGraph(projectURL: project, pageID: "tutorial-objects")

        // 期待値：選択ページの情報を保ち、寸法と本文の保存だけが履歴に入り、HTMLとCSSを復元できる（Then）
        #expect(graph.nodes.count == saved.nodes.count)
        #expect(docsCount > 0)
        #expect(inspector.context.langValue == "ja")
        #expect(inspector.typography != nil && inspector.page != nil && inspector.project != nil)
        #expect(notified == before + 5)
        #expect(synced && beforeEdit == 0)
        #expect(result.updated && afterDimensions == 3)
        #expect(frame.cssVariables["width"] == "323px")
        #expect(frame.cssVariables["height"] == "243px")
        #expect(text.updated && store.historyItems.count == 6)
        #expect(edited.nodes.first { $0.internalID == "tutobjtextdemo" }?.textContent == "edited 2")
        for _ in 0..<3 { store.undoDocumentChange() }
        #expect(try Data(contentsOf: target.htmlURL) == Data(html.utf8))
        #expect(try Data(contentsOf: cssURL) != css)
        for _ in 0..<3 { store.undoDocumentChange() }
        #expect(try Data(contentsOf: cssURL) == css)
        #expect(try Data(contentsOf: target.htmlURL) == Data(html.utf8))
        #expect(store.lastError == nil)
    }

    /// 論理名（日本語）: 大量レイヤーの選択参照計測テスト
    /// 概要: 数千レイヤーの末尾付近でInspectorとWebViewが参照する選択情報の取得を測ります。
    @Test("3,000レイヤーの選択情報を繰り返し取得する")
    func testLargeLayerSelectionRead() {
        // コンディション：3,000件のレイヤーを受信し末尾近くを選択する（Given）
        let store = EditorStore()
        let payload = (0..<3000).map { index in
            ["id": "node-\(index)", "tagName": "div", "internalID": "item-\(index)", "depth": 1] as [String: Any]
        }
        store.ingestNodePayload(payload)
        store.selectNode(id: "node-2920")

        // 検証内容：複数の表示経路が使う選択情報を各100回取得する（When）
        let consistent = measure("selection-x100", count: 5) { _ in
            (0..<100).allSatisfy { _ in
                store.selectedNode?.id == "node-2920" && store.selectedLayerNodeIDsInNodeOrder == ["node-2920"]
            }
        }

        // 期待値：レイヤーの順序と選択を維持し、履歴を作らない（Then）
        #expect(consistent)
        #expect(store.nodes.count == 3000)
        #expect(store.historyItems.isEmpty)
    }

    /// 論理名（日本語）: 多数のスタイル宣言の一括保存テスト
    /// 概要: 500個の既存ルールへ幅と高さを追加し、2項目の削除後に既存の色とHTMLが保たれることを確認します。
    @Test("500レイヤーの寸法をまとめて追加・更新・削除する")
    func testLargeStyleBatchPersistence() throws {
        // コンディション：500レイヤーそれぞれに別の保存先がある文書を用意する（Given）
        let fixture = try EditorStoreHistoryFixture()
        defer { fixture.cleanUp() }
        let count = 500
        let html = "<main>" + (0..<count).map { index in
            "<div data-og-id=\"item\(index)\" data-og-internal-id=\"n-\(index)\">カード\(index)</div>"
        }.joined() + "</main>"
        let css = (0..<count).map { index in
            "[data-og-internal-id=\"n-\(index)\"] { color:red; }\n"
        }.joined()
        try html.write(to: fixture.htmlURL, atomically: true, encoding: .utf8)
        try fixture.writeCompanionCSS(css)
        let core = OpenGraphiteAgentCore(contract: .builtIn)

        /// 論理名（日本語）: 全要素への寸法設定関数
        /// 処理概要: 同じ正本を基準にすべての要素の幅と高さを一度に保存し、経過時間を記録します。
        /// - Parameters:
        ///   - label: 計測名。
        ///   - width: 保存する幅。空の場合は削除。
        ///   - height: 保存する高さ。空の場合は削除。
        /// - Returns: 保存された同名CSS。
        func save(_ label: String, width: String, height: String) throws -> String {
            let previous = try fixture.readCompanionCSS()
            var edits: [OpenGraphiteAgentCore.StyleEdit] = []
            for index in 0..<count {
                edits.append(.init(nodeID: "n-\(index)", property: "width", value: width))
                edits.append(.init(nodeID: "n-\(index)", property: "height", value: height))
            }
            let result = try measure(label, count: 1) { _ in
                try core.setStyleDeclarations(
                    edits, htmlURL: fixture.htmlURL, projectURL: fixture.projectURL, pageID: nil,
                    activeMediaQueries: [], expectedHTML: html, expectedCSS: previous
                )
            }
            try #require(result.updated, "\(result.diagnostics.map(\.code))")
            return try fixture.readCompanionCSS()
        }

        // 検証内容：同じ文書で寸法の追加、桁数の違う値への変更、削除を行う（When）
        let added = try save("batch-add-500", width: "80px", height: "90px")
        let updated = try save("batch-update-500", width: "1024px", height: "7px")
        let removed = try save("batch-remove-500", width: "", height: "")

        // 期待値：全レイヤーが各一回更新され、元の色とHTMLは保存後も変わらない（Then）
        #expect(added.components(separatedBy: "width: 80px;").count == count + 1)
        #expect(added.components(separatedBy: "height: 90px;").count == count + 1)
        #expect(updated.components(separatedBy: "width: 1024px;").count == count + 1)
        #expect(updated.components(separatedBy: "height: 7px;").count == count + 1)
        #expect(!removed.contains("width:") && !removed.contains("height:"))
        #expect(removed.components(separatedBy: "color:red;").count == count + 1)
        #expect(try Data(contentsOf: fixture.htmlURL) == Data(html.utf8))
    }

    /// 論理名（日本語）: フローの相対リンク解決計測テスト
    /// 概要: 40枚のカード間で各5本のリンクを引き、クエリとフラグメントを除いた遷移先を確認します。
    @Test("40ページの相対リンク200本を正しい順序で解決する")
    func testFlowResolutionThroughput() {
        // コンディション：すべてのカードが同じ配置名で5ページ先まで順にリンクする（Given）
        let count = 40
        var pages: [OpenGraphitePage] = []
        var links: [String: [OpenGraphiteStaticFlowLink]] = [:]
        for index in 0..<count {
            let id = "p\(index)"
            pages.append(OpenGraphitePage(
                id: id, internalID: id, path: "pages/\(id).html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: Double(index * 300), y: 0, width: 280, height: 400)
            ))
            for offset in 1...5 {
                let target = (index + offset) % count
                links[id, default: []].append(OpenGraphiteStaticFlowLink(
                    id: "link\(index)-\(offset)", sourceNodeID: "nav\(offset)", sourceLabel: "item",
                    targetHref: "./p\(target).html?from=nav#part", targetURL: "",
                    sourceRect: CGRect(x: 8, y: 30 * offset, width: 40, height: 26)
                ))
            }
        }
        let root = URL(fileURLWithPath: "/tmp/Flow", isDirectory: true)
        let project = OpenGraphiteProject(version: "1", name: "Flow", repositoryRoot: nil,
                                          htmlRoot: "public", cssLibrary: "CSS/OpenGraphite.css", pages: pages)
        let loaded = LoadedOpenGraphiteProject(
            project: project, fileURL: root.appendingPathComponent("Sample.ogp"), rootURL: root
        )

        // 検証内容：同一の配置とリンクを繰り返し解決する（When）
        let result = measure("flow-200", count: 5) { _ in
            OpenGraphiteStaticFlowResolver.connections(
                pages: pages, loadedProject: loaded, linksByPageInternalID: links, linksByPageURL: [:]
            )
        }

        // 期待値：全接続が元の順に並び、最後のページから先頭付近へのリンクも解決できる（Then）
        #expect(result.count == 200)
        #expect(result.first?.targetPageID == "p1")
        #expect(result.last?.targetPageID == "p4")
    }
}
