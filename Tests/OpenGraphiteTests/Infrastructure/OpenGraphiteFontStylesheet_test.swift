import Foundation
import Testing
@testable import OpenGraphite

/// 論理名（日本語）: Web フォントのローカル CSS 生成テスト
/// 概要: 外部通信を行わず、取得先、CSS の構文、保存済み定義を検査します。
@Suite("Webフォント定義の保存")
struct OpenGraphiteFontStylesheetTests {
    /// 論理名（日本語）: 取得先判定テスト
    /// 概要: フォント名の記号が追加パラメーターに変換されないことと、取得先の限定を確認します。
    @Test("選択した書体だけをCSS2へ要求する")
    func testPermittedFontSourceAndFamilyEncoding() throws {
        // コンディション：記号を含む書体名と、取得すべきでない URL を用意する（Given）
        let candidate = OpenGraphiteFontLibrary.googleFontCandidate(familyName: "A+B & C#?", category: "sans-serif")
        let invalid = [
            "http://fonts.googleapis.com/css2?family=Test", "https://fonts.googleapis.com.example.org/css2?family=Test",
            "https://other@fonts.googleapis.com/css2?family=Test", "https://fonts.googleapis.com:1234/css2?family=Test",
            "https://fonts.googleapis.com/css?family=Test", "https://fonts.googleapis.com/css2?display=swap",
            "https://fonts.googleapis.com/css2?family=", "https://fonts.googleapis.com/css2?family=Test&other=value"
        ]

        // 検証内容：候補の URL を生成し、取得可能なものを判定する（When）
        let href = try #require(candidate.stylesheetHref)
        let url = try #require(OpenGraphiteFontStylesheet.googleFontsURL(href))
        let accepted = invalid.compactMap(OpenGraphiteFontStylesheet.googleFontsURL)

        // 期待値：書体名の空白だけを + にし、別ホスト・異なるパス・余計な引数は受け取らない（Then）
        #expect(url.absoluteString == "https://fonts.googleapis.com/css2?family=A%2BB+%26+C%23%3F&display=swap")
        #expect(accepted.isEmpty)
    }

    /// 論理名（日本語）: フォント応答の全件検査テスト
    /// 概要: 末尾の規則や別書体を含め、応答全体が一致した場合だけ保存できることを確認します。
    @Test("複数の書体と文字範囲を維持し、不正な応答は全体を拒否する")
    func testFontDescriptorsMustBeCompleteAndBelongToRequest() throws {
        // コンディション：複数の書体とウェイト、文字範囲、分割フォントを含む応答を用意する（Given）
        let request = try #require(OpenGraphiteFontStylesheet.googleFontsURL(
            "https://fonts.googleapis.com/css2?family=Inter:wght@400..700&family=Noto+Sans+JP&display=swap"
        ))
        let first = """
        /* latin */
        @font-face {
          font-family: 'Inter'; font-style: normal; font-stretch: 100%; font-weight: 400 700;
          font-display: swap; src: url(https://fonts.gstatic.com/s/inter/v1/latin.woff2) format('woff2');
          unicode-range: U+0000-00FF, U+0131;
        }
        """
        let source = first + "\n" + first.replacingOccurrences(of: "'Inter'", with: "'Noto Sans JP'")
        let invalid = [
            first, source + " p { color: red; }", source + " @import 'other.css';", source + " @font-face{",
            source.replacingOccurrences(of: "fonts.gstatic.com", with: "fonts.gstatic.com.example.org"),
            source.replacingOccurrences(of: "font-style: normal", with: "font-style: normal; color: red"),
            source.replacingOccurrences(of: "swap;", with: "swap; font-display: block;")
        ]

        // 検証内容：ローカル CSS を生成して再読込し、不正な応答も個別に検証する（When）
        let css = try OpenGraphiteFontStylesheet.fontFaceCSS(from: source, requestedBy: request)
        let reread = try OpenGraphiteFontStylesheet.fontFaceCSS(from: css, requestedBy: request)

        // 期待値：書体や描画指定に欠落がなく、通常ルールなどが混入した場合は部分保存しない（Then）
        #expect(reread == css)
        #expect(css.contains("font-family:'Noto Sans JP'"))
        #expect(css.contains("font-weight:400 700"))
        #expect(css.contains("unicode-range:U+0000-00FF,U+0131"))
        #expect(OpenGraphiteCSSSourceDocument.provenanceInspection(css).isComplete)
        for response in invalid {
            #expect(throws: OpenGraphiteFontStylesheet.Failure.self) {
                try OpenGraphiteFontStylesheet.fontFaceCSS(from: response, requestedBy: request)
            }
        }
    }

    /// 論理名（日本語）: アプリ同梱フォント定義検査テスト
    /// 概要: 配布されるサンプルのフォント定義もアプリの生成・再利用条件を満たすことを検査します。
    @Test("同梱したサンプルから4書体のローカルCSSをオフラインで再読込できる")
    func testBundledSampleFontStylesheetCanBeValidatedLocally() throws {
        // コンディション：アプリと同梱された public の CSS をディスクから読み取る（Given）
        let url = try #require(Bundle.main.url(forResource: "google-fonts", withExtension: "css", subdirectory: "public/assets/fonts"))
        let source = try String(contentsOf: url, encoding: .utf8)
        let request = try #require(OpenGraphiteFontStylesheet.googleFontsURL(
            "https://fonts.googleapis.com/css2?family=Inter&family=JetBrains+Mono&family=Noto+Sans&family=Noto+Sans+JP"
        ))

        // 検証内容：実際の取得時と同じ検査を通し、定義だけを再出力する（When）
        let css = try OpenGraphiteFontStylesheet.fontFaceCSS(from: source, requestedBy: request)

        // 期待値：コメントを除いた定義をすべて維持し、同梱 HTML もローカル CSS を指す（Then）
        #expect(css == source.split(separator: "\n").filter { $0.hasPrefix("@font-face") }.joined(separator: "\n") + "\n")
        for page in ["index", "downloads"] {
            let pageURL = try #require(Bundle.main.url(forResource: page, withExtension: "html", subdirectory: "public"))
            let document = OpenGraphiteHTMLDocument(html: try String(contentsOf: pageURL, encoding: .utf8))
            let styles = document.parsedTags().filter(document.isCSSStylesheetLinkTag).compactMap { $0.attributeValue(named: "href") }
            #expect(styles.contains("./assets/fonts/google-fonts.css"))
            #expect(!styles.contains { $0.contains("fonts.googleapis.com") })
        }
    }
}
