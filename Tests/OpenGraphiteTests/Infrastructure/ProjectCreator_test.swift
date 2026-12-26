import Foundation
import Testing
@testable import OpenGraphite

/// 論理名（日本語）: プロジェクト作成器関連のテストスイート
/// 概要: 新規 `.ogp` と初期 HTML/CSS seed の生成、既存ファイル保護を確認します。
@Suite("プロジェクト作成器関連のテストスイート")
struct ProjectCreatorTests {
    /// 論理名（日本語）: 新規プロジェクトseed作成テスト
    /// 概要: 拡張子なし URL から `.ogp`、初期 HTML、companion CSS、CSS library を作成できることを検証します。
    @Test("新規ogpと初期HTML/CSSを作成できる")
    func testCreateProjectWritesManifestHTMLAndCSSSeed() throws {
        // コンディション：OpenGraphite.css seed と拡張子なしの作成先を用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：新規 project を作成する（When）
        let createdProjectURL = try creator.createProject(
            at: fixture.rootURL.appendingPathComponent("Created Project")
        )
        let loadedProject = try ProjectLoader().loadProject(at: createdProjectURL)
        let htmlURL = fixture.rootURL.appendingPathComponent("public/index.html")
        let companionCSSURL = fixture.rootURL.appendingPathComponent("public/index.css")
        let cssURL = fixture.rootURL.appendingPathComponent("CSS/OpenGraphite.css")
        let html = try String(contentsOf: htmlURL, encoding: .utf8)
        let css = try String(contentsOf: cssURL, encoding: .utf8)

        // 期待値：既存 loader で開ける self-contained project seed が揃う（Then）
        #expect(createdProjectURL.lastPathComponent == "Created Project.ogp")
        #expect(try OpenGraphiteAgentCore(contract: .builtIn).validateProject(at: createdProjectURL).diagnostics.isEmpty)
        #expect(loadedProject.project.name == "Created Project")
        #expect(loadedProject.project.htmlRoot == "public")
        #expect(loadedProject.project.cssLibrary == "CSS/OpenGraphite.css")
        #expect(loadedProject.project.chapters.count == 1)
        #expect(loadedProject.project.chapters[0].pages.count == 1)
        #expect(loadedProject.project.chapters[0].pages[0].id == "home")
        #expect(loadedProject.project.chapters[0].pages[0].path == "index.html")
        #expect(!loadedProject.project.chapters[0].pages[0].internalID.isEmpty)
        #expect(FileManager.default.fileExists(atPath: companionCSSURL.path))
        #expect(css == fixture.cssSeed)
        #expect(html.contains("<title>Created Project</title>"))
        #expect(html.contains(#"href="../CSS/OpenGraphite.css""#))
        #expect(html.contains(#"href="index.css""#))
        #expect(html.contains(#"<main id="home-root""#))
        #expect(html.contains(#"<h1 id="headline""#))
        #expect(!html.contains("data-og-type"))
    }

    /// 論理名（日本語）: 既存public採用テスト
    /// 概要: 保存先に既存 `public` がある場合は seed を作成せず、HTML も自動登録しないことを検証します。
    @Test("既存publicがある場合は不足する共有CSSだけを補ってHTMLを自動登録しない")
    func testCreateProjectWithExistingPublicSuppliesMissingLibrary() throws {
        // コンディション：既存 web project の public 配下に HTML と CSS がある（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let publicURL = fixture.rootURL.appendingPathComponent("public", isDirectory: true)
        let htmlURL = publicURL.appendingPathComponent("index.html")
        let companionCSSURL = publicURL.appendingPathComponent("index.css")
        try FileManager.default.createDirectory(at: publicURL, withIntermediateDirectories: true)
        try "<!doctype html><html><body>Existing</body></html>".write(
            to: htmlURL,
            atomically: true,
            encoding: .utf8
        )
        try "body { color: red; }\n".write(
            to: companionCSSURL,
            atomically: true,
            encoding: .utf8
        )
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：既存 public と同じディレクトリへ `.ogp` を作成する（When）
        let createdProjectURL = try creator.createProject(
            at: fixture.rootURL.appendingPathComponent("Existing Web.ogp")
        )
        let loadedProject = try ProjectLoader().loadProject(at: createdProjectURL)

        // 期待値：既存ファイルは変更されず、HTML page entry も自動追加されない（Then）
        #expect(loadedProject.project.name == "Existing Web")
        #expect(loadedProject.project.chapters.count == 1)
        #expect(loadedProject.project.chapters[0].pages.isEmpty)
        #expect(loadedProject.project.allPages.isEmpty)
        #expect(try String(contentsOf: htmlURL, encoding: .utf8) == "<!doctype html><html><body>Existing</body></html>")
        #expect(try String(contentsOf: companionCSSURL, encoding: .utf8) == "body { color: red; }\n")
        #expect(try String(contentsOf: loadedProject.cssURL, encoding: .utf8) == fixture.cssSeed)
        #expect(try OpenGraphiteAgentCore(contract: .builtIn).validateProject(at: createdProjectURL).diagnostics.isEmpty)
    }

    /// 論理名（日本語）: 初期CSS検査失敗時の復元テスト
    /// 概要: 共通 CSS を評価できない場合は生成したファイルを取り除き、既存 CSS は保持します。
    @Test("解決できないCSSからプロジェクトを作らず、既存のCSSは変更しない")
    func testInvalidSeedCSSDoesNotLeaveGeneratedFiles() throws {
        // コンディション：新規作成用の seed と利用者作成済みの共有 CSS に未解決の import を用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let invalid = "@import 'missing.css';"
        let fileManager = FileManager.default
        let projectURL = fixture.rootURL.appendingPathComponent("Invalid.ogp")
        let cssURL = fixture.rootURL.appendingPathComponent("CSS/OpenGraphite.css")
        let publicURL = fixture.rootURL.appendingPathComponent("public")
        try invalid.write(to: fixture.cssSourceURL, atomically: true, encoding: .utf8)
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：新規 seed を使う場合と、既存 public と CSS がある場合の生成を試す（When）
        #expect(throws: ProjectCreationError.self) { try creator.createProject(at: projectURL) }
        let initialCreated = [projectURL, cssURL, publicURL.appendingPathComponent("index.html"),
                              publicURL.appendingPathComponent("index.css")].filter { fileManager.fileExists(atPath: $0.path) }
        try fileManager.createDirectory(at: publicURL, withIntermediateDirectories: true)
        try fileManager.createDirectory(at: cssURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        try invalid.write(to: cssURL, atomically: true, encoding: .utf8)
        #expect(throws: ProjectCreationError.self) { try creator.createProject(at: projectURL) }

        // 期待値：両方で作成を拒否し、既存ファイルだけが保持される（Then）
        #expect(initialCreated.isEmpty)
        #expect(!fileManager.fileExists(atPath: projectURL.path))
        #expect(try String(contentsOf: cssURL, encoding: .utf8) == invalid)
    }

    /// 論理名（日本語）: 分離ルートプロジェクトseed作成テスト
    /// 概要: `.ogp` の作成先と project root が異なる場合に、相対 repositoryRoot と root 配下の seed が作成されることを検証します。
    @Test("rootとogp作成先を分けて新規projectを作成できる")
    func testCreateProjectWithSeparateRootWritesRepositoryRoot() throws {
        // コンディション：OpenGraphite.css seed、project root、`.ogp` 保存用ディレクトリを用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let webRootURL = fixture.rootURL.appendingPathComponent("WebRoot", isDirectory: true)
        let metadataURL = fixture.rootURL.appendingPathComponent("Metadata", isDirectory: true)
        let projectURL = metadataURL.appendingPathComponent("Separated.ogp")
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：project root と `.ogp` 作成先を分けて新規 project を作成する（When）
        let createdProjectURL = try creator.createProject(
            at: projectURL,
            projectRootURL: webRootURL,
            copyCSSLibraryWhenPublicExists: false
        )
        let loadedProject = try ProjectLoader().loadProject(at: createdProjectURL)
        let htmlURL = webRootURL.appendingPathComponent("public/index.html")
        let cssURL = webRootURL.appendingPathComponent("CSS/OpenGraphite.css")

        // 期待値：`.ogp` は指定先に作られ、HTML/CSS は project root 配下で解決される（Then）
        #expect(createdProjectURL == projectURL.standardizedFileURL)
        #expect(loadedProject.project.repositoryRoot == "../WebRoot")
        #expect(loadedProject.rootURL == webRootURL.standardizedFileURL)
        #expect(FileManager.default.fileExists(atPath: htmlURL.path))
        #expect(FileManager.default.fileExists(atPath: cssURL.path))
        #expect(loadedProject.htmlURL(for: loadedProject.project.chapters[0].pages[0]) == htmlURL.standardizedFileURL)
    }

    /// 論理名（日本語）: 既存public向けCSS補完テスト
    /// 概要: 既存 `public` がある project root では HTML を自動登録せず、指定時だけ CSS library を補完することを検証します。
    @Test("既存publicがあるrootでも指定時はCSS libraryを補完できる")
    func testCreateProjectWithExistingPublicCanCopyCSSLibrary() throws {
        // コンディション：既存 public を持つ project root と `.ogp` 保存用ディレクトリを用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let webRootURL = fixture.rootURL.appendingPathComponent("ExistingWeb", isDirectory: true)
        let publicURL = webRootURL.appendingPathComponent("public", isDirectory: true)
        let htmlURL = publicURL.appendingPathComponent("index.html")
        let projectURL = fixture.rootURL
            .appendingPathComponent("Metadata", isDirectory: true)
            .appendingPathComponent("Existing Web.ogp")
        try FileManager.default.createDirectory(at: publicURL, withIntermediateDirectories: true)
        try "<!doctype html><html><body>Existing</body></html>".write(
            to: htmlURL,
            atomically: true,
            encoding: .utf8
        )
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：CSS 補完を有効にして `.ogp` を作成する（When）
        let createdProjectURL = try creator.createProject(
            at: projectURL,
            projectRootURL: webRootURL,
            copyCSSLibraryWhenPublicExists: true
        )
        let loadedProject = try ProjectLoader().loadProject(at: createdProjectURL)
        let cssURL = webRootURL.appendingPathComponent("CSS/OpenGraphite.css")

        // 期待値：既存 HTML は触らず、空 Chapter と CSS library が project root に作成される（Then）
        #expect(loadedProject.project.chapters[0].pages.isEmpty)
        #expect(loadedProject.project.repositoryRoot == "../ExistingWeb")
        #expect(try String(contentsOf: htmlURL, encoding: .utf8) == "<!doctype html><html><body>Existing</body></html>")
        #expect(try String(contentsOf: cssURL, encoding: .utf8) == fixture.cssSeed)
    }

    /// 論理名（日本語）: 共有 CSS 補完禁止時の未作成テスト
    /// 概要: 既存の public に共有 CSS を補えない場合は、欠損した参照を持つマニフェストの作成を防ぎます。
    @Test("共有CSSがなく補完も許可されていない場合は作成前に止める")
    func testCreationWithoutMissingLibraryCopyFailsBeforeManifest() throws {
        // コンディション：共有 CSS のない既存 public を用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let projectURL = fixture.rootURL.appendingPathComponent("Empty.ogp")
        let publicURL = fixture.rootURL.appendingPathComponent("public")
        try FileManager.default.createDirectory(at: publicURL, withIntermediateDirectories: true)
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：共有 CSS のコピーを明示的に無効にして作成を試みる（When）
        #expect(throws: ProjectCreationError.self) {
            try creator.createProject(at: projectURL, projectRootURL: fixture.rootURL, copyCSSLibraryWhenPublicExists: false)
        }

        // 期待値：既存のファイルを維持し、CSS のないプロジェクトを生成しない（Then）
        #expect(!FileManager.default.fileExists(atPath: projectURL.path))
        #expect(!FileManager.default.fileExists(atPath: fixture.rootURL.appendingPathComponent("CSS/OpenGraphite.css").path))
        #expect(try FileManager.default.contentsOfDirectory(atPath: publicURL.path).isEmpty)
    }

    /// 論理名（日本語）: 既存ogp保護テスト
    /// 概要: 作成先 `.ogp` が既に存在する場合に上書きしないことを検証します。
    @Test("既存ogpは上書きしない")
    func testCreateProjectRejectsExistingProjectFile() throws {
        // コンディション：既に存在する `.ogp` と CSS seed を用意する（Given）
        let fixture = try ProjectCreatorFixture()
        defer { fixture.cleanUp() }
        let projectURL = fixture.rootURL.appendingPathComponent("Existing.ogp")
        try "existing".write(to: projectURL, atomically: true, encoding: .utf8)
        let creator = ProjectCreator(cssLibrarySourceURL: { fixture.cssSourceURL })

        // 検証内容：同じ URL に新規 project を作成する（When）
        do {
            try creator.createProject(at: projectURL)
            Issue.record("既存 `.ogp` への作成が成功してはいけません。")
        } catch ProjectCreationError.projectAlreadyExists(let rejectedURL) {
            // 期待値：既存 `.ogp` が保護され、内容が保持される（Then）
            #expect(rejectedURL == projectURL.standardizedFileURL)
            #expect(try String(contentsOf: projectURL, encoding: .utf8) == "existing")
        } catch {
            Issue.record("想定外のエラーです: \(error)")
        }
    }
}

/// 論理名（日本語）: プロジェクト作成器テスト用フィクスチャ
/// 概要: 一時ディレクトリと OpenGraphite.css seed を生成し、各テストからファイルシステムを分離します。
///
/// プロパティ:
/// - `rootURL`: テスト専用の一時ルートディレクトリ。
/// - `cssSourceURL`: creator に渡す CSS seed URL。
/// - `cssSeed`: CSS seed の内容。
private final class ProjectCreatorFixture {
    let rootURL: URL
    let cssSourceURL: URL
    let cssSeed = "body { margin: 0; }\n"

    /// 論理名（日本語）: フィクスチャ初期化関数
    /// 処理概要: 一意な一時ディレクトリと CSS seed file を作成します。
    init() throws {
        rootURL = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenGraphiteProjectCreatorTests-\(UUID().uuidString)", isDirectory: true)
        let seedDirectoryURL = rootURL.appendingPathComponent("Seed", isDirectory: true)
        cssSourceURL = seedDirectoryURL.appendingPathComponent("OpenGraphite.css")
        try FileManager.default.createDirectory(at: seedDirectoryURL, withIntermediateDirectories: true)
        try cssSeed.write(to: cssSourceURL, atomically: true, encoding: .utf8)
    }

    /// 論理名（日本語）: fixture削除関数
    /// 処理概要: テストで作成した一時ディレクトリを削除します。
    func cleanUp() {
        try? FileManager.default.removeItem(at: rootURL)
    }
}
