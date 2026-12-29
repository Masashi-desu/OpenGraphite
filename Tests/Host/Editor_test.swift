import AppKit
import Testing
import WebKit
@testable import OpenGraphite

/// 論理名（日本語）: 製品の操作試験
/// 概要: 同梱の設計原稿を開く操作から、保存、ビルド、再編集までの契約を検証します。
@MainActor
@Suite("OpenGraphite の操作画面", .serialized)
struct EditorTests {
    /// 論理名（日本語）: エンジン選択部品の再設計
    /// 処理概要: 操作画面を自身のキャンバスで編集して確認用画面に反映し、取り消しを検証します。
    @Test("ヘルプのデザイン原稿を開き、Inspector で間隔を変更して製品画面を再構築できる")
    func design() async throws {
        // コンディション：新しい利用者領域と同梱の操作画面を用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let relative = "Examples/0.1.0/AppUI/public/_components/engine-picker.css"
        let css = h.root.appendingPathComponent(relative)
        let bundled = h.resources.appendingPathComponent("Examples/AppUI/public/_components/engine-picker.css")
        let source = try Data(contentsOf: bundled)
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        #expect(h.canvas == nil)
        try await h.snapshot("welcome", h.panel)
        h.editor.panel.event("command", "design")
        try await h.wait("!get('editor').hidden && find('[data-node]')", in: h.panel)
        try await h.wait("find('.sheet.active[data-engine=system] iframe')", in: h.canvas)
        try await h.snapshot("editor", h.panel)
        try await h.snapshot("inner-welcome", h.canvas)
        let original = try Data(contentsOf: css)
        #expect(source == original)
        // 検証内容：部品を選択し、実際の入力欄で余白を4pxから8pxに変更する（When）
        try await h.js("find('[data-node=uipreviewengine]').click()")
        let master = "find('[data-master=og-engine-picker]')"
        try await h.wait(master, in: h.panel)
        try await h.js("\(master).click()")
        let row = "find('[data-node=uienginepicker][aria-selected=true]')"
        try await h.wait(row, in: h.panel)
        try await h.wait("find('.sheet.active[data-engine=system] iframe')?.src.endsWith('engine-picker.html')", in: h.canvas)
        let field = "find('input[data-property=gap]')"
        try await h.wait("\(field)?.value === '4px' && find('[data-dimensions]')", in: h.panel)
        try await h.snapshot("picker-original", h.canvas)
        try await h.snapshot("picker-inspector", h.panel)
        try await h.snapshotEditor("editor-before")
        h.editor.panel.event("command", "check")
        let gap = "getComputedStyle(get('engine-picker')).gap"
        try await h.wait("document.body.dataset.ready && \(gap) === '4px'", in: h.check)
        try await h.js("set(\(field), '8px')")
        try await h.wait("!get('undo').disabled && \(field)?.value === '8px'", in: h.panel)
        try await h.wait("document.body.dataset.ready && \(gap) === '8px'", in: h.check)
        try await h.wait("find('.sheet.active[data-engine=system] iframe') && find('.outline')", in: h.canvas)
        try await h.snapshot("picker-edited", h.canvas)
        try await h.snapshotEditor("editor-edited")
        try await h.snapshot("design-rebuilt", h.check)
        // 期待値：確認画面だけが更新され、Undo で元の CSS に戻る（Then）
        #expect(try Data(contentsOf: css) != original)
        #expect(try Data(contentsOf: bundled) == source)
        #expect(try await h.js(gap) == "4px")
        let check = try #require(h.check)
        #expect(try await h.js("typeof window.OGHost", in: check) == "undefined")
        try await h.js("click('settings'),set(get('language'),'en'),set(get('theme'),'dark'),click('back')", in: check)
        #expect(try await h.js("get('engine-label').textContent", in: check) == "System")
        #expect(try await h.js("document.documentElement.lang", in: check) == "en")
        #expect(try await h.js("document.documentElement.lang") == "ja")
        let canvasTone = "getComputedStyle(document.documentElement).getPropertyValue('--canvas').trim()"
        #expect(try await h.js(canvasTone, in: check) == "#121417")
        try await h.js("set(get('theme'),'light')", in: check)
        #expect(try await h.js(canvasTone, in: check) == "#e7eaef")
        try await h.js("click('engine-picker'), click('chromium')", in: check)
        #expect(try await h.js("get('engine-label').textContent", in: check) == "Chromium")
        #expect(try await h.js("get('engine-label').textContent") == "システム")
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        try await h.wait("document.body.dataset.ready && \(gap) === '4px'", in: h.check)
        #expect(try Data(contentsOf: css) == original)
        try await h.js("click('redo')")
        try await h.wait("document.body.dataset.ready && \(gap) === '8px'", in: h.check)
        try await h.js("click('home')")
        try await h.wait("!get('welcome').hidden", in: h.panel)
        try await h.js("click('design')")
        try await h.wait("!get('editor').hidden && get('undo').disabled", in: h.panel)
        #expect(try Data(contentsOf: css) != original)
        #expect(try Data(contentsOf: bundled) == source)
        #expect(h.failure == nil)
    }
}

extension EditorTests {
    /// 論理名（日本語）: 検証用エンジンへの切替
    /// 処理概要: Inspector と選択枠を維持しながら独立した実ブラウザを順番に起動します。
    @Test("System、WebKit、Chromium の切替とアプリの再編集",
          .enabled(if: ProcessInfo.processInfo.environment["OG_TEST_PREVIEW"] != nil))
    func previewEngines() async throws {
        // コンディション：導入済みのパックを専用の利用者領域に複製して部品を開く（Given）
        let packs = try #require(ProcessInfo.processInfo.environment["OG_TEST_PREVIEW"])
        let h = try EditorHarness(engines: URL(fileURLWithPath: packs))
        defer { h.close() }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        try await h.js("click('design')")
        try await h.wait("!get('editor').hidden && find('[data-node]')", in: h.panel)
        try await h.js("click('components')")
        let design = h.root.appendingPathComponent("Examples/0.1.0/AppUI/")
        let sources = ["OpenGraphiteUI.ogp", "public/_components/engine-picker.html", "public/_components/engine-picker.css"]
        let original = try sources.map { try Data(contentsOf: design.appendingPathComponent($0)) }
        let item = "find('[data-node=uienginepicker]')"
        try await h.wait(item, in: h.panel)
        try await h.js("\(item).click()")
        try await h.wait("find('[data-dimensions]')", in: h.panel)
        try await h.wait("find('.sheet.active[data-engine=system] iframe') && find('.outline')", in: h.canvas)
        let canvas = try #require(h.canvas)
        let transform = try await h.js("get('world').style.transform", in: canvas)
        var measured = [String: String]()
        // 検証内容：同じ部品を各エンジンで表示し、再訪と Focus を試す（When）
        for name in ["webkit", "chromium", "webkit", "system"] {
            let start = ContinuousClock.now
            let reset = try await h.js("click('engine-picker'), click('\(name)'), !find('[data-dimensions]')")
            #expect(reset == "true", "切替前の寸法が残らないこと")
            let content = name == "system" ? "iframe" : "img"
            let expression = "find('.sheet.active[data-engine=\(name)] \(content)')"
            try await h.wait(expression + (name == "system" ? "" : "?.naturalWidth > 0"), in: h.canvas, seconds: 42)
            try await h.wait("get('\(name)').getAttribute('aria-checked') === 'true' && find('[data-dimensions]')", in: h.panel)
            try await h.wait("find('.outline')", in: h.canvas)
            let dimensions = try await h.js("find('[data-dimensions]').textContent")
            let title = try await h.js("get('engine-picker').title")
            print("OG-SWITCH", name, title, dimensions, start.duration(to: .now))
            if let previous = measured[name] { #expect(previous == dimensions) }
            measured[name] = dimensions
            #expect(try await h.js("get('world').style.transform", in: canvas) == transform)
            #expect(try await h.js("\(item).getAttribute('aria-selected')") == "true")
            #expect(try await h.js("get('undo').disabled && get('redo').disabled") == "true")
            try await h.snapshot("component-\(name)", h.canvas)
            try await h.snapshotEditor("editor-\(name)")
        }
        // 期待値：両パックの実測を取得し、編集操作を行うまで正本にも履歴にも変更はない（Then）
        #expect(measured.keys.count == 3)
        let after = try sources.map { try Data(contentsOf: design.appendingPathComponent($0)) }
        #expect(after == original)
        try await h.js("click('focus')")
        try await h.wait("document.querySelectorAll('.sheet:not([hidden])').length === 1", in: h.canvas)
        try await h.js("click('engine-picker'), click('chromium')")
        try await h.wait("find('.sheet.active[data-engine=chromium] img')?.naturalWidth > 0 && find('.outline')", in: h.canvas, seconds: 42)
        try await h.snapshot("focus-chromium", h.canvas)
        try await h.snapshotEditor("editor-focus")
        try await h.js("set(find('[data-property=gap]'), '9px')")
        try await h.wait("!get('undo').disabled && find('[data-dimensions]') && find('[data-property=gap]').value === '9px'", in: h.panel)
        #expect(try await h.js("find('[data-dimensions]').textContent") != measured["chromium"])
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && find('[data-dimensions]')", in: h.panel)
        try await h.js("click('engine-picker'), click('system')")
        try await h.wait("find('.sheet.active[data-engine=system] iframe')", in: h.canvas)
        #expect(try sources.map { try Data(contentsOf: design.appendingPathComponent($0)) } == original)
        #expect(h.failure == nil)
    }
}


extension EditorTests {
    /// 論理名（日本語）: 一時参照からの入力試験
    /// 処理概要: ブラウザが補う要素や同じ要素の繰り返しがある場合も、指したセルだけを編集します。
    @Test("通常の HTML の表で二つ目のセルを直接編集して Undo できる")
    func authoredHTML() async throws {
        // コンディション：html、body、tbody の省略と絵文字、結合文字、改行を含むページを用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let source = "<!doctype html>\r\n<table><tr><td>青🟦</td><td>に\u{3099}ほん</td></tr></table>\r\n"
        let css = "body{margin:0} table{border-spacing:0} td{width:145px;height:56px;padding:0}"
        let folder = try await h.fixture(source, css: css)
        let file = folder.appendingPathComponent("public/page0.html")
        let original = try Data(contentsOf: file)
        // 検証内容：二つ目のセルをダブルクリックし、日本語変換中と確定後の Enter を送る（When）
        try await h.pointer(198, 32, repeatCount: 2)
        try await h.wait("find('.direct')?.value === 'に\\u3099ほん'", in: h.canvas)
        try await h.js("""
            (find('.direct').value = '新しい🍃 & <文>', find('.direct').dispatchEvent(
            new KeyboardEvent('keydown', {key:'Enter',isComposing:true,bubbles:true})))
            """, in: h.canvas)
        #expect(try await h.js("!!find('.direct')", in: h.canvas) == "true")
        #expect(try Data(contentsOf: file) == original)
        try await h.js("find('.direct').dispatchEvent(new KeyboardEvent('keydown', {key:'Enter',bubbles:true}))", in: h.canvas)
        try await h.wait("!get('undo').disabled && find('[data-text]')?.value === '新しい🍃 & <文>'", in: h.panel)
        // 期待値：対象セルの本文だけをエスケープして保存し、Undo 時にはバイト単位で元通りになる（Then）
        let expected = source.replacingOccurrences(of: "に\u{3099}ほん", with: "新しい🍃 &amp; &lt;文&gt;")
        #expect(try Data(contentsOf: file) == Data(expected.utf8))
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.css")) == Data(css.utf8))
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: file) == original)
    }
}

extension EditorTests {
    /// 論理名（日本語）: ページ内スクロールの維持
    /// 処理概要: 内側のスクロールと Flow の接続先が入れ替わり後にも一致するかを実測します。
    @Test("ページ上のホイール、Flow、ページ全体の Focus と倍率を両立する")
    func scrollingAndFlow() async throws {
        // コンディション：小さなスクロール領域と、相対リンクで接続した３ページを用意する（Given）
        let packs = ProcessInfo.processInfo.environment["OG_TEST_PREVIEW"]
        let h = try EditorHarness(engines: packs.map { URL(fileURLWithPath: $0) })
        defer { h.close() }
        let html = """
            <!doctype html><html lang="ja"><head><meta charset="utf-8"></head><body>
            <section data-og-internal-id="scrollbox"><div><a data-og-internal-id="anchor" href="./page1.html#start">次へ</a></div></section>
            </body></html>
            """
        let css = """
            body {margin:0} section {width:300px;height:210px;overflow:auto}
            div {height:900px;padding-top:120px} a {display:block;width:120px;height:40px}
            """
        let folder = try await h.fixture(html, css: css, extra: ["<a id=start href='page2.html'>最後へ</a>", "<p>最後</p>"])
        let original = try Data(contentsOf: folder.appendingPathComponent("動作確認.ogp"))
        try await h.js("click('focus')")
        try await h.wait("document.querySelectorAll('.sheet:not([hidden])').length === 1", in: h.canvas)
        try await h.js("click('focus'),click('flow'),find('[data-node=anchor]').click()")
        try await h.wait("get('flow').dataset.links === '2' && find('.outline')", in: h.canvas)
        let pose = "get('world').style.transform"
        let originalPose = try await h.js(pose, in: h.canvas)
        let y = """
            Math.round((find('.outline').getBoundingClientRect().top - find('.sheet.active').getBoundingClientRect().top)
            * 480 / find('.sheet.active').getBoundingClientRect().width)
            """
        #expect(try await h.js(y, in: h.canvas) == "120")
        // 検証内容：ポインター下の overflow をスクロールし、利用できるエンジンへ順番に切り替える（When）
        try await h.js("""
            (() => {
              const page = find('.sheet.active .sheet-body'), r = page.getBoundingClientRect();
              page.dispatchEvent(new WheelEvent('wheel', {bubbles:true,cancelable:true,
                clientX:r.x + r.width/5, clientY:r.y + r.height/4, deltaY:80*r.width/480}));
            })()
            """, in: h.canvas)
        try await h.wait("find('.outline') && Math.abs((\(y)) - 40) <= 1", in: h.canvas)
        for engine in packs == nil ? [] : ["webkit", "chromium", "system"] {
            try await h.js("click('engine-picker'), click('\(engine)')")
            try await h.wait("""
                find('.sheet.active[data-engine=\(engine)]') && get('flow').dataset.links === '2' &&
                find('.outline') && Math.abs((\(y)) - 40) <= 1
                """, in: h.canvas, seconds: 45)
            #expect(try await h.js(pose, in: h.canvas) == originalPose)
            try await h.snapshot("flow-\(engine)", h.canvas)
        }
        // 期待値：キャンバスとソースは動かず、外側のホイール操作ではページを保持したまま移動する（Then）
        #expect(try await h.js(pose, in: h.canvas) == originalPose)
        #expect(try await h.js("get('undo').disabled && get('redo').disabled") == "true")
        #expect(try Data(contentsOf: folder.appendingPathComponent("動作確認.ogp")) == original)
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.html")) == Data(html.utf8))
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.css")) == Data(css.utf8))
        try await h.js("get('space').dispatchEvent(new WheelEvent('wheel',{bubbles:true,deltaY:50}))", in: h.canvas)
        try await h.wait("\(pose) !== '\(originalPose)'", in: h.canvas)
        #expect(try await h.js(y, in: h.canvas) == "40")
    }
}

extension EditorTests {
    /// 論理名（日本語）: コレクションの要素をチャプターで編集する試験
    /// 処理概要: 参照配置と参照元への宣言変更が別の操作として保存されることを確認します。
    @Test("Pages から部品を参照し、参照元の CSS と配置を順に取り消せる")
    func componentReference() async throws {
        // コンディション：アプリの編集用コピーを開き、部品マスターの安定した参照を指定する（Given）
        let packs = ProcessInfo.processInfo.environment["OG_TEST_PREVIEW"]
        let h = try EditorHarness(engines: packs.map { URL(fileURLWithPath: $0) })
        defer { h.close() }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        try await h.js("click('design')")
        let command = "[...get('properties').querySelectorAll('button')].find(b => b.textContent.includes('参照 ID から'))"
        try await h.wait(command, in: h.panel)
        let design = h.root.appendingPathComponent("Examples/0.1.0/AppUI")
        let css = design.appendingPathComponent("public/_components/engine-picker.css")
        let project = design.appendingPathComponent("OpenGraphiteUI.ogp")
        let before = try Data(contentsOf: project)
        let original = try Data(contentsOf: css)
        try await h.js("\(command).click()")
        let reference = "ogref:component-node:components:2cbgbvp1lkb47:uienginepicker"
        try await h.wait("find('input[name=reference]')", in: h.panel)
        try await h.js("find('input[name=reference]').value='\(reference)',get('sheet-contents').requestSubmit()")
        let field = "find('input[data-property=gap]')"
        try await h.wait("\(field)?.value === '4px' && !get('undo').disabled", in: h.panel)
        try await h.wait("find('.sheet.active[data-engine=system] iframe') && find('.outline')", in: h.canvas)
        let placed = try Data(contentsOf: project)
        #expect(placed != before)
        #expect(try Data(contentsOf: css) == original)
        // 検証内容：配置した参照の選択を維持してエンジンを切り替え、スタイルを変更する（When）
        for key in packs == nil ? [] : ["webkit", "chromium"] {
            try await h.js("click('engine-picker'), click('\(key)')")
            try await h.wait("find('.sheet.active[data-engine=\(key)] img')?.naturalWidth > 0 && find('.outline')", in: h.canvas, seconds: 42)
            try await h.snapshot("reference-\(key)", h.canvas)
            #expect(try Data(contentsOf: project) == placed)
        }
        let stamp = try await h.js("find('.sheet.active[data-revision]').dataset.revision", in: h.canvas)
        try await h.js("set(\(field),'11px')")
        // 保存と iframe の再計測は別に完了する。計測中は revision が一旦消える。
        try await h.wait("get('timeline').querySelectorAll('time').length === 2 && \(field)?.value === '11px'", in: h.panel)
        try await h.wait("""
            find('.sheet.active[data-revision]:not([data-revision="\(stamp)"])') && find('.outline')
            """, in: h.canvas, seconds: 42)
        try await h.wait("\(field)?.value === '11px' && find('[data-dimensions]')", in: h.panel)
        #expect(try Data(contentsOf: css) != original)
        #expect(try Data(contentsOf: project) == placed)
        // 期待値：１回目で CSS、２回目で配置のバイト列が戻る（Then）
        try await h.js("click('undo')")
        try await h.wait("\(field)?.value === '4px' && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: css) == original)
        #expect(try Data(contentsOf: project) == placed)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: project) == before)
        try await h.wait("find('[data-node=uiworkspace]')", in: h.panel)
    }
}

extension EditorTests {
    /// 論理名（日本語）: キャンバスの枠と複数選択
    /// 処理概要: CSS 座標と画面座標の変換、比例拡縮、Undo、ページ境界を検査します。
    @Test("複数レイヤーの拡縮とページ左上のリサイズは別の履歴になる")
    func resizeLayers() async throws {
        // コンディション：絶対配置した二つの要素と独立したスタイル宣言を用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let html = """
            <!doctype html><html><head><link rel="stylesheet" href="page0.css"></head><body><main>
            <div id="first" data-og-internal-id="first">赤</div><div id="second" data-og-internal-id="second">緑</div>
            </main></body></html>
            """
        let css = """
            body { margin:0 } main { position:relative; height:320px }
            #first { position:absolute; left:20px; top:30px; width:60px; height:40px; background:#fca; }
            #second { position:absolute; left:160px; top:70px; width:60px; height:40px; background:#acb; }
            """
        let folder = try await h.fixture(html, css: css)
        let project = folder.appendingPathComponent("動作確認.ogp")
        let initial = try Data(contentsOf: project)
        let file = folder.appendingPathComponent("public/page0.css")
        try await h.js("find('[data-node=first]').click()")
        try await h.wait("find('[data-dimensions]')", in: h.panel)
        try await h.js("find('[data-node=second]').dispatchEvent(new MouseEvent('click', {bubbles:true, metaKey:true}))")
        let edge = ".combined [data-edge=se]"
        try await h.wait("find('\(edge)')", in: h.canvas)
        // 検証内容：選択全体を右下へドラッグして1.5倍にし、続けてページ左上の辺を動かす（When）
        try await h.pointer(220, 110, dx: 100, dy: 40, on: edge)
        try await h.wait("!get('undo').disabled && find('[data-property=width]')?.value === '90px'", in: h.panel)
        let edited = try String(contentsOf: file, encoding: .utf8)
        #expect(edited.contains("left:230px") && edited.contains("top:90px"))
        #expect(try Data(contentsOf: project) == initial)
        try await h.wait("find('.combined')?.style.width === '300px'", in: h.canvas)
        try await h.snapshot("multi-resize", h.canvas)
        try await h.pointer(0, 0, dx: -32, dy: -22, on: ".sheet.active .sheet-handle[data-edge=nw]")
        try await h.wait("find('.sheet.active').style.width === '512px' && find('.sheet.active').style.left === '-32px'", in: h.canvas)
        try await h.wait("find('.sheet.active[data-engine=system] iframe')?.style.width === '512px'", in: h.canvas)
        // 期待値：ページの寸法と CSS を別々に取り消し、元の HTML を保つ（Then）
        #expect(try Data(contentsOf: project) != initial)
        try await h.js("click('undo')")
        try await h.wait("find('.sheet.active').style.width === '480px'", in: h.canvas)
        #expect(try Data(contentsOf: project) == initial)
        #expect(try String(contentsOf: file, encoding: .utf8) == edited)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled", in: h.panel)
        #expect(try Data(contentsOf: file) == Data(css.utf8))
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.html")) == Data(html.utf8))
    }
}

extension EditorTests {
    /// 論理名（日本語）: 重なり部分のクリック判定
    /// 処理概要: 設定や履歴がキャンバスを隠し切らず、ダイアログの内側だけ操作画面に届くことを検査します。
    @Test("ダイアログの開閉はキャンバスを再起動せず、表示領域と入力領域を同時に切り抜く")
    func popupHitTesting() async throws {
        // コンディション：読み込み済みカードのフレームを覚える（Given）
        let h = try EditorHarness()
        defer { h.close() }
        try await h.fixture("<main><p>テスト</p></main>")
        let canvas = try #require(h.canvas)
        let area = try #require(canvas.superview)
        let host = try #require(area.superview)
        let original = try await h.js("find('iframe').src", in: canvas)
        let center = CGPoint(x: host.bounds.midX, y: host.bounds.midY)
        #expect(area.hitTest(center) != nil)
        // 検証内容：履歴を表示して閉じ、次に要素追加のモーダルを表示する（When）
        try await h.js("click('toggle-history')")
        try await h.wait("!get('shield').hidden && get('space').inert", in: canvas)
        #expect(!area.isHidden)
        try await h.js("click('toggle-history'),click('insert-element')")
        try await h.wait("!get('shield').hidden && get('shield').classList.contains('modal')", in: canvas)
        try await h.wait("!get('overlay').hidden && !!get('sheet-contents').firstElementChild", in: h.panel)
        // 期待値：ダイアログの内側だけ下の操作画面に届き、閉じると同じフレームで再開する（Then）
        #expect(!area.isHidden)
        #expect(area.layer?.mask != nil)
        #expect(area.hitTest(center) == nil)
        #expect(area.hitTest(CGPoint(x: area.frame.midX, y: area.frame.minY + 20)) != nil)
        try await h.js("get('shield').dispatchEvent(new PointerEvent('pointerdown'))", in: canvas)
        try await h.wait("get('overlay').hidden", in: h.panel)
        try await h.wait("get('shield').hidden && !get('space').inert", in: canvas)
        #expect(area.layer?.mask == nil)
        #expect(area.hitTest(center) != nil)
        #expect(try await h.js("find('iframe').src", in: canvas) == original)
        #expect(try await h.js("get('undo').disabled") == "true")
    }
}

extension EditorTests {
    /// 論理名（日本語）: 部品の見本からマスターを編集する
    /// 処理概要: 展開中の見本をクリックし、共有する文字サイズの変更と取り消しを確認します。
    @Test("部品教材の見本から編集するとマスターの CSS だけが変わる")
    func lessonPlacements() async throws {
        // コンディション：教材コピーの Components から状態別の配置を開く（Given）
        let h = try EditorHarness()
        defer { h.close() }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        try await h.js("click('sample')")
        try await h.wait("!get('editor').hidden && find('[data-node]')", in: h.panel)
        try await h.js("click('components')")
        try await h.wait("get('group').querySelector('option[value=tutorialcomponents01]')", in: h.panel)
        try await h.js("set(get('group'),'tutorialcomponents01')")
        try await h.wait("find('[data-card=tutcompstates01]')", in: h.panel)
        try await h.js("find('[data-card=tutcompstates01]').click()")
        try await h.wait("find('[data-node=tutcmpstatitle]')", in: h.panel)
        try await h.wait("find('.sheet.active[data-instance=tutcompstates01][data-revision] iframe')", in: h.canvas)
        let base = h.root.appendingPathComponent("Examples/0.1.0/Sample")
        let files = ["SampleProject/OpenGraphiteSample.ogp", "public/_components/tutorial-components-states.html",
                     "public/_components/tutorial-components-states.css"].map { base.appendingPathComponent($0) }
        let originals = try files.map { try Data(contentsOf: $0) }
        // 検証内容：展開した見本の「プロパティ」を選び、文字を大きくする（When）
        try await h.pointer(145, 614)
        let size = "find('input[data-property=font-size]')"
        try await h.wait("\(size)?.value === '18px' && !\(size).readOnly", in: h.panel)
        try await h.js("set(\(size),'25px')")
        try await h.wait("!get('undo').disabled && \(size)?.value === '25px'", in: h.panel)
        try await h.wait("find('.sheet.active[data-revision]') && find('.outline')", in: h.canvas)
        try await h.snapshotEditor("tutorial-placements")
        // 期待値：部品の宣言が一か所だけ変わり、配置と HTML は不変、取り消すと全体が戻る（Then）
        let changed = try files.map { try Data(contentsOf: $0) }
        let expected = String(decoding: originals[2], as: UTF8.self)
            .replacingOccurrences(of: "font-size: 18px", with: "font-size: 25px")
        #expect(changed == [originals[0], originals[1], Data(expected.utf8)])
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && \(size)?.value === '18px'", in: h.panel)
        let restored = try files.map { try Data(contentsOf: $0) }
        #expect(restored == originals)
    }

    /// 論理名（日本語）: サンプル教材で動きと画像を編集する
    /// 処理概要: 共通 Inspector がラッパーの内側とアニメーションの宣言を正しく編集するか検証します。
    @Test("画像、SVG、アニメーションの教材を Inspector で編集できる")
    func lessonStyles() async throws {
        // コンディション：配布版のサンプルから Tutorials を選ぶ（Given）
        let h = try EditorHarness()
        defer { h.close() }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        try await h.js("click('sample')")
        try await h.wait("get('group').querySelector('option[value=tutorialpages01]')", in: h.panel)
        try await h.js("set(get('group'),'tutorialpages01')")
        try await h.wait("find('[data-card=tutpagemediaico]')", in: h.panel)
        let folder = h.root.appendingPathComponent("Examples/0.1.0/Sample/public")
        let media = folder.appendingPathComponent("tutorial-media-icons.css")
        let motion = folder.appendingPathComponent("tutorial-motion.css")
        let originals = try [media, motion].map { try Data(contentsOf: $0) }
        // 検証内容：子の img と SVG に適用された宣言を変更し、続けて再生時間を編集する（When）
        try await h.js("find('[data-card=tutpagemediaico]').click()")
        for (id, property, tag, before, new) in [
            ("tutmedpreview5", "object-fit", "img", "cover", "contain"),
            ("tutmedicomove5", "stroke-width", "svg", "1.7", "1.5")
        ] {
            try await h.wait("find('[data-node=\(id)]')", in: h.panel)
            try await h.js("find('[data-node=\(id)]').click()")
            let input = "find('input[data-property=\(property)][data-rendered=\(tag)]')"
            try await h.wait("\(input)?.value === '\(before)' && !\(input).readOnly", in: h.panel)
            try await h.snapshotEditor("tutorial-\(tag)")
            try await h.js("set(\(input),'\(new)')")
            try await h.wait("!get('undo').disabled && \(input)?.value === '\(new)' && get('timeline').textContent.includes('\(property)')", in: h.panel)
            var expected = String(decoding: originals[0], as: UTF8.self)
            let range = try #require(expected.range(of: "\(property): \(before);", options: .backwards))
            expected.replaceSubrange(range, with: "\(property): \(new);")
            #expect(try String(contentsOf: media, encoding: .utf8) == expected)
            try await h.js("click('undo')")
            try await h.wait("get('undo').disabled && \(input)?.value === '\(before)'", in: h.panel)
        }
        try await h.js("find('[data-card=tutpagemotion01]').click()")
        try await h.wait("find('[data-node=tutmotobject06]')", in: h.panel)
        try await h.js("find('[data-node=tutmotobject06]').click()")
        let duration = "find('[data-property=animation-duration]')"
        try await h.wait("\(duration)?.value === '2.4s' && !\(duration).readOnly", in: h.panel)
        #expect(try await h.js("find('[data-property=display]').readOnly") == "true")
        try await h.js("set(\(duration),'3s')")
        try await h.wait("!get('undo').disabled && \(duration)?.value === '3s'", in: h.panel)
        // 期待値：元のキーフレームを保ったまま duration だけ変わり、Undo でファイル全体が戻る（Then）
        let changed = try String(contentsOf: motion, encoding: .utf8)
        #expect(changed.contains("animation-duration: 3s;"))
        #expect(changed.contains("animation: tutorial-slide 2.4s ease-in-out infinite alternate;"))
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && \(duration)?.value === '2.4s'", in: h.panel)
        let after = try [media, motion].map { try Data(contentsOf: $0) }
        #expect(originals == after)
    }
}


extension EditorTests {
    /// 論理名（日本語）: 注釈とガイドの編集履歴
    /// 処理概要: 手書きの線と消しゴム、付箋の日本語入力、ガイドを実際のキャンバス上で操作します。
    @Test("付箋、手書き、部分消去、ガイドを別々に取り消して原稿を保つ")
    func annotations() async throws {
        // コンディション：同じキャンバスに付箋と手書きが置けるプロジェクトを開く（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let html = "<p id='hello'>編集しないテキスト</p>"
        let folder = try await h.fixture(html)
        let project = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: project)
        try await h.js("click('tool-note')")
        try await h.wait("get('space').dataset.tool === 'note'", in: h.canvas)
        try await h.pointer(50, 28)
        try await h.wait("find('.note-body')?.textContent === 'メモ'", in: h.canvas)
        try await h.wait("find('#properties button[title^=\"ogref:annotation:pages:testchapter:\"]')", in: h.panel)
        try await h.js("click('tool-pointer')")
        try await h.wait("get('space').dataset.tool === 'pointer'", in: h.canvas)
        // 検証内容：本文をダブルクリックで変更し、線を横断して消し、上定規からガイドを引く（When）
        try await h.pointer(80, 52, repeatCount: 2, on: ".note-body")
        try await h.wait("find('.direct')?.value === 'メモ'", in: h.canvas)
        try await h.js("set(find('.direct'),'確認\\n日本語の付箋 🎨')", in: h.canvas)
        try await h.wait("find('.note-body')?.textContent.endsWith('日本語の付箋 🎨')", in: h.canvas)
        try await h.js("click('tool-pen')")
        try await h.wait("get('space').dataset.tool === 'pen'", in: h.canvas)
        try await h.pointer(80, 245, dx: 240)
        try await h.wait("document.querySelectorAll('.ink line').length === 1", in: h.canvas)
        try await h.js("click('tool-eraser')")
        try await h.wait("get('space').dataset.tool === 'eraser'", in: h.canvas)
        try await h.pointer(220, 215, dy: 60)
        try await h.wait("document.querySelectorAll('.ink line').length === 2", in: h.canvas)
        try await h.js("click('tool-pointer'), get('toggle-ruler').getAttribute('aria-pressed') !== 'true' && click('toggle-ruler')")
        try await h.wait("get('space').dataset.tool === 'pointer' && !get('aids').hidden", in: h.canvas)
        try await h.js("""
            ['pointerdown','pointermove','pointerup'].forEach((name,i) => get('space').dispatchEvent(
                new PointerEvent(name,{pointerId:2,bubbles:true,clientX:134,clientY:i?160:4})))
            """, in: h.canvas)
        try await h.wait("find('#guides .guide.vertical.marked')", in: h.canvas)
        let saved = try Data(contentsOf: project)
        try await h.wait("get('timeline').querySelectorAll('.entry').length === 6 && get('timeline').querySelectorAll('time').length === 5", in: h.panel)
        // 期待値：5操作を取り消すと元のバイト列に戻り、やり直すと5操作後と一致する（Then）
        #expect(saved != original)
        try await h.js("click('undo')")
        try await h.wait("!find('#guides .guide')", in: h.canvas)
        try await h.js("click('undo')")
        try await h.wait("document.querySelectorAll('.ink line').length === 1", in: h.canvas)
        try await h.js("click('undo'),click('undo')")
        try await h.wait("!find('.ink') && find('.note-body')?.textContent === 'メモ'", in: h.canvas)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: project) == original)
        try await h.js("Array.from({length:5}, () => click('redo'))")
        // 連打はそのまま再現し、直列化される 5 件の保存が履歴の末尾に達してから描画を調べる。
        try await h.wait("""
            get('redo').disabled && get('timeline').querySelectorAll('.entry:not(.undone)').length === 6
            """, in: h.panel, seconds: 5 * 10)
        try await h.wait("find('#guides .guide.vertical.marked') && find('.note-body')?.textContent.endsWith('🎨')", in: h.canvas)
        #expect(try Data(contentsOf: project) == saved)
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.html")) == Data(html.utf8))
        #expect(try Data(contentsOf: folder.appendingPathComponent("public/page0.css")).isEmpty)
    }
}


extension EditorTests {
    /// 論理名（日本語）: フォーカスと参照カードの配置
    /// 処理概要: 対象要素を画面中央に保ち、元の表示に戻した後に右クリックした位置で配置を確かめます。
    @Test("Focus は対象だけを中央に表示し、参照カードはキャンバス座標を保存する")
    func focusAndReferencePosition() async throws {
        // コンディション：要素がページ全体より小さいページを2枚用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let folder = try await h.fixture("""
            <main data-og-internal-id="cardroot"><aside data-og-internal-id="aside">確認</aside><p>対象外</p></main>
            """, css: "body{margin:0} aside{margin:20px;width:110px;height:60px}", extra: ["<p>別ページ</p>"])
        let file = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: file)
        try await h.js("find('[data-node=aside]').click()")
        try await h.wait("find('.outline') && get('world').style.transform", in: h.canvas)
        let transform = "get('world').style.transform"
        let first = try await h.js(transform, in: h.canvas)
        // 検証内容：要素をフォーカスしてスクロールを試し、元に戻してページの左上より左に配置する（When）
        try await h.js("click('focus')")
        let centered = """
            (() => {
              const r = find('.outline')?.getBoundingClientRect();
              return r && Math.abs(r.x + r.width/2 - innerWidth/2)<1 && Math.abs(r.y + r.height/2 - innerHeight/2)<1;
            })()
            """
        try await h.wait("find('.sheet.focused.active')?.style.clipPath && \(centered)", in: h.canvas)
        try await h.js("get('space').dispatchEvent(new WheelEvent('wheel',{bubbles:true,deltaX:40,deltaY:250}))", in: h.canvas)
        try await h.pointer(0, 0, dx: -600, dy: -900, on: "#world")
        try await h.wait(centered, in: h.canvas)
        try await h.js("click('focus')")
        try await h.wait("!find('.sheet.active').style.clipPath && \(transform) === '\(first)'", in: h.canvas)
        #expect(try Data(contentsOf: file) == original)
        try await h.js("""
            (() => {
              const r = find('.sheet.active').getBoundingClientRect();
              get('space').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,
                clientX:r.x - 48 * r.width/480,clientY:r.y + 24 * r.width/480}));
            })()
            """, in: h.canvas)
        try await h.wait("find('input[name=reference]')", in: h.panel)
        try await h.js("""
            find('input[name=reference]').value='ogref:node:testchapter:identifier0:aside',
            get('sheet-contents').requestSubmit()
            """)
        // 期待値：保存座標と実際のカード位置が一致し、Undo でプロジェクトが復元される（Then）
        try await h.wait("find('.sheet.active')?.style.left === '-48px' && find('.sheet.active')?.style.top === '24px'", in: h.canvas)
        let data = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
        let chapter = try #require((data["chapters"] as? [[String: Any]])?.first)
        let placed = try #require((chapter["references"] as? [[String: Any]])?.first)
        try await h.wait("find('.sheet.active header span')?.textContent === '110 × 60'", in: h.canvas)
        #expect(try await h.js("find('.sheet.active').offsetWidth + ',' + find('.sheet.active').offsetHeight", in: h.canvas) == "110,60")
        #expect(placed["width"] as? Int == 320)
        #expect(placed["height"] as? Int == 180)
        #expect(placed["x"] as? Int == -48)
        #expect(placed["y"] as? Int == 24)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled", in: h.panel)
        #expect(try Data(contentsOf: file) == original)
    }
}


extension EditorTests {
    /// 論理名（日本語）: 端末とプロジェクトの書体一覧
    /// 処理概要: 外部取得を行わず、端末の候補と同梱済み CSS の選択、取り消しを検査します。
    @Test("書体選択で既存の定義を使い、設定の変更はプロジェクトに保存しない")
    func fontsAndPreferences() async throws {
        // コンディション：ローカルに書体定義のあるプロジェクトを用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let html = "<html><head></head><body><p id='test' data-og-internal-id='sample'>書体例</p></body></html>"
        let css = "#test{font-family:serif}"
        let folder = try await h.fixture(html, css: css)
        let project = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: project)
        let dir = folder.appendingPathComponent("public/assets/fonts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let definition = dir.appendingPathComponent("google-fonts.css")
        let source = Data("@font-face{ font-family: 'Inter'; src:local('Helvetica'); }".utf8)
        try source.write(to: definition)
        try await h.js("find('[data-node=sample]').click()")
        try await h.wait("find('[data-font-picker]')", in: h.panel)
        // 検証内容：OS 候補を取得し、既存の定義を選んで適用した後に取り消す（When）
        try await h.js("find('[data-font-picker]').click()")
        try await h.wait("find('.font-picker select[size]')?.length > 6", in: h.panel)
        try await h.js("""
            set(find('.font-picker select'),'web'),set(find('.font-picker input'),'Inter'),
            set(find('.font-picker select[size]'),'Inter'),get('sheet-contents').requestSubmit()
            """)
        try await h.wait("!get('undo').disabled && find('[data-property=font-family]')?.value.includes('Inter')", in: h.panel)
        let page = folder.appendingPathComponent("public/page0.html")
        let styles = folder.appendingPathComponent("public/page0.css")
        #expect(try String(contentsOf: page, encoding: .utf8).contains("assets/fonts/google-fonts.css"))
        #expect(try String(contentsOf: styles, encoding: .utf8).contains("Inter"))
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && find('[data-property=font-family]')?.value === 'serif'", in: h.panel)
        try await h.js("click('settings')")
        try await h.wait("!get('settings-page').hidden && !get('web-fonts').checked", in: h.panel)
        try await h.js("click('show-grid'), click('show-ruler'), click('show-guides'), click('back')")
        try await h.wait("!get('grid').hidden && get('aids').hidden", in: h.canvas)
        // 期待値：書体リンク、CSS、プロジェクトは元通り。既存定義を上書きしない（Then）
        #expect(try Data(contentsOf: page) == Data(html.utf8))
        #expect(try Data(contentsOf: styles) == Data(css.utf8))
        #expect(try Data(contentsOf: definition) == source)
        #expect(try Data(contentsOf: project) == original)
    }
}


extension EditorTests {
    /// 論理名（日本語）: 利用者が編集するデザインと製品の操作権限
    /// 処理概要: 同名の原稿内でスクリプトが実行されても、操作命令がホストに届かないことを検査します。
    @Test("同名のデザイン原稿を開いても内側の文書はホスト命令を送信できない")
    func unprivilegedPage() async throws {
        // コンディション：製品デザインと同名の利用者プロジェクトで通信を記録する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let markup = """
            <!doctype html><main id="indicator" data-og-id="sample" data-og-internal-id="inner"
            style="width:173px;height:70px;">編集用原稿</main>
            """
        let root = try await h.fixture(markup, projectName: "OpenGraphiteUI")
        let surface = try #require(h.editor.canvas)
        let original = surface.onMessage
        var received = [Int]()
        surface.onMessage = { id, payload in
            if id == 321 { received.append(id) }
            original?(id, payload)
        }
        let node = "find('[data-node=inner]')"
        try await h.js("\(node).click()")
        let label = "find('[data-dimensions]')?.textContent"
        try await h.wait("\(label) === '173 × 70 px'", in: h.panel)
        // 検証内容：外部変更で文書を更新し、内側からの通知と実行済みの寸法を調べる（When）
        let update = markup + """
            <script>
            const packet = {id:321,request:{op:"host.notify", data:{kind:"problem",message:"preview-test"}}};
            window.webkit?.messageHandlers?.openGraphite?.postMessage(JSON.stringify(packet));
            parent.postMessage(packet, "*");
            if (!window.OGHost && window !== parent) document.querySelector("main").style.width = "321px";
            </script>
            """
        let page = root.appendingPathComponent("public/page0.html")
        try Data(update.utf8).write(to: page, options: .atomic)
        h.editor.panel.event("command", "reload")
        try await h.wait("\(label) === '321 × 70 px'", in: h.panel)
        // 期待値：計測のみ反映され、権限の付与や別画面の起動、履歴の追加がない（Then）
        #expect(received.isEmpty)
        #expect(try await h.js("find('iframe').getAttribute('sandbox')", in: surface.view) == "allow-scripts")
        #expect(try await h.js("get('undo').disabled && !get('editor').hidden") == "true")
        #expect(try Data(contentsOf: page) == Data(update.utf8))
        #expect(h.failure == nil)
        #expect(h.check == nil)
    }
}

extension EditorTests {
    /// 論理名（日本語）: デザイン確認ウィンドウの復旧
    /// 処理概要: 静的展開後に起動に失敗した画面と、最後に正常に表示した画面を入れ替えないことを確認します。
    @Test("確認用スクリプトの破損時にも直前の画面を保ち、閉じると資源を解放する")
    func designStartupFailure() async throws {
        // コンディション：書き換えてもよい資源のコピーで通常の確認画面を開く（Given）
        let h = try EditorHarness(copyResources: true)
        defer { h.close() }
        try await h.wait("document.body.dataset.ready === 'true'", in: h.panel)
        try await h.js("click('design')")
        try await h.wait("!get('editor').hidden && find('[data-node]')", in: h.panel)
        h.editor.panel.event("command", "check")
        try await h.wait("document.body.dataset.ready === 'true'", in: h.check)
        let first = try #require(h.check)
        let url = try #require(first.url)
        // 検証内容：ビルドは通るが起動できない確認画面を続けて二つ作る（When）
        try Data("/* missing boot */".utf8).write(to: h.resources.appendingPathComponent("Client/check.js"))
        for _ in 0..<2 {
            h.editor.panel.event("command", "check")
            try await h.wait("get('status').textContent.includes('停止')", in: h.panel)
            h.editor.panel.event("command", "check")
            try await h.wait("get('status').textContent.includes('起動に失敗')", in: h.panel)
        }
        // 期待値：元の画面と資源が存続し、利用者が閉じたときだけ解放する（Then）
        #expect(h.check === first)
        #expect(h.files.fileExists(atPath: url.path))
        try await h.js("click('engine-picker'), click('webkit')", in: first)
        #expect(try await h.js("get('engine-label').textContent", in: first) == "WebKit")
        let preview = try #require(first.window)
        preview.close()
        #expect(h.check == nil)
        #expect(h.failure == nil)
        #expect(try await h.js("get('undo').disabled") == "true")
    }
}

extension EditorTests {
    /// 論理名（日本語）: 四辺別の値編集と原文の維持
    /// 処理概要: 生成済み入力部品で個別値を変え、他の宣言を残したまま取り消せることを検査します。
    @Test("二値の内側余白を項目別に編集でき、未変更時の原文と変数を保持する")
    func propertyParts() async throws {
        // コンディション：複合値、数式、変数を含む要素を選択する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let css = "#sample { display: flex; padding: 3px  8px; width: clamp(40px, 12vw, 90px); gap: var(--space, 4px); }\n"
        let folder = try await h.fixture("<div id='sample' data-og-internal-id='row'>設定</div>", css: css)
        let file = folder.appendingPathComponent("public/page0.css")
        try await h.js("find('[data-node=row]').click()")
        try await h.wait("find('[data-edit-value=padding]') && find('[data-edit-value=width]')", in: h.panel)
        #expect(try await h.js("!find('[data-edit-value=gap]')") == "true")
        #expect(try await h.js("!find('[data-sample]')") == "true")
        let action = "find('[data-edit-value=padding]')"
        let form = "get('sheet-contents')"
        try await h.js("\(action).click()")
        try await h.wait("\(form).querySelectorAll('input').length === 4", in: h.panel)
        // 検証内容：無変更の確定後に右側だけ値を変え、取り消す（When）
        try await h.js("\(form).requestSubmit()")
        try await h.wait("get('overlay').hidden", in: h.panel)
        #expect(try await h.js("get('undo').disabled") == "true")
        #expect(try String(contentsOf: file, encoding: .utf8) == css)
        try await h.js("\(action).click()")
        try await h.wait("!get('overlay').hidden", in: h.panel)
        try await h.snapshot("parts", h.panel)
        try await h.js("set(\(form).querySelectorAll('input')[1],'12px'), \(form).requestSubmit()")
        try await h.wait("!get('undo').disabled && find('[data-property=padding]')?.value === '3px 12px 3px 8px'", in: h.panel)
        let changed = try String(contentsOf: file, encoding: .utf8)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        // 期待値：影響範囲は一宣言に留まり、未変更の空白も含めて元に戻る（Then）
        #expect(changed == css.replacingOccurrences(of: "3px  8px", with: "3px 12px 3px 8px"))
        #expect(try String(contentsOf: file, encoding: .utf8) == css)
        #expect(h.failure == nil)
    }
}


extension EditorTests {
    /// 論理名（日本語）: 非表示中のガイドの保護
    /// 処理概要: ルーラーが見えていてもガイドを隠すとドラッグでは追加できないことを検査します。
    @Test("ガイドの表示設定を復元するまでルーラーから追加しない")
    func hiddenGuides() async throws {
        // コンディション：ガイドを消してルーラーとグリッドを表示する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let folder = try await h.fixture("<p>ガイドの操作</p>")
        let path = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: path)
        try await h.js("click('settings'),click('show-guides'),click('show-grid'),click('back')")
        try await h.wait("!get('aids').hidden && !get('grid').hidden", in: h.canvas)

        // 検証内容：左の定規から同じドラッグを、ガイドの非表示時と表示時に試す（When）
        let drag = """
            (() => {
              const send = (name, x) => get('space').dispatchEvent(
                new PointerEvent(name, {pointerId: 2, bubbles:true, clientX:x, clientY:125}));
              send('pointerdown', 4);
              send('pointermove', 150);
              const visible = !!find('.guide.horizontal');
              send('pointerup', 150);
              return visible;
            })()
            """
        let hidden = try await h.js(drag, in: h.canvas)
        try await h.js("click('settings'),click('show-guides'),click('show-grid'),click('back')")
        try await h.wait("!get('aids').hidden && get('grid').hidden", in: h.canvas)
        let before = try Data(contentsOf: path)
        let shown = try await h.js(drag, in: h.canvas)
        try await h.wait("find('#guides .guide.horizontal.marked')", in: h.canvas)

        // 期待値：表示時にだけ水平ガイドを作成し、一度の Undo で全体が元に戻る（Then）
        #expect(hidden == "false")
        #expect(shown == "true")
        #expect(original == before)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: path) == original)
    }
}

extension EditorTests {
    /// 論理名（日本語）: タブレット入力の配送と正本への保存
    /// 処理概要: Mac の入力処理から共通キャンバスへ合成した入力を渡し、重複、筆圧、キャンセルと消しゴムを確認します。
    @Test("キャンバス内で始まった一筆に同じ機器のサンプルだけを記録する")
    func tabletStroke() async throws {
        // コンディション：原稿を編集しないペン操作で、二つの機器のサンプルを用意する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let folder = try await h.fixture("<p>手書き</p>")
        let file = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: file)
        let writer = try #require(h.editor.window as? CanvasWindow)
        let tilt = NSPoint(x: 0.25, y: -0.75)
        let send: (String, Int, CGFloat, TimeInterval, Float) -> Bool = { phase, device, x, timestamp, pressure in
            writer.tabletSample(phase, device: device, point: NSPoint(x: x, y: 135), time: timestamp,
                                pressure: pressure, tilt: tilt)
        }
        #expect(!send("down", 7, 50, 0, 1))
        try await h.js("click('tool-pen')")
        try await h.wait("get('space').dataset.tool === 'pen'", in: h.canvas)

        // 検証内容：領域外からの接触、中断、重複、別の機器を含む入力を送る（When）
        #expect(!send("down", 7, -100, 1, 1))
        #expect(send("down", 7, 80, 2, 1))
        writer.cancelTablet()
        #expect(!send("up", 7, 100, 3, 0))
        #expect(send("down", 7, 80, 4, 0.25))
        #expect(send("move", 7, 180, 5, 0.75))
        #expect(send("move", 7, 180, 5, 0.95))
        #expect(send("move", 8, 125, 6, 1))
        #expect(send("up", 7, 225, 7, 0.5))
        try await h.wait("document.querySelectorAll('.ink line').length === 2", in: h.canvas)
        let data = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
        let chapter = try #require((data["chapters"] as? [[String: Any]])?.first)
        let marks = try #require(chapter["annotations"] as? [[String: Any]])
        let stroke = try #require((marks.first?["strokes"] as? [[String: Any]])?.first)
        let points = try #require(stroke["points"] as? [[String: Double]])

        // 期待値：一件三点だけを保存し、消しゴムへの切替では履歴を増やさない（Then）
        #expect(marks.count == 1)
        #expect(stroke["inputDevice"] as? String == "pen")
        #expect(points.compactMap { $0["pressure"] } == [0.25, 0.75, 0.5])
        #expect(points.allSatisfy { $0["tiltX"] == 0.25 && $0["tiltY"] == -0.75 })
        h.editor.canvas?.event("tablet", ["phase": "mode"])
        try await h.wait("get('space').dataset.tool === 'eraser'", in: h.canvas)
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: file) == original)
    }
}

extension EditorTests {
    /// 論理名（日本語）: 翻訳の作成と保存先
    /// 処理概要: 日本語の元原稿と英語の代替文を残したまま、選んだ翻訳ファイルだけが更新されることを検査します。
    @Test("言語別の JSON を作成して既存訳を編集し、二度の Undo で原稿だけに戻す")
    func translations() async throws {
        // コンディション：英語の代替文と翻訳キーを含み、言語ファイルのない文書を開く（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let html = """
            <!doctype html><html lang="eng"><head><link rel="stylesheet" href="page0.css"></head>
            <body><p data-og-internal-id="title" data-i18n-key="title" data-og-text-variant-eng="Draft">日本語</p></body></html>
            """
        let folder = try await h.fixture(html)
        let path = folder.appendingPathComponent("public")
        let eng = path.appendingPathComponent("locales/eng.json")
        let ja = path.appendingPathComponent("locales/ja.json")
        let page = path.appendingPathComponent("page0.html")
        let translation = "find('textarea[data-locale=eng]')"
        // 検証内容：推奨の翻訳設定を追加し、英語の欄だけを編集する（When）
        try await h.js("find('[data-translation-setup]').click()")
        try await h.wait("find('input[name=locales]')?.value === 'ja,eng'", in: h.panel)
        try await h.js("get('sheet-contents').requestSubmit()")
        try await h.wait("!get('undo').disabled", in: h.panel)
        try await h.js("find('[data-node=title]').click()")
        try await h.wait("\(translation)?.value === 'Draft' && find('textarea[data-locale=ja]')?.value === '日本語'", in: h.panel)
        let original = try [eng, ja, page].map { try Data(contentsOf: $0) }
        let project = folder.appendingPathComponent("動作確認.ogp")
        let placement = try Data(contentsOf: project)
        try await h.js("set(find('[data-language-preview]'), 'ja')")
        try await h.wait("find('[data-preview-language=ja]') && find('[data-dimensions]')", in: h.panel)
        try await h.js("set(find('[data-language-preview]'), 'eng')")
        try await h.wait("find('[data-preview-language=eng]') && find('[data-dimensions]')", in: h.panel)
        #expect(try Data(contentsOf: project) == placement)
        #expect(try Data(contentsOf: eng) == original[0])
        try await h.pointer(18, 24, repeatCount: 2)
        try await h.wait("find('.direct')?.value === 'Draft'", in: h.canvas)
        try await h.js("""
            (find('.direct').value = 'Brew & <coffee>', find('.direct').dispatchEvent(
            new KeyboardEvent('keydown', {key:'Enter',bubbles:true})))
            """, in: h.canvas)
        try await h.wait("\(translation)?.value === 'Brew &amp; &lt;coffee&gt;'", in: h.panel)
        #expect(try Data(contentsOf: page) == original[2])
        #expect(try Data(contentsOf: ja) == original[1])
        try await h.js("click('undo')")
        try await h.wait("\(translation)?.value === 'Draft'", in: h.panel)
        #expect(try Data(contentsOf: eng) == original[0])
        try await h.js("set(\(translation), 'Updated 🌏')")
        try await h.wait("get('redo').disabled && get('timeline').querySelectorAll('time').length === 2 && \(translation)?.value === 'Updated 🌏'", in: h.panel)
        // 期待値：英語ファイル以外は変わらず、変更を順に取り消すと初期状態になる（Then）
        #expect(try String(contentsOf: eng, encoding: .utf8).contains("Updated 🌏"))
        #expect(try Data(contentsOf: ja) == original[1])
        #expect(try Data(contentsOf: page) == original[2])
        try await h.js("click('undo')")
        try await h.wait("\(translation)?.value === 'Draft'", in: h.panel)
        #expect(try Data(contentsOf: eng) == original[0])
        try await h.js("click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: page) == Data(html.utf8))
        for file in [eng, ja, path.appendingPathComponent("i18n.js")] {
            #expect(!FileManager.default.fileExists(atPath: file.path))
        }
    }
}

extension EditorTests {
    /// 論理名（日本語）: 計算済みレイアウトの操作欄
    /// 処理概要: 変数で指定した Flex、縦書きの Grid、通常のブロックを切り替え、整列の方向と入力欄の有無を確認します。
    @Test("要素の書字方向、配置と表示方法に応じて整列・行・列を表示する")
    func layoutContext() async throws {
        // コンディション：通常の横書き、縦書き、静的配置の三つのレイヤーを開く（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let source = """
        <!doctype html><html><head><link rel="stylesheet" href="page0.css"></head><body>
        <div data-og-internal-id="column" class="column">A</div>
        <div data-og-internal-id="vertical" class="vertical">B</div>
        <p data-og-internal-id="plain" data-og-id="保存">プロジェクト</p>
        </body></html>
        """
        let css = """
        :root { --mode: flex; }
        .column { display: var(--mode); flex-direction: column; position: relative; }
        .vertical { writing-mode: vertical-rl; display: grid; }
        """
        let root = try await h.fixture(source, css: css)
        // 検証内容：要素を順に選び、ブラウザの計算値とともにコントロールの表示を調べる（When）
        let axis = "find('[data-property=justify-content]')?.getAttribute('aria-label')"
        let flex = "find('[data-property=flex-direction]').getClientRects().length"
        let grid = "find('[data-property=grid-template-rows]').getClientRects().length"
        let top = "find('[data-property=top]').getClientRects().length"
        try await h.js("find('[data-node=column]').click()")
        try await h.wait("find('[data-dimensions]') && \(axis) === '主軸 · 縦'", in: h.panel)
        #expect(try await h.js("Boolean(\(flex) && !\(grid) && \(top))") == "true")
        try await h.js("find('[data-node=vertical]').click()")
        try await h.wait("find('[data-dimensions]') && \(axis) === '列 · 縦'", in: h.panel)
        #expect(try await h.js("Boolean(!\(flex) && \(grid) && !\(top))") == "true")
        try await h.js("find('[data-node=plain]').click()")
        try await h.wait("find('[data-layout-context=flow]') && find('[data-dimensions]')", in: h.panel)
        // 期待値：通常のブロックに Flex や Grid の専用欄はなく、原稿も履歴も変化しない（Then）
        #expect(try await h.js("!\(flex) && !\(grid) && !\(top) && get('undo').disabled") == "true")
        try await h.js("click('settings'),set(get('language'),'en'),click('back')")
        try await h.wait("find('[data-property=width]')?.getAttribute('aria-label') === 'Width'", in: h.panel)
        #expect(try await h.js("get('selection-name').textContent") == "保存")
        #expect(try await h.js("find('[data-text]').value") == "プロジェクト")
        #expect(try await h.js("find('[data-layout-hint]').textContent") == "Choose Flex or Grid to set alignment.")
        #expect(try await h.js("get('undo').disabled") == "true")
        #expect(try Data(contentsOf: root.appendingPathComponent("public/page0.html")) == Data(source.utf8))
        #expect(try Data(contentsOf: root.appendingPathComponent("public/page0.css")) == Data(css.utf8))
    }
}


extension EditorTests {
    /// 論理名（日本語）: 配置を共有するページの生成と履歴
    /// 処理概要: 新しいページを二つの幅で登録し、改名、取り消し、やり直しで表示中の原稿と配置を照合します。
    @Test("ページの新規作成、別の幅での配置、改名を同一履歴で取り消せる")
    func pageCreation() async throws {
        // コンディション：元のカードにフォーカスした状態からページを追加する（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let folder = try await h.fixture("<main data-og-internal-id='origin'>最初</main>")
        let publicDir = folder.appendingPathComponent("public")
        let manifest = folder.appendingPathComponent("動作確認.ogp")
        let original = try Data(contentsOf: manifest)
        let form = "get('sheet-contents')"
        let submit = "\(form).requestSubmit()"
        let selected = "find('[data-card][aria-current=true]')"
        let sheet = "find('.sheet.active[data-engine=system]')"
        try await h.js("find('[data-node=origin]').click()")
        try await h.wait("find('.outline')", in: h.canvas)
        try await h.js("click('focus')")
        try await h.wait("find('.sheet.focused')", in: h.canvas)
        // 検証内容：Inspector を伴う操作画面から登録を増やし、元ファイルと同名 CSS の移動を試す（When）
        try await h.js("click('add-card')")
        try await h.wait("\(form).querySelector('button')", in: h.panel)
        try await h.js("\(form).querySelector('button').click()")
        try await h.wait("\(form).elements.namedItem('path')", in: h.panel)
        try await h.js("""
            set(\(form).elements.namedItem('path'), '見本.html'),
            set(\(form).elements.namedItem('title'), '色 & 形 🎨'),
            set(\(form).elements.namedItem('width'), '720'), \(submit)
            """)
        try await h.wait("\(selected)?.title.includes('見本.html') && !get('undo').disabled", in: h.panel)
        try await h.wait("\(sheet)?.querySelector('iframe')", in: h.canvas)
        #expect(try await h.js("!find('.sheet.focused')", in: h.canvas) == "true")
        let first = try await h.js("\(selected).dataset.card")
        #expect(try await h.js("\(sheet).dataset.instance", in: h.canvas) == first)
        let html = publicDir.appendingPathComponent("見本.html")
        let css = publicDir.appendingPathComponent("見本.css")
        let saved = try String(contentsOf: html, encoding: .utf8)
        #expect(saved.contains("色 &amp; 形 🎨"))
        try await h.js("click('add-card')")
        try await h.wait("\(form).querySelectorAll('button').length === 3", in: h.panel)
        try await h.js("\(form).querySelectorAll('button')[2].click()")
        try await h.wait("\(form).elements.namedItem('width')?.value === '390'", in: h.panel)
        try await h.js(submit)
        try await h.wait("\(selected)?.title.includes('390 × 844')", in: h.panel)
        let second = try await h.js("\(selected).dataset.card")
        #expect(first != second)
        try await h.wait("\(sheet)?.dataset.instance === '\(second)'", in: h.canvas)
        #expect(try String(contentsOf: html, encoding: .utf8) == saved)
        try await h.js("\(selected).dispatchEvent(new MouseEvent('contextmenu',{cancelable:true,bubbles:true}))")
        try await h.wait("\(form).querySelectorAll('button').length > 4", in: h.panel)
        try await h.js("\(form).querySelectorAll('button')[2].click()")
        try await h.wait("\(form).elements.namedItem('path')?.value === '見本.html'", in: h.panel)
        try await h.js("set(\(form).elements.namedItem('path'), '作品 🎨.html'), \(submit)")
        let renamed = "get('cards').querySelectorAll('[title^=\"作品 🎨.html\"]').length === 2"
        try await h.wait(renamed, in: h.panel)
        let output = publicDir.appendingPathComponent("作品 🎨.html")
        #expect(!h.files.fileExists(atPath: css.path))
        #expect(h.files.fileExists(atPath: output.deletingPathExtension().appendingPathExtension("css").path))
        let after = try Data(contentsOf: manifest)
        // 期待値：一括で取り消しても登録とファイルが一致し、再実行時には 2 配置とも同じ原稿を指す（Then）
        try await h.js("click('undo'),click('undo'),click('undo')")
        try await h.wait("get('undo').disabled && !get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: manifest) == original)
        for file in [output, html, css] { #expect(!h.files.fileExists(atPath: file.path)) }
        try await h.js("click('redo'),click('redo'),click('redo')")
        try await h.wait("\(renamed) && get('redo').disabled", in: h.panel)
        #expect(try Data(contentsOf: manifest) == after)
        #expect(try String(contentsOf: output, encoding: .utf8).contains("色 &amp; 形 🎨"))
        #expect(h.failure == nil)
    }
}

extension EditorTests {
    /// 論理名（日本語）: 標準描画での動画と範囲読み出し
    /// 処理概要: 動画を別位置へシークし、デコード後のイベントで変化した実測値を確認します。
    @Test("ローカル動画を読み込み、指定したフレームへ移動できる")
    func videoFrame() async throws {
        // コンディション：同一プロジェクト内に無音の試験映像を置く（Given）
        let h = try EditorHarness()
        defer { h.close() }
        let asset = try #require(Bundle(for: EditorHarness.self).url(forResource: "stripes", withExtension: "webm"))
        let page = """
            <video data-og-internal-id="clip" width="80" height="48" muted playsinline preload="auto" src="stripes.webm"
              onseeked="if(this.currentTime>=0.49) this.width=160" onerror="this.width=40"></video>
            <script>
              addEventListener("message", event => {
                if (event.data !== "seek-test-clip") return;
                const clip = document.querySelector("video");
                const seek = () => { clip.currentTime = 0.5; };
                if (clip.readyState >= 1) seek();
                else clip.addEventListener("loadedmetadata", seek, { once: true });
              });
            </script>
            """
        // 検証内容：選択枠の初回計測後に動画を指定位置に移動する（When）
        let project = try await h.fixture(page, assets: [asset])
        try await h.js("find('[data-node=clip]').click()")
        let dimensions = "find('.outline:not(.hover) em')?.textContent"
        try await h.wait("\(dimensions) === '80 × 48'", in: h.canvas)
        try await h.js("find('.sheet.active iframe').contentWindow.postMessage('seek-test-clip', '*')", in: h.canvas)
        try await h.wait("\(dimensions)?.startsWith('160 ×') || \(dimensions)?.startsWith('40 ×')", in: h.canvas)
        // 期待値：シーク完了時の幅になり、動画ファイル、原稿と履歴は変わらない（Then）
        #expect(try await h.js("\(dimensions)", in: h.canvas) == "160 × 48")
        #expect(try Data(contentsOf: project.appendingPathComponent("public/stripes.webm")) == Data(contentsOf: asset))
        #expect(try String(contentsOf: project.appendingPathComponent("public/page0.html"), encoding: .utf8) == page)
        #expect(try await h.js("get('undo').disabled") == "true")
    }
}
