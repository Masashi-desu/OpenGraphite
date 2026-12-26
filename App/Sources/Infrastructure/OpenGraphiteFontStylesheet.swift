import Foundation

/// 論理名（日本語）: Webフォント用スタイルシート
/// 概要: 利用者が Google Fonts を選択した時だけ CSS2 の応答を取得し、検証済みの @font-face をローカル CSS に変換します。
enum OpenGraphiteFontStylesheet {
    /// 論理名（日本語）: フォント定義の取得失敗
    /// 概要: 取得・構文検査・保存先のいずれで失敗したかを Inspector に示します。
    enum Failure: LocalizedError {
        case invalidResponse
        case unsupportedCSS
        case invalidDestination
        case unresolved(String)

        var errorDescription: String? {
            switch self {
            case .invalidResponse: return "Google Fonts からフォント定義を取得できませんでした。"
            case .unsupportedCSS: return "Google Fonts の応答に未対応の定義が含まれているため、保存を中止しました。"
            case .invalidDestination: return "フォント用 CSS の保存先がプロジェクト外、または既存ファイルと競合しています。"
            case .unresolved(let reason): return "フォントの CSS を確認できません。\(reason)"
            }
        }
    }

    /// 論理名（日本語）: Google Fonts CSS2取得先判定関数
    /// 処理概要: アプリから取得する URL を CSS2 のフォント指定に限定します。CSS の内容は別途検証します。
    ///
    /// - Parameter href: 候補または埋め込み用 link の URL。
    /// - Returns: Google Fonts CSS2 の取得先。その他の URL は nil。
    static func googleFontsURL(_ href: String) -> URL? {
        guard let parts = URLComponents(string: href),
              parts.scheme == "https", parts.host == "fonts.googleapis.com", parts.percentEncodedPath == "/css2",
              parts.port == nil, parts.user == nil, parts.password == nil, parts.fragment == nil,
              let query = parts.queryItems, query.contains(where: { $0.name == "family" }),
              query.allSatisfy({ ["family", "display"].contains($0.name) && $0.value?.isEmpty == false })
        else { return nil }
        return parts.url
    }

    /// 論理名（日本語）: Google Fonts CSS2取得関数
    /// 処理概要: WebKit 用の分割 WOFF2 定義を要求します。プロジェクト読込・検証・ビルド時は実行しません。
    ///
    /// - Parameter url: 利用者が選んだフォントの CSS2 URL。
    /// - Returns: 選択時のスタイルシート原文。
    static func fetch(_ url: URL) async throws -> String {
        guard googleFontsURL(url.absoluteString) == url else { throw Failure.invalidResponse }
        var request = URLRequest(url: url, timeoutInterval: 15)
        request.httpShouldHandleCookies = false
        request.setValue("text/css", forHTTPHeaderField: "Accept")
        request.setValue(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.6 Safari/605.1.15 OpenGraphite",
            forHTTPHeaderField: "User-Agent"
        )
        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200,
              http.url == url, http.mimeType == "text/css", data.count <= 2_000_000,
              let source = String(data: data, encoding: .utf8)
        else { throw Failure.invalidResponse }
        return source
    }

    /// 論理名（日本語）: フォント専用CSS生成関数
    /// 処理概要: 全文を検査し、書体・太さ・文字範囲ごとの @font-face だけを再構成します。不明な規則や配信先は拒否します。
    ///
    /// - Parameters:
    ///   - source: CSS2 の応答または保存済みの定義。
    ///   - url: 取得時のリクエスト URL。指定した場合は全書体の一致も確認します。
    /// - Returns: 要素のスタイルを変更しない標準 CSS。
    static func fontFaceCSS(from source: String, requestedBy url: URL? = nil) throws -> String {
        guard source.utf8.count <= 2_000_000 else { throw Failure.invalidResponse }
        var families = Set<String>()
        let stylesheet = source.replacingOccurrences(of: #"(?s)/\*.*?\*/"#, with: "", options: .regularExpression)
        let blocks = try NSRegularExpression(pattern: #"@font-face\s*\{([^{}]*)\}"#)
        let text = stylesheet as NSString
        let matches = blocks.matches(in: stylesheet, range: NSRange(location: 0, length: text.length))
        guard !matches.isEmpty else { throw Failure.unsupportedCSS }
        var offset = 0
        var output = ""
        let order = ["font-family", "font-style", "font-weight", "font-stretch", "font-display", "src", "unicode-range"]
        for block in matches {
            let gap = text.substring(with: NSRange(location: offset, length: block.range.location - offset))
            guard gap.allSatisfy(\.isWhitespace) else { throw Failure.unsupportedCSS }
            offset = NSMaxRange(block.range)
            let body = text.substring(with: block.range(at: 1))
            var descriptors: [String: String] = [:]
            for item in body.split(separator: ";") {
                let pair = item.trimmingCharacters(in: .whitespacesAndNewlines)
                if pair.isEmpty { continue }
                guard let colon = pair.firstIndex(of: ":") else { throw Failure.unsupportedCSS }
                let name = pair[..<colon].trimmingCharacters(in: .whitespacesAndNewlines)
                let value = pair[pair.index(after: colon)...].trimmingCharacters(in: .whitespacesAndNewlines)
                guard descriptors[name] == nil, validDescriptor(name, value) else { throw Failure.unsupportedCSS }
                descriptors[name] = value.replacingOccurrences(of: ", ", with: ",")
            }
            guard let family = descriptors["font-family"], descriptors["src"] != nil else { throw Failure.unsupportedCSS }
            families.insert(family.dropFirst().dropLast().lowercased())
            if descriptors["font-style"] == "normal" { descriptors.removeValue(forKey: "font-style") }
            if ["normal", "100%"].contains(descriptors["font-stretch"]) { descriptors.removeValue(forKey: "font-stretch") }
            let definitions = order.compactMap { name in descriptors[name].map { "\(name):\($0)" } }
            output += "@font-face{" + definitions.joined(separator: ";") + "}\n"
        }
        guard text.substring(from: offset).allSatisfy(\.isWhitespace) else { throw Failure.unsupportedCSS }
        if let url {
            let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? []
            let requested = items.filter { $0.name == "family" }.compactMap { item in
                item.value?.prefix { $0 != ":" }.replacingOccurrences(of: "+", with: " ").lowercased()
            }
            guard !requested.isEmpty, Set(requested) == families else { throw Failure.invalidResponse }
        }
        return output
    }

    /// 論理名（日本語）: フォント記述子の値検査関数
    /// 処理概要: URL、書体名、文字範囲などを値全体で検査し、別の規則・任意の外部ファイルを混入させません。
    ///
    /// - Parameters:
    ///   - name: 記述子名。
    ///   - value: 単一の値。
    /// - Returns: 保存可能な記述子なら true。
    private static func validDescriptor(_ name: String, _ value: String) -> Bool {
        let pattern: String
        switch name {
        case "font-family": pattern = #"(['"])[\p{L}\p{M}\p{N} ._-]+\1"#
        case "font-style": return ["normal", "italic", "oblique"].contains(value)
        case "font-weight": pattern = #"(?:[1-9][0-9]{0,2}|1000)(?: (?:[1-9][0-9]{0,2}|1000))?"#
        case "font-stretch": pattern = #"(?:normal|[0-9]+(?:\.[0-9]+)?%)"#
        case "font-display": return ["auto", "block", "swap", "fallback", "optional"].contains(value)
        case "src":
            pattern = #"url\((['"]?)https://fonts\.gstatic\.com/s/[a-z0-9_-]+/v[0-9]+/[A-Za-z0-9_.-]+\.(?:woff2?|ttf)\1\)\s+format\((['"])(?:woff2?|truetype)\2\)"#
        case "unicode-range": pattern = #"U\+[A-Fa-f0-9?]{1,6}(?:-[A-Fa-f0-9]{1,6})?(?:,\s*U\+[A-Fa-f0-9?]{1,6}(?:-[A-Fa-f0-9]{1,6})?)*"#
        default: return false
        }
        return value.range(of: #"\A"# + pattern + #"\z"#, options: .regularExpression) != nil
    }
}
