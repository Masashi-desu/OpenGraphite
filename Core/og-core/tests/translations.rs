//! Translation edits keep the HTML fallback and document variants independent.
mod common;
use common::*;
use og_core::session::Session;
use serde_json::json;

const BODY_WITH_KEY: &str = r#"<p data-og-internal-id="message" data-i18n-key="message" data-og-text-variant-eng="Draft">本文</p>"#;

#[test]
fn inspect_one_translation_and_protect_existing_data() {
    // コンディション：日本語の翻訳、空文字列、別用途のオブジェクトを同じ JSON に置く（Given）
    let f = Fixture::new();
    f.setup(BODY_WITH_KEY, "");
    let path = "public/locales/ja.json";
    let before = "{\r\n  \"message\": \"原文\", \"empty\":\"\", \"count\": {\"one\":1}\r\n}\r\n";
    f.write(path, before);
    let read = |key: &str| {
        let args = command("i18n inspect", &[("key", key)]);
        f.project().execute(&args).unwrap().data["resources"][0].clone()
    };
    let save = |key: &str, expected: &str| {
        f.project().execute(&command(
            "i18n resource set",
            &[
                ("locale", "ja"),
                ("key", key),
                ("value", "新しい訳 🌏"),
                ("expected", expected),
            ],
        ))
    };
    // 検証内容：空文字、未登録、別の形式と既存文字列を識別し、開いた後の値を照合する（When）
    let first = read("message");
    assert_eq!(first["value"], "原文");
    assert_eq!(read("empty")["value"], "");
    assert!(read("missing").get("value").is_none());
    assert_eq!(read("count")["editable"], false);
    assert!(save("missing", read("another")["expected"].as_str().unwrap()).is_err());
    assert!(save("count", read("count")["expected"].as_str().unwrap()).is_err());
    assert_eq!(f.text(path), before);
    let previous = first["expected"].as_str().unwrap();
    f.write(path, before.replace("原文", "外部の更新"));
    assert!(save("message", previous).is_err());
    assert_eq!(f.text(path), before.replace("原文", "外部の更新"));
    save("message", read("message")["expected"].as_str().unwrap()).unwrap();
    // 期待値：選んだ文字列だけ更新し、元の整形、改行と HTML を保つ（Then）
    assert_eq!(f.text(path), before.replace("原文", "新しい訳 🌏"));
    assert!(f.text("public/index.html").contains(BODY_WITH_KEY));
}

#[test]
fn add_runtime_and_restore_with_one_undo() {
    // コンディション：実行スクリプトと翻訳ファイルがまだない（Given）
    let f = Fixture::new();
    f.setup(BODY_WITH_KEY, "");
    let original = f.text("public/index.html");
    let mut session = Session::open(f.project());
    let card = session.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    // 検証内容：アプリの命令から実装と両言語を作成して照会し、取り消す（When）
    let action = json!({"command":"i18n recommend","card":card,"options":{"locales":"ja,eng"}});
    f.event(&mut session, "edit", json!({"operations":[action]}))
        .unwrap();
    let result = f
        .event(
            &mut session,
            "query",
            json!({"command":"i18n inspect","card":card,"options":{"key":"message"}}),
        )
        .unwrap();
    assert_eq!(result["resources"][0]["value"], "本文");
    assert_eq!(result["resources"][1]["value"], "Draft");
    assert_eq!(result["adapter"], "i18next");
    assert_eq!(
        f.text("public/i18n.js"),
        include_str!("../../../public/i18n.js")
    );
    f.event(&mut session, "history", json!({"cursor":0}))
        .unwrap();
    // 期待値：作成したファイルだけが消え、HTML は元のバイト列に一致する（Then）
    assert_eq!(f.text("public/index.html"), original);
    for path in [
        "public/i18n.js",
        "public/locales/ja.json",
        "public/locales/eng.json",
    ] {
        assert!(!f.root.join(path).exists());
    }
}

#[test]
fn adding_runtime_respects_html_base_and_indentation() {
    // コンディション：タブ、CRLF、ページと異なる URL 基準のある head を用意する（Given）
    let f = Fixture::new();
    let source = "<html>\r\n\t<head>\r\n\t\t<base href=\"assets/\">\r\n\t</head>\r\n\t<body>本文</body>\r\n</html>";
    f.write("public/index.html", source);
    f.write("public/assets/a.css", "");
    let recommend = || {
        f.project()
            .execute(&command("i18n recommend", &[]))
            .unwrap()
            .data
    };
    // 検証内容：同じページに続けて設定を追加する（When）
    assert_eq!(recommend()["updated"], true);
    let next = recommend();
    // 期待値：最初の操作だけで正しい相対パスを生成し、既存の行を保つ（Then）
    assert_eq!(next["updated"], false);
    let insert = "\t\t<script src=\"../i18n.js\" defer></script>\r\n\t</head>";
    assert_eq!(
        f.text("public/index.html"),
        source.replace("\t</head>", insert)
    );
}
