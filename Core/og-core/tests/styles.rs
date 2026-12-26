//! Style operations are resolved against one revision. No authored property is
//! replaced by an intermediate value sampled from a running animation.
mod common;
use common::*;
use og_core::session::Session;
use serde_json::{Value, json};

fn describe(session: &mut Session, key: &str) -> Value {
    let card = session.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    let state = session
        .dispatch(&json!({"op":"inspect","card":card,"selection":[key]}))
        .unwrap();
    state["selected"][0].clone()
}
fn style(f: &Fixture, s: &mut Session, id: &str, key: &str, value: &str) -> og_core::Result<Value> {
    let card = s.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    f.event(
        s,
        "edit",
        json!({"label":key,"operations":[{"command":"styles","card":card,
        "edits":[{"id":id,"property":key,"value":value}]}]}),
    )
}

#[test]
fn animation_is_configurable_but_animated_geometry_stays_read_only() {
    // コンディション：遅延や繰り返し指定を含む二つのアニメーションを同一要素に指定する（Given）
    let f = Fixture::new();
    let css = r#"@keyframes Slide {from { left: 12px; } to { left: 48px; }}
#title { animation: Slide 4s cubic-bezier(0, 1, 1, 0) -2s 3 reverse both paused, 3ms ease-in infinite Glow; }"#;
    f.setup(BODY, css);
    let mut s = Session::open(f.project());
    let data = describe(&mut s, "heading");
    let values = &data["cssVariables"];
    assert_eq!(values["animation-name"], "Slide, Glow");
    assert_eq!(values["animation-duration"], "4s, 3ms");
    assert_eq!(values["animation-delay"], "-2s, 0s");
    assert_eq!(values["animation-iteration-count"], "3, infinite");
    assert_eq!(values["animation-play-state"], "paused, running");
    assert_eq!(data["hasIncompleteCSSProvenance"], true);
    assert_eq!(data["canEditAnimation"], true);
    // 検証内容：寸法の編集や不正な時間を拒否し、正しい再生時間を変更する（When）
    for (k, v) in [
        ("display", "flex"),
        ("left", "36px"),
        ("animation-duration", "-4s"),
        ("animation-play-state", "stop"),
        ("animation-delay", "five"),
    ] {
        assert!(style(&f, &mut s, "heading", k, v).is_err(), "{k}: {v}");
        assert_eq!(css, f.text("public/index.css"));
    }
    style(&f, &mut s, "heading", "animation-duration", "3s, 4s").unwrap();
    let after = describe(&mut s, "heading");
    // 期待値：後続の longhand だけを書き出し、元の宣言とキーフレームをそのまま保持する（Then）
    assert_eq!(after["cssVariables"]["animation-duration"], "3s, 4s");
    assert_eq!(
        after["cssVariables"]["animation-delay"],
        values["animation-delay"]
    );
    assert!(f.text("public/index.css").contains("Slide 4s cubic-bezier"));
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    assert_eq!(css, f.text("public/index.css"));
}

#[test]
fn timeline_provider_has_priority_and_unknown_rules_are_read_only() {
    // コンディション：親の animation より上の階層に、名前の一致する timeline がある（Given）
    let f = Fixture::new();
    let css="main { scroll-timeline: --slide y; } section { animation: grow 1s; } #box { animation-timeline: --slide; }
        @supports (display: grid) { #box { display:grid } }";
    f.setup(r#"<main data-og-internal-id="owner"><section><div id="box" data-og-internal-id="box">A</div></section></main>"#,css);
    let mut s = Session::open(f.project());
    // 検証内容：選択した要素の適用元と書き込み可能な範囲を取得する（When）
    let data = describe(&mut s, "box");
    // 期待値：名前が一致する親を返し、条件が未確定なら再生時間も編集しない（Then）
    assert_eq!(data["animationContext"]["key"], "owner");
    assert_eq!(data["canEditAnimation"], false);
    assert!(style(&f, &mut s, "box", "animation-duration", "3s").is_err());
    assert_eq!(css, f.text("public/index.css"));
}

/// 論理名（日本語）: 共有変数と Inspector の計算範囲
/// 概要: 兄弟の上書きや別ブロックの変数が継承先に漏れず、CLI と個別取得が一致する。
#[test]
fn scoped_inspection_matches_the_document_and_inherited_variables_are_isolated() {
    // コンディション：兄弟セレクタ、変数間の参照、局所的な上書きと画面幅指定を用意する（Given）
    let f = Fixture::new();
    f.setup(
        r#"<article><b>before</b><p data-og-internal-id="red">🌸</p></article>
        <section><p data-og-internal-id="blue">青</p></section>"#,
        r#":root { --brand: blue; --base: var(--brand); --card: 20px }
        article { --brand: red }
        b + p { color: var(--brand); background: var(--base); width:var(--card) }
        section p { color:var(--brand) }
        @media (max-width: 720px) { article { --card: 16px } }"#,
    );
    let mut s = Session::open(f.project());
    let card = s.project.manifest["chapters"][0]["pages"][0].clone();
    let query = "(max-width: 720px)";
    let mut all = og_core::Args::new("page graph");
    all.set("page-id", card["id"].as_str().unwrap());
    all.set("active-media", query);
    // 検証内容：全ノードのグラフと一件ずつの Inspector を同じ条件で取得する（When）
    let graph = s.project.execute(&all).unwrap().data;
    for (id, color) in [("red", "red"), ("blue", "blue")] {
        let info = s
            .dispatch(
                &json!({"op":"inspect","card":card["internalID"],"selection":[id],"media":[query]}),
            )
            .unwrap();
        let node = graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["internalID"] == id)
            .unwrap();
        // 期待値：対象と祖先の適用元、継承と計算済みの値が一致する（Then）
        let selected = &info["selected"][0];
        for key in [
            "cssVariables",
            "cssResolvedValues",
            "capabilities",
            "layout",
            "hasIncompleteCSSProvenance",
        ] {
            assert_eq!(selected[key], node[key], "{} {}", id, key);
        }
        assert_eq!(node["cssResolvedValues"]["color"], color);
        assert_eq!(node["cssSourceTrace"]["--brand"][0]["inherited"], true);
        assert_eq!(node["cssSourceTrace"]["--brand"][0]["value"], color);
        if id == "red" {
            assert_eq!(node["cssResolvedValues"]["background"], "blue");
            assert_eq!(node["cssResolvedValues"]["width"], "16px");
        }
    }
}
