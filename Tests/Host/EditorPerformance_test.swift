import AppKit
import Testing
import WebKit
@testable import OpenGraphite

/// 論理名（日本語）: 画面計測用のプロセス一覧
/// 概要: テスト起動前の他アプリの WebKit を除外し、制御プロセスの子孫も集計します。
private struct MemorySample {
    private var parent: [Int: Int] = [:]
    private var rss: [Int: Int] = [:]
    private var webkit = Set<Int>()
    private let app = Int(ProcessInfo.processInfo.processIdentifier)

    /// 論理名（日本語）: 常駐サイズの取得
    /// 処理概要: ps の出力からプロセス関係と RSS だけを抽出します。
    init() throws {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/ps")
        process.arguments = ["-axo", "pid=,ppid=,rss=,comm="]
        let pipe = Pipe()
        process.standardOutput = pipe
        try process.run()
        let lines = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        for line in lines.split(separator: "\n") {
            let values = line.split(maxSplits: 3, whereSeparator: { $0 == " " })
            guard values.count == 4, let id = Int(values[0]) else { continue }
            parent[id] = Int(values[1])
            rss[id] = Int(values[2])
            if values[3].contains("/com.apple.WebKit.") { webkit.insert(id) }
        }
        rss.removeValue(forKey: Int(process.processIdentifier))
    }

    /// 論理名（日本語）: 画面ごとのメモリ集計
    /// 処理概要: アプリ本体、直接起動したプロセス群、計測中に増えた WebKit XPC の RSS を KiB で分けます。
    /// - Parameter baseline: ウィンドウ生成前の一覧。
    /// - Returns: 集計値と対象件数。
    func sizes(since baseline: MemorySample) -> [String: Int] {
        var children: Set<Int> = [app]
        while true {
            let next = children.union(parent.compactMap { children.contains($0.value) ? $0.key : nil })
            if next == children { break }
            children = next
        }
        children.remove(app)
        let system = webkit.subtracting(baseline.webkit).subtracting(children)
        return ["app": rss[app] ?? 0, "webKit": system.compactMap { rss[$0] }.reduce(0, +),
                "children": children.compactMap { rss[$0] }.reduce(0, +),
                "childCount": children.compactMap { rss[$0] }.count, "webKitCount": system.count]
    }
}

extension EditorHarness {
    /// 論理名（日本語）: 教材を使った計測データの準備
    /// 処理概要: 対象章を先頭にし、必要なページ数だけ残します。複数ページ時は Flow 用のリンクを追加します。
    /// - Parameter count: 同じ章に配置する教材数。
    /// - Returns: 一時プロジェクトと書き込み確認用 CSS の URL。
    func benchmarkProject(_ count: Int) throws -> (URL, URL) {
        let source = resources.appendingPathComponent("Examples/Sample")
        let folder = root.appendingPathComponent("benchmark")
        try files.copyItem(at: source, to: folder)
        let project = folder.appendingPathComponent("SampleProject/OpenGraphiteSample.ogp")
        var data = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: project)) as? [String: Any])
        let chapters = try #require(data["chapters"] as? [[String: Any]])
        var chapter = try #require(chapters.first { $0["id"] as? String == "tutorials" })
        let pages = try #require(chapter["pages"] as? [[String: Any]])
        chapter["pages"] = Array(pages.prefix(count))
        if count < 10 {
            chapter["annotations"] = []
            chapter["guides"] = []
        }
        data["chapters"] = [chapter] + chapters.filter { $0["id"] as? String != "tutorials" }
        try JSONSerialization.data(withJSONObject: data, options: [.sortedKeys, .prettyPrinted]).write(to: project)
        for i in 1..<count {
            let path = try #require(pages[i]["path"] as? String)
            let file = folder.appendingPathComponent("public/" + path)
            let html = try String(contentsOf: file, encoding: .utf8)
            let anchor = "<a href='tutorial-objects.html'>01</a></body>"
            try html.replacingOccurrences(of: "</body>", with: anchor).write(to: file, atomically: true, encoding: .utf8)
        }
        return (project, folder.appendingPathComponent("public/tutorial-objects.css"))
    }

    /// 論理名（日本語）: 連続パン中のレイアウト計測
    /// 処理概要: 各ホイール入力から変形後の座標を読み取れるまでを測ります。非表示ウィンドウの描画完了時刻は含めません。
    /// - Returns: 一操作にかかったミリ秒の配列。
    func panSamples() async throws -> [Double] {
        let view = try #require(canvas)
        let code = """
            const world = document.getElementById('world'), space = document.getElementById('space');
            const before = world.getBoundingClientRect().left;
            await new Promise((resolve, reject) => {
              const observer = new MutationObserver(() => {
                if (world.getBoundingClientRect().left !== before) {
                  observer.disconnect(); clearTimeout(timer); resolve();
                }
              });
              const timer = setTimeout(() => { observer.disconnect(); reject('no pan'); }, 2000);
              observer.observe(world, {attributes: true, attributeFilter: ['style']});
              space.dispatchEvent(new WheelEvent('wheel', {bubbles:true, cancelable:true, deltaX: delta}));
            });
            return world.getBoundingClientRect().left;
            """
        var samples = [Double]()
        for i in 0..<35 {
            let start = DispatchTime.now().uptimeNanoseconds
            _ = try await view.callAsyncJavaScript(code, arguments: ["delta": i.isMultiple(of: 2) ? 4 : -4],
                                                   in: nil, contentWorld: .page)
            if i >= 5 { samples.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000) }
        }
        return samples
    }
}

extension EditorTests {
    /// 論理名（日本語）: Release 版の実操作計測
    /// 処理概要: 非表示の製品ビューから実際に操作し、準備、保存、再描画、Flow とエンジン切替を測ります。
    @Test("Release 版のキャンバス応答を記録する",
          .enabled(if: ProcessInfo.processInfo.environment["OG_PERF_PAGES"] != nil))
    func performance() async throws {
        // コンディション：計測ごとに別のプロセスで教材を開く（Given）
        let env = ProcessInfo.processInfo.environment
        let count = try #require(env["OG_PERF_PAGES"].flatMap(Int.init))
        try #require([1, 2, 10].contains(count))
        let baseline = try MemorySample()
        let packs = env["OG_TEST_PREVIEW"]
        let h = try EditorHarness(engines: packs.map { URL(fileURLWithPath: $0) })
        defer { h.close() }
        var result = [String: Any]()
        var times = [String: Double]()
        var memory = [String: [String: Int]]()
        memory["start"] = baseline.sizes(since: baseline)
        /// 論理名（日本語）: 単調時計の差分
        /// 処理概要: 経過時間をミリ秒単位に直します。
        /// - Parameter start: 開始時刻。
        /// - Returns: 経過ミリ秒。
        func elapsed(_ start: UInt64) -> Double {
            Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
        }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel, interval: 5)
        times["welcome"] = elapsed(h.openedAt)
        memory["welcome"] = try MemorySample().sizes(since: baseline)
        let (project, css) = try h.benchmarkProject(count)
        let start = DispatchTime.now().uptimeNanoseconds
        h.editor.openProject(project)
        let active = "find('.sheet.active[data-engine=system] iframe')"
        try await h.wait(active, in: h.canvas, seconds: 20, interval: 5)
        times["firstLayout"] = elapsed(start)
        let layer = "find('[data-node=tutobjframedemo]')"
        try await h.wait(layer, in: h.panel, interval: 5)
        times["nodesReady"] = elapsed(start)
        result["nodes"] = try await h.js("get('layers').querySelectorAll('[data-node]').length")
        memory["ready"] = try MemorySample().sizes(since: baseline)
        try await h.js("\(layer).click()")
        let field = "find('input[data-property=width]')"
        try await h.wait("\(field) && !\(field).readOnly", in: h.panel, interval: 5)
        let outline = "find('.outline:not(.hover) em')"
        try await h.wait(outline, in: h.canvas, interval: 5)
        result["originalSize"] = try await h.js("\(outline).textContent", in: h.canvas)
        // 検証内容：幅を設定し、書き込みと表示の確定を別々に観測する（When）
        // 比較元の教材試験と同じく、選択後の WebView 通知を待ってから入力する。
        try await Task.sleep(for: .milliseconds(140))
        let revision = try await h.js("find('.sheet.active').dataset.revision", in: h.canvas)
        let change = DispatchTime.now().uptimeNanoseconds
        try await h.js("set(\(field),'296px')")
        while !((try? String(contentsOf: css, encoding: .utf8))?.contains("width: 296px") ?? false) {
            try #require(elapsed(change) < 10000)
            try await Task.sleep(for: .milliseconds(2))
        }
        times["widthWrite"] = elapsed(change)
        try await h.wait("""
            \(active) && find('.sheet.active').dataset.revision !== '\(revision)' &&
              \(outline)?.textContent.startsWith('296 ×')
            """, in: h.canvas, interval: 5)
        times["widthLayout"] = elapsed(change)
        memory["edited"] = try MemorySample().sizes(since: baseline)
        let fit = DispatchTime.now().uptimeNanoseconds
        try await h.js("click('fit')")
        let all = "document.querySelectorAll('.sheet[data-engine=system] iframe').length === \(count)"
        try await h.wait(all, in: h.canvas, seconds: 30, interval: 5)
        times["allPages"] = elapsed(fit)
        memory["allPages"] = try MemorySample().sizes(since: baseline)
        result["pan"] = try await h.panSamples()
        let flow = DispatchTime.now().uptimeNanoseconds
        try await h.js("click('flow')")
        try await h.wait("get('flow').dataset.links === '\(count-1)'", in: h.canvas, interval: 5)
        times["flow"] = elapsed(flow)
        result["flowPan"] = try await h.panSamples()
        memory["flow"] = try MemorySample().sizes(since: baseline)
        if packs != nil {
            for (index, name) in ["webkit", "chromium", "system", "webkit", "chromium", "system"].enumerated() {
                let key = name + (index < 3 ? "First" : "Again")
                let tick = DispatchTime.now().uptimeNanoseconds
                try await h.js("click('engine-picker'),click('\(name)')")
                try await h.wait("find('.sheet.active[data-engine=\(name)]') && \(outline)?.textContent.startsWith('296 ×')",
                                 in: h.canvas, seconds: 45, interval: 5)
                times[key] = elapsed(tick)
                try await h.wait("document.querySelectorAll('.sheet[data-engine=\(name)]').length === \(count) && get('flow').dataset.links === '\(count-1)'",
                                 in: h.canvas, seconds: 90)
                times[key + "All"] = elapsed(tick)
                memory[key] = try MemorySample().sizes(since: baseline)
            }
        }
        // 期待値：原稿に編集結果が残り、標準描画で制御プロセスの常駐がない（Then）
        #expect(try String(contentsOf: css, encoding: .utf8).contains("width: 296px"))
        #expect(memory["ready"]?["childCount"] == 0)
        #expect(memory["systemAgain"]?["childCount"] ?? 0 == 0)
        #expect(h.failure == nil)
        result["pages"] = count
        result["memoryKiB"] = memory
        result["timesMs"] = times
        let record = try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
        print("OG_PERF " + String(decoding: record, as: UTF8.self))
    }
}
