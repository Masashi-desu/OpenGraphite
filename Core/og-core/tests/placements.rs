mod common;

use common::{Fixture, command};
use og_core::Args;
use serde_json::json;

const PLACEMENT: &str = r#"<og-placement data-og-id="loading" data-og-internal-id="example" data-og-source-component-internal-id="owner" data-og-source-node-internal-id="panel"></og-placement>"#;
const MASTER: &str = r#"<section data-og-internal-id="panel">Title</section>"#;

/// 論理名（日本語）: 部品の状態見本と参照先の一貫性
/// 概要: 保存前と保存済みファイルの診断が同じ条件で無効な参照を検出する。
#[test]
fn placements_require_an_independent_source_on_the_same_component_canvas() {
    // コンディション：同じ部品の要素を参照する見本を隣に配置する（Given）
    let f = Fixture::new();
    let mut p = f.project();
    p.manifest["collections"] = json!([{"id":"library","internalID":"library","components":[
        {"id":"states","internalID":"owner","path":"states.html","canvas":{"width":480,"height":800}}
    ]}]);
    let source = format!("<main>{MASTER}{PLACEMENT}</main>");
    f.write("public/states.html", &source);
    f.write("public/states.css", "");
    assert_eq!(p.validate().unwrap()["valid"], true);

    // 検証内容：見本を残してマスターを削除し、別の部品や配置を内包する要素を参照した場合も調べる（When）
    let mut delete = Args::new("node delete");
    delete.set("component-id", "states");
    delete.set("id", "panel");
    let rejection = p.execute(&delete).err().unwrap().result.unwrap();
    // 期待値：削除は保存されず、参照違いの種類と対象を診断できる（Then）
    assert_eq!(rejection["updated"], false);
    assert_eq!(
        rejection["diagnostics"][0]["code"],
        "component-placement-missing-source"
    );
    assert_eq!(rejection["diagnostics"][0]["nodeID"], "loading");
    assert_eq!(f.text("public/states.html"), source);
    for (bad, code) in [
        (
            source.replace("owner", "other"),
            "component-placement-wrong-component",
        ),
        (
            source.replace(MASTER, ""),
            "component-placement-missing-source",
        ),
        (
            format!(r#"<div data-og-internal-id="panel">{PLACEMENT}</div>"#),
            "component-placement-nested-source",
        ),
    ] {
        f.write("public/states.html", bad);
        let mut check = f.project();
        check.manifest = p.manifest.clone();
        let result = check.validate().unwrap();
        assert_eq!(result["valid"], false);
        assert_eq!(result["diagnostics"][0]["code"], code);
    }
}

/// 論理名（日本語）: 公開ページへの部品配置の混入防止
/// 概要: 直接の挿入、手動変更の診断、静的出力のそれぞれで配置を拒否する。
#[test]
fn pages_cannot_publish_editor_placements() {
    // コンディション：配置先に同じ内部 ID の要素がある通常のページを作る（Given）
    let f = Fixture::new();
    f.setup(MASTER, "");
    let before = f.text("public/index.html");

    // 検証内容：ページに配置を挿入し、外部で変更した原稿も検査する（When）
    let insert = command(
        "node html insert",
        &[("id", "panel"), ("position", "append"), ("html", PLACEMENT)],
    );
    let rejected = f.project().execute(&insert).err().unwrap().result.unwrap();
    assert_eq!(f.text("public/index.html"), before);
    f.setup(&format!("{MASTER}{PLACEMENT}"), "");
    let p = f.project();
    let output = f.root.join("site");
    let export = p.build(&output, false).unwrap_err().result.unwrap();

    // 期待値：どの経路でも理由が分かり、未完成の HTML は書き出さない（Then）
    for v in [rejected, p.validate().unwrap(), export] {
        assert_eq!(
            v["diagnostics"][0]["code"], "component-placement-outside-collection",
            "{v}"
        );
    }
    assert!(!output.exists());
}

/// 論理名（日本語）: 状態見本のあるキャンバスへの部品挿入
/// 概要: 部品の依存関係を検査するときも同じキャンバス上の見本を保持する。
#[test]
fn inserting_an_instance_keeps_existing_placements_on_the_component_canvas() {
    // コンディション：配置と参照先を持つキャンバスに別の部品を追加する（Given）
    let f = Fixture::new();
    let mut p = f.project();
    p.manifest["collections"] = json!([{"id":"library","internalID":"library","components":[
        {"id":"states","internalID":"owner","path":"states.html","canvas":{"width":480,"height":800}},
        {"id":"chips","internalID":"source","path":"chips.html","canvas":{"width":480,"height":800}}
    ]}]);
    f.write(
        "public/states.html",
        format!("<html><head></head><body>{MASTER}{PLACEMENT}</body></html>"),
    );
    f.write("public/states.css", "");
    f.write(
        "public/chips.html",
        r#"<trial-chip data-og-component="chip"><template><b>Chip</b></template></trial-chip>"#,
    );
    let mut insert = Args::new("node component insert");
    for (key, value) in [
        ("component-id", "states"),
        ("id", "panel"),
        ("master", "chips"),
        ("component", "chip"),
        ("position", "append"),
    ] {
        insert.set(key, value);
    }

    // 検証内容：挿入後の参照と出力検査まで実行する（When）
    p.execute(&insert).unwrap();

    // 期待値：見本は移動も展開もされず、インスタンスが保存される（Then）
    let html = f.text("public/states.html");
    assert!(html.contains(PLACEMENT));
    assert!(html.contains(r#"<og-instance data-og-component="chip""#));
    assert_eq!(p.validate().unwrap()["valid"], true);
}
