mod common;
use common::*;
use og_core::session::Session;
use serde_json::json;
use std::fs;

/// 論理名（日本語）: 画面部品の自己編集
/// 概要: 原稿の変更、ビルド結果、取り消しのバイト一致を確認する。
#[test]
fn product_is_made_from_editable_components() {
    // コンディション：製品 UI の独立コピーを開く（Given）
    let f = Fixture::design();
    let mut session = Session::open(f.project());
    let path = "public/_components/engine-picker.css";
    let before = f.text(path);
    let card = session.project.manifest["collections"][0]["components"][0]["internalID"].clone();
    let query = json!({"op":"inspect","card":card,"selection":["uienginepicker"]});
    let panel = session.dispatch(&query).unwrap();
    assert_eq!(panel["selected"][0]["cssVariables"]["gap"], "4px");
    let build = |s: &Session, dir: &str| s.project.build(&f.root.join(dir), true).unwrap();
    build(&session, "start");
    // 検証内容：選択部品の余白を変えて再ビルドする（When）
    let result=f.event(&mut session,"edit",json!({"label":"間隔を変更","operations":[
        {"command":"styles","card":card,"edits":[{"id":"uienginepicker","property":"gap","value":"8px","expected":"4px"}]}
    ]})).unwrap();
    build(&session, "changed");
    // 期待値：その CSS だけが変わり、Undo 後はマニフェストまで一致する（Then）
    assert_eq!(result["history"]["cursor"], 1);
    assert_eq!(result["changed"], json!([path]));
    assert_eq!(f.text(path), before.replace("gap: 4px", "gap: 8px"));
    assert_eq!(
        f.text("changed/_components/engine-picker.css"),
        f.text(path)
    );
    let product = f.text("changed/index.html");
    assert!(
        product.contains("shadowrootmode=\"open\"") && product.contains("id=\"engine-picker\"")
    );
    assert_eq!(
        product
            .matches("href=\"assets/dark.css\" media=\"(prefers-color-scheme: dark)\"")
            .count(),
        1
    );
    assert!(
        product.contains("<script type=\"application/json\">")
            && product.contains("\"システム\":\"System\"")
    );
    assert!(!product.contains("data-sample") && !product.contains("OpenGraphite.runtime.js"));
    f.event(&mut session, "history", json!({"cursor":0}))
        .unwrap();
    build(&session, "restored");
    assert_eq!(f.text(path), before);
    assert_eq!(
        f.text("start/ui-manifest.json"),
        f.text("restored/ui-manifest.json")
    );
    f.event(&mut session, "history", json!({"cursor":1}))
        .unwrap();
    assert_eq!(
        session.dispatch(&query).unwrap()["selected"][0]["cssVariables"]["gap"],
        "8px"
    );
}

/// 論理名（日本語）: 画面部品の構成検査
/// 概要: 誤った UI を出力しない。
#[test]
fn product_rejects_malformed_bindings_without_replacing_verified_assets() {
    // コンディション：正常な製品を生成しておく（Given）
    let f = Fixture::design();
    let target = f.root.join("product");
    f.project().build(&target, true).unwrap();
    let product = f.text("product/index.html");
    let src = f.text("public/editor.html");
    // 検証内容：必須要素の欠落、重複、実行コード、外部参照を試す（When）
    for bad in [
        src.replace("id=\"canvas\" data-og-id", "id=\"gone\" data-og-id"),
        src.replace("id=\"zoom\"", "id=\"fit\""),
        src.replace("</main>", "<script>void 0</script></main>"),
        src.replace("</main>", "<img src=\"https://example.test/a.svg\"></main>"),
        src.replace("aria-label=\"縮小\"", ""),
        src.replace("aria-label=\"縮小\"", "aria-labelledby=\"unavailable\""),
        src.replace(
            "</main>",
            r#"<div style="background-image:url(./gone.png)"></div></main>"#,
        ),
    ] {
        f.write("public/editor.html", bad);
        // 期待値：失敗して直前の成果物を保持する（Then）
        assert!(f.project().build(&target, true).is_err());
        assert_eq!(f.text("product/index.html"), product)
    }
    f.write("public/editor.html", src);
    let saved = f.text("public/editor.css");
    for style in [
        r#".item { background: url('images/missing.webp') }"#,
        r#"@import "./missing.css";"#,
        r#"@font-face { src:url(fonts/family.woff2) }"#,
    ] {
        f.write("public/editor.css", format!("{saved}\n{style}\n"));
        assert!(f.project().build(&target, true).is_err());
        assert_eq!(f.text("product/editor.css"), saved);
    }
}

/// 論理名（日本語）: 複数正本をまたぐ変更
/// 概要: 複数ファイルを一つの取り消し単位として扱う。
#[test]
fn one_step_covers_text_css_and_manifest() {
    // コンディション：文字と CSS と注釈があるページを開く（Given）
    let f = Fixture::new();
    f.setup(BODY, "#title { color: red; }\n");
    let mut s = Session::open(f.project());
    let p = s.state()["project"]["chapters"][0].clone();
    let key = &p["pages"][0]["internalID"];
    let manifest = fs::read(&f.file).unwrap();
    let operation = json!({"operations":[
        {"command":"node text set","card":key,"options":{"id":"heading","value":"変更後"}},
        {"command":"styles","card":key,"edits":[{"id":"heading","property":"color","value":"green"}]},
        {"command":"canvas","action":"add","kind":"annotation","segment":"pages","group":p["internalID"],"value":{
            "kind":"stickyNote","text":"確認","frame":{"x":1,"y":2,"width":240,"height":160}}}
    ]});
    // 検証内容：一操作で更新して履歴の位置を変える（When）
    f.event(&mut s, "edit", operation).unwrap();
    assert!(f.text("public/index.html").contains("変更後"));
    assert!(f.text("public/index.css").contains("green"));
    assert_eq!(
        s.state()["project"]["chapters"][0]["annotations"][0]["text"],
        "確認"
    );
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：すべて元に戻り、外部変更後の Redo は何も上書きしない（Then）
    assert_eq!(manifest, fs::read(&f.file).unwrap());
    assert!(f.text("public/index.html").contains(BODY));
    assert_eq!(f.text("public/index.css"), "#title { color: red; }\n");
    f.write("public/index.css", "/* external */");
    assert!(f.event(&mut s, "history", json!({"cursor":1})).is_err());
    assert_eq!(f.text("public/index.css"), "/* external */");
    assert!(f.text("public/index.html").contains(BODY));
    assert_eq!(manifest, fs::read(&f.file).unwrap());
}

/// 論理名（日本語）: 外部変更の再照合
/// 概要: 開いたまま変更されたファイルのバイトを保護する。
#[test]
fn stale_edits_conflict_and_refresh_even_if_a_notification_is_lost() {
    // コンディション：元の幅を観測した直後に外部変更が入る（Given）
    let f = Fixture::new();
    f.setup(BODY, "#title { width: 12px; }");
    let mut s = Session::open(f.project());
    let card = s.state()["project"]["chapters"][0]["pages"][0]["internalID"].clone();
    let q = json!({"op":"inspect","card":card,"selection":["heading"]});
    s.dispatch(&q).unwrap();
    f.write("public/index.css", "#title { width: 18px; }");
    // 検証内容：古い状態から編集し、ファイルを再照合する（When）
    let old = s.state();
    let edit = json!({"op":"edit","window":old["window"],"revision":old["revision"],"operations":[
        {"command":"styles","card":card,"edits":[{"id":"heading","property":"width","value":"24px"}]}]});
    assert!(s.dispatch(&edit).is_err());
    let response = s.dispatch(&json!({"op":"poll","force":true})).unwrap();
    // 期待値：外部変更を表示し、古い修正を拒否する（Then）
    assert_eq!(response["external"], true);
    assert!(s.dispatch(&edit).is_err());
    assert_eq!(
        s.dispatch(&q).unwrap()["selected"][0]["cssVariables"]["width"],
        "18px"
    );
    assert_eq!(s.state()["history"]["cursor"], 0);
    assert!(
        s.dispatch(&json!({"op":"poll","force":true}))
            .unwrap()
            .is_null()
    );
}

/// 論理名（日本語）: 編集失敗時の原子性
/// 概要: 途中で拒否された要求は書き込みと履歴を残さない。
#[test]
fn partial_operation_or_untrusted_file_option_cannot_write() {
    // コンディション：同じ宣言に二つの要素が一致する（Given）
    let f = Fixture::new();
    f.setup(BODY, "h1, p { width: 12px; }");
    let mut s = Session::open(f.project());
    let key = s.state()["project"]["chapters"][0]["pages"][0]["internalID"].clone();
    // 検証内容：競合するバッチと UI 経由の任意ファイル指定を試す（When）
    for last in [
        json!({"command":"styles","card":key,"edits":[
        {"id":"heading","property":"width","value":"24px"},{"id":"sub","property":"width","value":"52px"}]}),
        json!({"command":"node text set","card":key,"options":{"id":"heading","text-file":"/etc/hosts"}}),
        json!({"command":"build","options":{"output":"/tmp"}}),
    ] {
        let result = f.event(
            &mut s,
            "edit",
            json!({"operations":[
            {"command":"node text set","card":key,"options":{"id":"heading","value":"no"}},last]}),
        );
        // 期待値：正本と履歴は変更されない（Then）
        assert!(result.is_err());
        assert_eq!(s.state()["history"]["cursor"], 0);
        assert_eq!(f.text("public/index.css"), "h1, p { width: 12px; }");
        assert!(f.text("public/index.html").contains(BODY));
    }
}

#[test]
fn insert_instance_and_undo_dependencies_in_a_single_step() {
    let f = Fixture::new();
    f.setup("<main data-og-internal-id=\"root\"></main>", "");
    let mut s = Session::open(f.project());
    let card = s.state()["project"]["chapters"][0]["pages"][0]["internalID"].clone();
    let create = json!({"command":"project component create","options":{"component-id":"badge","title":"Badge","path":"_components/badge.html",
        "body-html":"<sample-badge data-og-component=\"badge\"><template><slot>ok</slot></template></sample-badge>"}});
    let data = f
        .event(
            &mut s,
            "edit",
            json!({"label":"Create","operations":[create]}),
        )
        .unwrap();
    assert!(
        f.text("public/_components/badge.html")
            .contains("../OpenGraphite.runtime.js")
    );
    let master = &data["project"]["collections"][0]["components"][0]["internalID"];
    let insert = json!({"command":"node component insert","card":card,"options":{"master":master,"component":"badge","id":"root","position":"append"}});
    let before = f.text("public/index.html");
    let result = f
        .event(
            &mut s,
            "edit",
            json!({"label":"Instance","operations":[insert,insert]}),
        )
        .unwrap();
    assert_eq!(result["history"]["cursor"], 2);
    let html = f.text("public/index.html");
    assert_eq!(html.matches("opengraphite-components").count(), 1);
    assert_eq!(html.matches("OpenGraphite.runtime.js").count(), 1);
    assert_eq!(html.matches("<og-instance").count(), 2);
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    assert_eq!(f.text("public/index.html"), before);
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    assert!(!f.root.join("public/OpenGraphite.runtime.js").exists());
}

#[test]
fn component_edit_preserves_project_root_and_reference() {
    let f = Fixture::design();
    let mut s = Session::open(f.project());
    let card = s.state()["project"]["collections"][0]["components"][0]["internalID"].clone();
    let panel = f
        .event(
            &mut s,
            "inspect",
            json!({"card":card,"selection":["uienginepicker"]}),
        )
        .unwrap();
    let before = &panel["selected"][0]["reference"];
    let command = json!({"command":"node attr set","card":card,"options":{"id":"uienginepicker","name":"aria-label","value":"プレビューの選択"}});
    let result = f
        .event(
            &mut s,
            "edit",
            json!({"label":"Accessible name","operations":[command]}),
        )
        .unwrap();
    assert_eq!(result["result"]["diagnostics"], json!([]));
    assert_eq!(result["result"]["node"]["reference"], *before);
    assert_eq!(result["result"]["node"]["cssVariables"]["gap"], "4px");
}

/// 論理名（日本語）: 疎な線の部分消去
/// 概要: 消しゴムの軌跡と重なった区間だけを切断し、線幅と位置を保つ。
#[test]
fn erase_splits_sparse_ink_and_preserves_pressure_and_history() {
    // コンディション：離れた2点と1個の点で作った線画を保存する（Given）
    let f = Fixture::new();
    f.setup(BODY, "");
    let mut s = Session::open(f.project());
    let group = s.state()["project"]["chapters"][0]["internalID"].clone();
    let operation = |action: &str, v: serde_json::Value| {
        json!({"operations":[{"command":"canvas","action":action,
        "segment":"pages","group":group,"kind":"annotation","value":v}]})
    };
    f.event(
        &mut s,
        "edit",
        operation(
            "add",
            json!({"kind":"ink","frame":{"x":90,"y":90,"width":220,"height":20},
        "strokes":[{"lineWidth":10,"color":"#AB3456","inputDevice":"pen","points":[
            {"x":10,"y":10,"pressure":0.2,"tiltX":-1},{"x":210,"y":10,"pressure":0.8,"tiltX":1}]},
            {"lineWidth":1,"color":"#321ACB","points":[{"x":110,"y":10}]}]}),
        ),
    )
    .unwrap();
    let source = fs::read(&f.file).unwrap();
    // 検証内容：長い線の途中を一筆で横切り、逆方向にもなぞる（When）
    f.event(
        &mut s,
        "edit",
        operation(
            "erase",
            json!({"radius":5,"points":[{"x":200,"y":30},{"x":200,"y":180},{"x":200,"y":50}]}),
        ),
    )
    .unwrap();
    let state = s.state();
    let a = &state["project"]["chapters"][0]["annotations"][0];
    // 期待値：点が消えて2本の線に分かれ、両端平均の筆圧は変わらず、Undo がバイト一致する（Then）
    assert_eq!(a["strokes"].as_array().unwrap().len(), 2);
    assert_eq!(
        a["frame"],
        json!({"x":95.375,"y":95.375,"width":209.25,"height":9.25})
    );
    for (n, x) in [190.375, 209.625].into_iter().enumerate() {
        let p = &a["strokes"][n]["points"];
        assert_eq!(p[0]["pressure"], 0.2);
        assert_eq!(p[1]["pressure"], 0.8);
        assert_eq!(p[1 - n]["x"].as_f64().unwrap() + 95.375, x);
        assert_eq!(p[1 - n]["tiltX"].as_f64().unwrap(), [-0.09625, 0.09625][n]);
    }
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    assert_eq!(fs::read(&f.file).unwrap(), source);
    f.event(
        &mut s,
        "edit",
        operation("erase", json!({"radius":120,"points":[{"x":200,"y":100}]})),
    )
    .unwrap();
    assert!(
        s.state()["project"]["chapters"][0]["annotations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
