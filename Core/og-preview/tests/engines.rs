#[path = "../../og-core/tests/common/mod.rs"]
mod common;
use base64::Engine as _;
use common::Fixture;
use og_core::{session::Session, text};
use og_preview::{Cancel, Catalog, Engine, Worker};
use serde_json::json;

#[test]
fn absent_packs_do_not_install_or_fall_back() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = Catalog::new(dir.path());
    for pack in catalog.list()["packs"].as_array().unwrap() {
        assert_eq!(pack["installed"], false);
        assert!(
            Worker::open(
                &catalog,
                Engine::parse(text(pack, "engine")).unwrap(),
                &Cancel::default()
            )
            .is_err()
        );
    }
    assert!(!dir.path().join("Preview").exists());
}

#[test]
#[ignore = "requires verified WebKit and Chromium packs"]
fn offline_render_uses_real_engines_and_the_same_source() {
    let catalog = Catalog::new(&og_storage::app_support());
    let cancel = Cancel::default();
    let fixture = Fixture::design();
    let mut session = Session::open(fixture.project());
    let before = session.state();
    for engine in [Engine::WebKit, Engine::Chromium] {
        let mut worker = Worker::open(&catalog, engine, &cancel).unwrap();
        let mut input = fixture
            .event(
                &mut session,
                "preview",
                json!({"card":"2cbgbvp1lkb47","width":720,"height":540}),
            )
            .unwrap();
        input["selection"] = json!(["uienginepicker"]);
        let result = worker.render(&input, &cancel).unwrap();
        let measurement = &result["measurement"];
        eprintln!(
            "{} • {} {} {} {}",
            result["actual"],
            measurement["revision"],
            measurement["selected"][0]["rect"],
            measurement["diagnostics"],
            result["diagnostics"]
        );
        assert_eq!(result["actual"]["engine"], engine.name());
        assert_eq!(measurement["revision"], input["revision"]);
        assert_eq!(measurement["selected"][0]["styles"]["gap"], "4px");
        assert_eq!(measurement["viewport"]["width"], 720);
        assert!(text(&result, "image").starts_with("iVBORw0KGgo"));
        // コンディション：DPR 2 の同じ文書と選択を通常と縮小で撮影する（Given）
        let mut retina = fixture
            .event(
                &mut session,
                "preview",
                json!({"card":"2cbgbvp1lkb47","width":720,"height":540,"scale":2}),
            )
            .unwrap();
        retina["selection"] = input["selection"].clone();
        // 検証内容：拡大、縮小、位置だけの取得を切り替える（When）
        for (overview, width) in [(true, 720u32), (false, 1440u32)] {
            retina["overview"] = json!(overview);
            let capture = worker.render(&retina, &cancel).unwrap();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text(&capture, "image"))
                .unwrap();
            // 期待値：CSS 上の寸法と DPR は同じで、PNG の画素数だけが変わる（Then）
            assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), width);
            assert_eq!(capture["measurement"]["viewport"]["scale"], 2);
            assert_eq!(
                capture["measurement"]["selected"][0]["rect"],
                measurement["selected"][0]["rect"]
            );
        }
        retina["measureOnly"] = json!(true);
        retina["transient"] = json!(true);
        let geometry = worker.render(&retina, &cancel).unwrap();
        assert!(geometry.get("image").is_none());
        assert_eq!(geometry["measurement"]["revision"], retina["revision"]);
        let mut input = fixture
            .event(
                &mut session,
                "preview",
                json!({"card":"20tlnmifirxzs","language":"en","width":1180,"height":800}),
            )
            .unwrap();
        input["selection"] = json!(["uipreviewengine"]);
        let output = worker.render(&input, &cancel).unwrap();
        let document = &output["measurement"];
        eprintln!(
            "{} • toolbar {} {} {}",
            output["actual"],
            document["selected"][0]["rect"],
            document["diagnostics"],
            output["diagnostics"]
        );
        assert_eq!(document["language"], "en");
        assert_eq!(document["selected"][0]["styles"]["gap"], "4px");
        assert!(document["selected"][0]["rect"]["width"].as_f64().unwrap() > 40.);
        assert_eq!(session.state(), before);
    }
}

/// Wait only on the worker's IPC queue. A page error and a stopped engine
/// are intentionally separate signals for the editor.
fn next_event(controller: &mut og_preview::Controller) -> serde_json::Value {
    let start = std::time::Instant::now();
    loop {
        let event = controller.dispatch(&json!({"op":"engine.events"})).unwrap();
        if !event.is_null() {
            return event;
        }
        assert!(
            start.elapsed().as_secs() < 45,
            "engine did not publish an event"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires verified WebKit and Chromium packs"]
fn stale_document_rejects_its_ticket_without_stopping_the_engine() {
    // Given a card and a URL already enqueued for rendering.
    let fixture = Fixture::design();
    let mut session = Session::open(fixture.project());
    let mut controller = og_preview::Controller::new(&og_storage::app_support());
    let card = "2cbgbvp1lkb47";
    let key = "uienginepicker";
    let mut previous = "4px";
    for (generation, engine, gap) in [(1, "webkit", "6px"), (2, "chromium", "9px")] {
        controller
            .dispatch(&json!({"op":"engine.activate","engine":engine,"generation":generation}))
            .unwrap();
        assert_eq!(next_event(&mut controller)["event"], "started");
        let request = |session: &mut Session, ticket: u32| {
            let mut input = fixture
                .event(session, "preview", json!({"card":card}))
                .unwrap();
            for (k, v) in
                json!({"op":"engine.render","ticket":ticket,"generation":generation,"engine":engine,
                "instance":card,"selection":[key]})
                .as_object()
                .unwrap()
            {
                input[k] = v.clone()
            }
            input
        };
        let stale = request(&mut session, 11);
        // When an edit invalidates the old URL before the worker consumes it.
        fixture.event(&mut session,"edit",json!({"label":"変更","operations":[
            {"command":"styles","card":card,"edits":[{"id":key,"property":"gap","value":gap,"expected":previous}]}
        ]})).unwrap();
        let current = request(&mut session, 12);
        assert_ne!(current["revision"], stale["revision"]);
        controller.dispatch(&stale).unwrap();
        controller.dispatch(&current).unwrap();
        // Then only the stale ticket fails and the next one contains the actual, edited page.
        let failure = next_event(&mut controller);
        assert_eq!(failure["event"], "renderFailed", "{failure}");
        assert_eq!(failure["ticket"], 11);
        assert!(!text(&failure, "error").contains("127.0.0.1"));
        let ok = next_event(&mut controller);
        assert_eq!(ok["event"], "rendered");
        assert_eq!(ok["ticket"], 12);
        assert_eq!(ok["generation"], generation);
        assert_eq!(ok["measurement"]["selected"][0]["styles"]["gap"], gap);
        assert_eq!(ok["actual"]["engine"], engine);
        controller.stop();
        previous = gap;
    }
}

#[test]
#[ignore = "requires verified WebKit and Chromium packs"]
fn interactive_actions_are_distinct_from_editor_hits_and_do_not_write_sources() {
    // コンディション：同じページで選択判定、ホバー、クリック、入力、スクロールを区別する（Given）
    let f = Fixture::new();
    f.setup(r#"<button data-og-internal-id="target" onclick="this.style.width='150px'">選択</button>
        <input data-og-internal-id="input" oninput="this.style.width=this.value==='東京'?'180px':'70px'">
        <section data-og-internal-id="area"><div style="height:500px">本文</div></section>
        <x-card data-og-internal-id="card"><template shadowrootmode="open">
        <style>:host {display:block} ::slotted(span){display:block;height:26px}</style>
        <div part="chip"><slot></slot></div></template><span data-og-internal-id="slot">部品</span></x-card>"#,
        r#"body { margin:0 } button, input, section { display:block; box-sizing:border-box; width:100px; height:40px; }
        button:hover { width:130px } section { overflow:auto; height:80px } x-card::part(chip) { width:112px }"#);
    let html = f.text("public/index.html");
    let css = f.text("public/index.css");
    let mut session = Session::open(f.project());
    let card = session.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    let mut input = f
        .event(
            &mut session,
            "preview",
            json!({"card":card,"width":510,"height":300}),
        )
        .unwrap();
    input["selection"] = json!(["target", "input", "slot"]);
    input["measureOnly"] = json!(true);
    let cancel = Cancel::default();
    let catalog = Catalog::new(&og_storage::app_support());
    for engine in [Engine::WebKit, Engine::Chromium] {
        let mut worker = Worker::open(&catalog, engine, &cancel).unwrap();
        let mut send = |action| {
            let mut r = input.clone();
            r["action"] = action;
            worker.render(&r, &cancel).unwrap()
        };
        let size = |r: &serde_json::Value, i: usize, key: &str| {
            r["measurement"]["selected"][i]["rect"][key]
                .as_f64()
                .unwrap()
        };
        // 検証内容：編集の hit はクリックイベントもホバーも発火させず、操作モードのイベントだけが状態を持つ（When）
        let base = send(json!(null));
        let hit = send(json!({"type":"hit","ticket":"a","x":24,"y":18}));
        let after = send(json!(null));
        let hover = send(json!({"type":"hover","x":24,"y":18}));
        let click = send(json!({"type":"click","x":24,"y":18}));
        send(json!({"type":"click","x":24,"y":58}));
        let typed = send(json!({"type":"type","text":"東京"}));
        let mut scrolled = send(json!({"type":"wheel","x":24,"y":112,"dy":60}));
        for _ in 0..5 {
            if scrolled["measurement"]["scroll"]["containers"][0]["y"]
                .as_f64()
                .unwrap_or_default()
                > 0.
            {
                break;
            }
            scrolled = send(json!(null));
        }
        // 期待値：実ブラウザでの差だけが観測され、原稿と履歴は変わらない（Then）
        assert_eq!(size(&base, 2, "width"), 112.);
        assert_eq!(size(&base, 2, "height"), 26.);
        assert_eq!(hit["hitTicket"], "a");
        assert_eq!(hit["hit"]["id"], "target");
        assert_eq!(size(&after, 0, "width"), 100.);
        assert_eq!(size(&hover, 0, "width"), 130.);
        assert_eq!(size(&click, 0, "width"), 150.);
        assert_eq!(size(&typed, 1, "width"), 180.);
        assert!(
            scrolled["measurement"]["scroll"]["containers"][0]["y"]
                .as_f64()
                .unwrap_or_default()
                > 0.
        );
        assert_eq!(f.text("public/index.html"), html);
        assert_eq!(f.text("public/index.css"), css);
        assert_eq!(session.state()["history"]["cursor"], 0);
    }
}

#[test]
#[ignore = "requires verified WebKit and Chromium packs"]
fn active_motion_tracks_real_video_and_css_until_paused() {
    // コンディション：ローカルの無音動画と CSS アニメーションを別々のボタンで操作する（Given）
    let f = Fixture::new();
    f.setup(r#"<button onclick="const v=document.querySelector('video'); v.paused ? v.play() : v.pause()">movie</button>
        <button onclick="document.body.classList.toggle('running')">css</button>
        <video src="stripes.webm" width="80" height="48" playsinline muted loop></video><p>sample</p>"#,
        "body{margin:0}button{width:100px;height:32px}video{display:block}p{animation:move 2s linear infinite paused}.running p{animation-play-state:running}@keyframes move{to{transform:translateX(80px)}}");
    let video = include_bytes!("../../../Tests/Fixtures/stripes.webm");
    f.write("public/stripes.webm", video);
    let mut session = Session::open(f.project());
    let card = session.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    let input = f
        .event(
            &mut session,
            "preview",
            json!({"card":card,"width":320,"height":196}),
        )
        .unwrap();
    let catalog = Catalog::new(&og_storage::app_support());
    let cancel = Cancel::default();
    // 検証内容：操作モードで再生し、画像の変化と停止後の状態を同じページから取得する（When）
    for engine in [Engine::WebKit, Engine::Chromium] {
        let mut worker = Worker::open(&catalog, engine, &cancel).unwrap();
        let mut frame = |x: Option<u32>, watch: bool| {
            let mut request = input.clone();
            request["watchMotion"] = json!(watch);
            if let Some(x) = x {
                request["action"] = json!({"type":"click", "x":x, "y":16});
            }
            worker.render(&request, &cancel).unwrap()
        };
        let still = frame(None, true);
        frame(Some(44), true);
        let frames = (0..4).map(|_| frame(None, true)).collect::<Vec<_>>();
        let stopped = frame(Some(44), true);
        let animated = frame(Some(154), true);
        let regular = frame(None, false);
        let end = frame(Some(154), true);
        // 期待値：画像が変化し、停止中・通常編集時には連続描画を要求せず、ファイルと履歴を保つ（Then）
        let moving = |v: &serde_json::Value| v["measurement"]["moving"].as_bool().unwrap();
        assert!(!moving(&still));
        assert!(
            frames.iter().all(moving),
            "{engine:?}: {} / {}",
            frames[3]["measurement"]["diagnostics"],
            frames[3]["diagnostics"]
        );
        assert!(
            frames.windows(2).any(|w| w[0]["image"] != w[1]["image"]),
            "{engine:?}: video frames did not change"
        );
        assert!(!moving(&stopped));
        assert!(moving(&animated));
        assert!(regular["measurement"]["moving"].is_null());
        assert!(!moving(&end));
        assert_eq!(
            std::fs::read(f.root.join("public/stripes.webm")).unwrap(),
            video
        );
        assert_eq!(session.state()["history"]["cursor"], 0);
    }
}
