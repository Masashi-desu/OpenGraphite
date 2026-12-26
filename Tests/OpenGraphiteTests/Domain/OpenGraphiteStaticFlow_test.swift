import CoreGraphics
import Foundation
import Testing
@testable import OpenGraphite

/// 論理名（日本語）: 静的フロー解決関連のテストスイート
/// 概要: HTML の静的リンクと Pages の配置名から、フロー接続が正しく絞り込まれることを確認します。
@Suite("静的フロー解決関連のテストスイート")
struct OpenGraphiteStaticFlowTests {
    /// 論理名（日本語）: 複数の遷移先候補の順序テスト
    /// 概要: URLと旧タイトルの両方に候補があっても自身を除外し、元のページ順を維持します。
    @Test("複数の参照キーが一致するときは自身を除いた先頭カードを優先する")
    func testConnectionsRespectOriginalOrderAcrossReferenceKeys() throws {
        // コンディション：同じタイトルの送信元と候補、URLが一致する別候補を用意する（Given）
        let root = URL(fileURLWithPath: "/tmp/FlowOrder", isDirectory: true)
        let pages = ["home", "first", "target"].enumerated().map { index, id in
            OpenGraphitePage(
                id: id, internalID: id, title: "target.html", path: id + ".html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: Double(index * 200), y: 0, width: 150, height: 100)
            )
        }
        let project = OpenGraphiteProject(version: "1", name: "Order", repositoryRoot: nil,
                                          htmlRoot: "public", cssLibrary: "CSS/OpenGraphite.css", pages: pages)
        let loaded = LoadedOpenGraphiteProject(
            project: project, fileURL: root.appendingPathComponent("Project.ogp"), rootURL: root
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "link", sourceNodeID: "nav", sourceLabel: "Next",
            targetHref: "./target.html?from=nav#title", targetURL: "",
            sourceRect: CGRect(x: 1, y: 2, width: 20, height: 30)
        )

        // 検証内容：送信元以外のカードの順序だけを逆にして接続先を再計算する（When）
        let first = OpenGraphiteStaticFlowResolver.connections(
            pages: pages, loadedProject: loaded, linksByPageInternalID: ["home": [link]], linksByPageURL: [:]
        )
        let reordered = OpenGraphiteStaticFlowResolver.connections(
            pages: [pages[0], pages[2], pages[1]], loadedProject: loaded,
            linksByPageInternalID: ["home": [link]], linksByPageURL: [:]
        )

        // 期待値：正規化したキーの列挙順に依存せず、表示順の先頭が遷移先になる（Then）
        #expect(first.map(\.targetPageInternalID) == ["first"])
        #expect(reordered.map(\.targetPageInternalID) == ["target"])
    }

    /// 論理名（日本語）: 同名配置フロー解決テスト
    /// 概要: 同じ HTML path を持つ複数配置がある場合、遷移元と同じ配置名の page だけを接続することを検証します。
    @Test("同じ配置名のPages同士だけで静的フローを解決する")
    func testConnectionsResolveOnlyMatchingCanvasName() throws {
        // コンディション：desktop/mobile の docs 配置を同じ path で持つ project を用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home-desktop",
                internalID: "home-desktop-card",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 0, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs-desktop",
                internalID: "docs-desktop-card",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 200, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs-mobile",
                internalID: "docs-mobile-card",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "mobile", x: 400, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let project = OpenGraphiteProject(
            version: "1",
            name: "Static Flow",
            repositoryRoot: nil,
            htmlRoot: "public",
            cssLibrary: "CSS/OpenGraphite.css",
            pages: pages
        )
        let loadedProject = LoadedOpenGraphiteProject(
            project: project,
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "home-docs",
            sourceNodeID: "docs-button",
            sourceLabel: "Docs",
            targetHref: "./docs.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：home desktop の静的リンクをフロー接続へ解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageURL: [
                loadedProject.htmlURL(for: pages[0]).standardizedFileURL: [link]
            ]
        )

        // 期待値：desktop 名を持つ docs 配置だけへ接続され、mobile 配置は混在しない（Then）
        #expect(connections.count == 1)
        guard let connection = connections.first else {
            Issue.record("静的フロー接続が生成されませんでした。")
            return
        }
        #expect(connection.sourcePageID == "home-desktop")
        #expect(connection.targetPageID == "docs-desktop")
        #expect(connection.sourcePageInternalID == "home-desktop-card")
        #expect(connection.targetPageInternalID == "docs-desktop-card")
        #expect(connection.sourcePoint == CGPoint(x: 48, y: 28))
        #expect(connection.sourceSide == .right)
        #expect(connection.targetPoint == CGPoint(x: 200, y: 0))
        #expect(connection.targetSide == .left)
    }

    /// 論理名（日本語）: 同名Page内部IDフロー解決テスト
    /// 概要: 同じ page ID/path を持つ別カードがある場合、内部 ID で別 page として扱い、同じ配置名の page へ接続することを検証します。
    @Test("同じpage IDの別カードも同じ配置名なら静的フローの遷移先にできる")
    func testConnectionsResolveSamePageNameByInternalID() throws {
        // コンディション：同じ page ID/path を持つ desktop/mobile の page 配置を用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home",
                internalID: "home-desktop-card",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 0, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "home",
                internalID: "home-mobile-card",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "mobile", x: 200, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "home",
                internalID: "home-desktop-target-card",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 400, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let loadedProject = LoadedOpenGraphiteProject(
            project: OpenGraphiteProject(
                version: "1",
                name: "Static Flow",
                repositoryRoot: nil,
                htmlRoot: "public",
                cssLibrary: "CSS/OpenGraphite.css",
                pages: pages
            ),
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "home-link",
            sourceNodeID: "home-button",
            sourceLabel: "Home",
            targetHref: "./index.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：source と同じ page ID/path へのリンクを静的フロー接続へ解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageInternalID: [
                "home-desktop-card": [link]
            ],
            linksByPageURL: [:]
        )

        // 期待値：同じ内部 ID の source は除外しつつ、同じ配置名を持つ別カードへ接続される（Then）
        #expect(connections.count == 1)
        guard let connection = connections.first else {
            Issue.record("同名 page の静的フロー接続が生成されませんでした。")
            return
        }
        #expect(connection.sourcePageID == "home")
        #expect(connection.sourcePageInternalID == "home-desktop-card")
        #expect(connection.targetPageID == "home")
        #expect(connection.targetPageInternalID == "home-desktop-target-card")
    }

    /// 論理名（日本語）: ファイル名フロー解決テスト
    /// 概要: data-og-target などが page のファイル名を参照する場合でも、同じ配置名の page へ接続できることを検証します。
    @Test("pageファイル名を参照する静的リンクも同じ配置名のpageへ解決する")
    func testConnectionsResolveTargetByPageFileName() throws {
        // コンディション：target page と、そのファイル名を raw target に持つリンクを用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home",
                internalID: "home-card",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 0, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs",
                internalID: "docs-card",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 200, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let loadedProject = LoadedOpenGraphiteProject(
            project: OpenGraphiteProject(
                version: "1",
                name: "Static Flow",
                repositoryRoot: nil,
                htmlRoot: "public",
                cssLibrary: "CSS/OpenGraphite.css",
                pages: pages
            ),
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "docs-file-name",
            sourceNodeID: "docs-button",
            sourceLabel: "Docs",
            targetHref: "docs.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：ファイル名を参照するリンクを静的フロー接続へ解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageInternalID: [
                "home-card": [link]
            ],
            linksByPageURL: [:]
        )

        // 期待値：targetHref がファイル名の場合でも target page が解決される（Then）
        #expect(connections.count == 1)
        #expect(connections.first?.targetPageInternalID == "docs-card")
    }

    /// 論理名（日本語）: 左向きフロー接続テスト
    /// 概要: 遷移元が遷移先より右側にある場合、ボタン左端から遷移先プレビュー右上へ接続することを検証します。
    @Test("遷移元が右側にある場合はボタン左端から遷移先右上へ静的フローを接続する")
    func testConnectionsUseTargetRightSideWhenSourceIsRightOfTarget() throws {
        // コンディション：source が target の右側に配置された project を用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home-desktop",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 300, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs-desktop",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 0, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let project = OpenGraphiteProject(
            version: "1",
            name: "Static Flow",
            repositoryRoot: nil,
            htmlRoot: "public",
            cssLibrary: "CSS/OpenGraphite.css",
            pages: pages
        )
        let loadedProject = LoadedOpenGraphiteProject(
            project: project,
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "home-docs",
            sourceNodeID: "docs-button",
            sourceLabel: "Docs",
            targetHref: "./docs.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：右側配置の source から target page への静的リンクを解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageURL: [
                loadedProject.htmlURL(for: pages[0]).standardizedFileURL: [link]
            ]
        )

        // 期待値：source ボタン左端から、target の左端ではなく source に近い右上へ接続される（Then）
        #expect(connections.count == 1)
        guard let connection = connections.first else {
            Issue.record("静的フロー接続が生成されませんでした。")
            return
        }
        #expect(connection.sourcePoint == CGPoint(x: 312, y: 28))
        #expect(connection.sourceSide == .left)
        #expect(connection.targetPoint == CGPoint(x: 100, y: 0))
        #expect(connection.targetSide == .right)
    }

    /// 論理名（日本語）: 配置名不一致フロー除外テスト
    /// 概要: 遷移先候補があっても配置名が一致しない場合、接続を生成しないことを検証します。
    @Test("配置名が一致しない遷移先は静的フローから除外する")
    func testConnectionsSkipDifferentCanvasName() {
        // コンディション：遷移元と異なる配置名の target page だけを持つ project を用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home-desktop",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "desktop", x: 0, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs-mobile",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "mobile", x: 200, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let loadedProject = LoadedOpenGraphiteProject(
            project: OpenGraphiteProject(
                version: "1",
                name: "Static Flow",
                repositoryRoot: nil,
                htmlRoot: "public",
                cssLibrary: "CSS/OpenGraphite.css",
                pages: pages
            ),
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "home-docs",
            sourceNodeID: "docs-button",
            sourceLabel: "Docs",
            targetHref: "./docs.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：home desktop の静的リンクをフロー接続へ解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageURL: [
                loadedProject.htmlURL(for: pages[0]).standardizedFileURL: [link]
            ]
        )

        // 期待値：同名配置の target がないため接続は生成されない（Then）
        #expect(connections.isEmpty)
    }

    /// 論理名（日本語）: 空配置名フロー除外テスト
    /// 概要: 名前なしが空文字として明示されていても、空名同士ではフロー接続を生成しないことを検証します。
    @Test("空の配置名同士は静的フローから除外する")
    func testConnectionsSkipEmptyCanvasName() {
        // コンディション：名前なしを空文字で明示した source / target page を用意する（Given）
        let pages = [
            OpenGraphitePage(
                id: "home",
                path: "index.html",
                canvas: OpenGraphiteCanvas(name: "", x: 0, y: 0, width: 100, height: 100)
            ),
            OpenGraphitePage(
                id: "docs",
                path: "docs.html",
                canvas: OpenGraphiteCanvas(name: "", x: 200, y: 0, width: 100, height: 100)
            )
        ]
        let rootURL = URL(fileURLWithPath: "/tmp/OpenGraphiteStaticFlow", isDirectory: true)
        let loadedProject = LoadedOpenGraphiteProject(
            project: OpenGraphiteProject(
                version: "1",
                name: "Static Flow",
                repositoryRoot: nil,
                htmlRoot: "public",
                cssLibrary: "CSS/OpenGraphite.css",
                pages: pages
            ),
            fileURL: rootURL.appendingPathComponent("Project.ogp"),
            rootURL: rootURL
        )
        let link = OpenGraphiteStaticFlowLink(
            id: "home-docs",
            sourceNodeID: "docs-button",
            sourceLabel: "Docs",
            targetHref: "./docs.html",
            targetURL: "",
            sourceRect: CGRect(x: 12, y: 20, width: 36, height: 16)
        )

        // 検証内容：空の配置名を持つ page 同士で静的リンクを解決する（When）
        let connections = OpenGraphiteStaticFlowResolver.connections(
            pages: pages,
            loadedProject: loadedProject,
            linksByPageURL: [
                loadedProject.htmlURL(for: pages[0]).standardizedFileURL: [link]
            ]
        )

        // 期待値：名前なしは同名扱いせず、接続は生成されない（Then）
        #expect(connections.isEmpty)
    }
}
