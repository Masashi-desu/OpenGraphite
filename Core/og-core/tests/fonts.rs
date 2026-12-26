mod common;
use common::*;
use og_core::{fonts, session::Session};
use serde_json::{Value, json};
use std::fs;

const INTER: &str = "/* latin */\n@font-face {font-family: 'Inter'; font-weight: 400; font-display: swap; src: url(https://fonts.gstatic.com/s/inter/v20/regular.woff2) format('woff2'); unicode-range: U+0000-00FF; }";
fn apply(f: &Fixture, s: &mut Session, source: &str) -> og_core::Result<Value> {
    let card = s.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    f.event(
        s,
        "edit",
        json!({"operations":[{"command":"styles","card":card,
        "edits":[{"property":"font-family","value":"'Inter', sans-serif","id":"heading"}]},
        {"command":"font resource","family":"Inter","card":card,"source":source}]}),
    )
}

/// 論理名（日本語）: 書体定義の選択と保存
/// 概要: 取得時には要求した書体と Unicode 範囲を維持し、対象外の規則や URL は保存しない。
#[test]
fn accept_only_requested_styles_and_bounded_woff2() {
    // コンディション：同じ書体の複数のサブセットと Unicode 範囲（Given）
    let css = format!("{INTER}{}", INTER.replace("00FF", "00FA"));
    // 検証内容：CSS2 の URL 作成と定義の解析（When）
    let definitions = fonts::definitions("Inter", &css).unwrap();
    // 期待値：対象書体だけを保存し、他の規則を混ぜた応答はすべて拒否（Then）
    assert_eq!(
        fonts::google_font_url("Noto Sans JP").unwrap(),
        "https://fonts.googleapis.com/css2?family=Noto+Sans+JP&display=swap"
    );
    assert_eq!(definitions.matches("font-family:'Inter'").count(), 2);
    assert!(definitions.contains("U+0000-00FA"));
    assert!(fonts::google_font_url("Inter&family=Other").is_err());
    for bad in [
        INTER.replace("Inter", "Roboto"),
        INTER.replace(".woff2", ".otf"),
        INTER.replace("gstatic.com", "invalid.test"),
        format!("{INTER} @import 'local.css';"),
        format!("{INTER}body{{color:white}}"),
        "".into(),
    ] {
        assert!(fonts::definitions("Inter", &bad).is_err());
    }
}

/// 論理名（日本語）: 書体とリンクの一括取り消し
/// 概要: 相対基準の異なるページで、定義・CSS・参照先をまとめて復元する。
#[test]
fn apply_and_undo_font_and_its_resources() {
    // コンディション：base が別ディレクトリを指す文書（Given）
    let f = Fixture::new();
    f.setup(BODY, "#title { font-family: serif; }");
    let src = f
        .text("public/index.html")
        .replace("<head>", "<head><base href=\"./pages/\">")
        .replace("href=\"index.css\"", "href=\"../index.css\"");
    f.write("public/index.html", &src);
    let mut s = Session::open(f.project());
    let before = f.text("public/index.css");
    let file = f.root.join("public/assets/fonts/og-inter.css");
    // 検証内容：定義ファイルを作成し、Undo、Redo を行う（When）
    let state = apply(&f, &mut s, INTER).unwrap();
    assert!(file.is_file() && s.project.has_font("Inter").unwrap());
    assert_eq!(state["changed"].as_array().unwrap().len(), 3);
    assert!(
        f.text("public/index.html")
            .contains("../assets/fonts/og-inter.css")
    );
    assert!(f.text("public/index.css").contains("'Inter', sans-serif"));
    assert_eq!(s.project.validate().unwrap()["diagnostics"], json!([]));
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：変更された3ファイルはまとめて操作できる（Then）
    assert!(!file.exists());
    assert_eq!(src, f.text("public/index.html"));
    assert_eq!(before, f.text("public/index.css"));
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    assert!(file.is_file());
    assert_eq!(
        f.text("public/index.html").matches("og-inter.css").count(),
        1
    );
}

/// 論理名（日本語）: 書体取得中の外部更新
/// 概要: 先に同名 CSS が作られたとき、既存の書体を壊さずに変更全体を止める。
#[test]
fn do_not_overwrite_an_external_definition() {
    // コンディション：選択後に別の作業者が異なる定義を書き込む（Given）
    let f = Fixture::new();
    f.setup(BODY, "#title { font-family: serif; }");
    let mut s = Session::open(f.project());
    assert!(!s.project.has_font("Inter").unwrap());
    let file = f.root.join("public/assets/fonts/og-inter.css");
    f.write("public/assets/fonts/og-inter.css", "/* author */");
    // 検証内容：古い選択から変更し、再読込後も同名ファイルを検査する（When）
    assert!(apply(&f, &mut s, INTER).is_err());
    let mut fresh = Session::open(f.project());
    assert!(apply(&f, &mut fresh, INTER).is_err());
    // 期待値：別の作業者のファイルと HTML・CSS は未変更（Then）
    assert_eq!(fs::read_to_string(file).unwrap(), "/* author */");
    assert!(!f.text("public/index.html").contains("og-inter.css"));
    assert_eq!(f.text("public/index.css"), "#title { font-family: serif; }");
    assert_eq!(fresh.state()["history"]["cursor"], 0);
}
