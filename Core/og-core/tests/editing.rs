//! Commands, Inspector batches and undo operate on the same source graph.
mod common;
use common::*;
use og_core::{Project, session::Session};
use serde_json::{Value, json};

fn get(p: &mut Project, id: &str) -> Value {
    p.query(&command("node get", &[("id", id)])).unwrap()["node"].clone()
}
fn run(p: &mut Project, cmd: &str, args: &[(&str, &str)]) -> Value {
    p.execute(&command(cmd, args)).unwrap().data
}

#[test]
fn shared_declarations_must_satisfy_every_request_including_no_ops() {
    // コンディション：二要素に適用中の同じ宣言を複数選択する（Given）
    let f = Fixture::new();
    let css = "/* 見出し */\r\nh1, p { width: 40px !important; }\r\n";
    f.setup(BODY, css);
    let mut s = Session::open(f.project());
    let card = s.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    let edit = |a: &str, b: &str| {
        json!({"operations":[{"command":"styles","card":card,"edits":[
            {"id":"heading","property":"width","value":a},
            {"id":"sub","property":"width","value":b}
        ]}]})
    };
    // 検証内容：異なる要求には無変更を含む。全員が同じ値のときだけ保存する（When）
    for (a, b) in [
        ("60px", "70px"),
        ("40px", "70px"),
        ("60px", "40px"),
        ("40px", ""),
    ] {
        assert!(f.event(&mut s, "edit", edit(a, b)).is_err(), "{a}/{b}");
        assert_eq!(f.text("public/index.css"), css);
    }
    f.event(&mut s, "edit", edit("60px", "60px")).unwrap();
    let changed = f.text("public/index.css");
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：重要度・コメントと改行を残し、履歴一回で復元する（Then）
    assert_eq!(changed, css.replace("40px", "60px"));
    assert_eq!(f.text("public/index.css"), css);
}

#[test]
fn adopting_plain_html_requires_the_same_source_and_options() {
    // コンディション：注釈のない原稿で、子孫にも参照が必要な操作を提案する（Given）
    let f = Fixture::new();
    f.setup(
        "<main id='hero'><p>カ\u{3099}ラス &amp; 水🫧</p></main>",
        "",
    );
    let mut p = f.project();
    let before = f.text("public/index.html");
    let proposal = run(
        &mut p,
        "node adopt",
        &[
            ("selector", "#hero"),
            ("scope", "subtree"),
            ("display-id", "主役"),
        ],
    );
    assert_eq!(before, f.text("public/index.html"));
    let mut apply = command(
        "node adopt",
        &[
            ("reference", proposal["targetReference"].as_str().unwrap()),
            ("scope", "subtree"),
            ("display-id", "主役"),
        ],
    );
    apply.flags.insert("apply".into());
    // 検証内容：表示名、対象範囲、外部変更の違いを検出する（When）
    for (key, val) in [("display-id", "別の名前"), ("scope", "node")] {
        let mut other = apply.clone();
        other.set(key, val);
        assert!(p.execute(&other).is_err());
    }
    let after = before.replace("水", "海");
    f.write("public/index.html", &after);
    assert!(f.project().execute(&apply).is_err());
    assert_eq!(after, f.text("public/index.html"));
    f.write("public/index.html", &before);
    let result = f.project().execute(&apply).unwrap().data;
    // 期待値：確認時の内容と一致した操作だけが子孫を含む2件を確定する（Then）
    assert_eq!(result["applied"], true);
    let html = f.text("public/index.html");
    assert_eq!(html.matches("data-og-internal-id=").count(), 2);
    assert!(html.contains("カ\u{3099}ラス &amp; 水🫧"));
    assert!(html.contains("data-og-id=\"主役\""));
}

#[test]
fn grouping_preserves_stable_keys_and_refuses_cross_parent_moves() {
    // コンディション：兄弟要素の並びと HTML の独自属性を保つ（Given）
    let f = Fixture::new();
    f.setup(BODY, "");
    let mut p = f.project();
    let group = run(
        &mut p,
        "node group",
        &[("id", "sub"), ("member", "heading"), ("name", "wrapper")],
    );
    let id = group["insertedNodes"][0]["internalID"].as_str().unwrap();
    let grouped = f.text("public/index.html");
    // 検証内容：祖先を子へ移動する操作と、異なる親の要素の混在を拒否する（When）
    assert!(
        p.execute(&command(
            "node move",
            &[("id", id), ("target", "heading"), ("position", "before")]
        ))
        .is_err()
    );
    assert!(
        p.execute(&command("node group", &[("id", id), ("member", "heading")]))
            .is_err()
    );
    assert_eq!(f.text("public/index.html"), grouped);
    run(&mut p, "node ungroup", &[("id", id)]);
    run(
        &mut p,
        "node move",
        &[("id", "sub"), ("target", "heading"), ("position", "before")],
    );
    run(
        &mut p,
        "node rename",
        &[("id", "sub"), ("value", "説明 & 概要")],
    );
    let html = f.text("public/index.html");
    // 期待値：安定 ID を変えずに内容、名前、順序が保持される（Then）
    assert!(!html.contains("wrapper"));
    assert!(html.contains("説明 &amp; 概要"));
    assert!(html.find("<p ").unwrap() < html.find("<h1 ").unwrap());
    assert_eq!(get(&mut p, "heading")["textContent"], "こんにちは😀");
}

#[test]
fn moving_a_registered_document_updates_only_related_references_and_can_be_undone() {
    // コンディション：同一原稿の配置を二つ作り、別ページ、HTML、CSS から参照する（Given）
    let f = Fixture::new();
    f.setup(
        r#"<template><base href="ignored/"></template><main>
        <img src="pic.svg" srcset="pic.svg?a&amp;b 1x, /pic.svg 2x">
        <a href="other.html?one=1&amp;two=2#ok">別ページ</a>
        <span style="background: url('pic.svg'); color: &#35;abc"></span>
    </main>"#,
        "/* 固定 */\np { background-image: url('pic.svg#shape'); }\n",
    );
    f.write("public/pic.svg", "<svg/>");
    f.write("public/other.html",r#"<a href="./index.html?x#here">戻る</a><a href="https://example.org/index.html">外部</a>"#);
    f.write("public/other.css", r#"@import url("index.css");"#);
    let mut p = f.project();
    run(
        &mut p,
        "project page add",
        &[("page-id", "other"), ("path", "other.html")],
    );
    let mut duplicate = command(
        "project page add",
        &[("page-id", "duplicate"), ("path", "index.html")],
    );
    duplicate.flags.insert("allow-duplicate-path".into());
    p.execute(&duplicate).unwrap();
    let files = [
        "public/index.html",
        "public/index.css",
        "public/other.html",
        "public/other.css",
        "日本語🎨.ogp",
    ];
    let before = files.map(|name| f.text(name));
    let mut s = Session::open(p);
    let op = |path: &str| json!({"operations":[{"command":"project page rename","options":{"page-id":"home","path":path}}]});
    // 検証内容：上書きの拒否と、空白を含む新しい階層への移動を検証する（When）
    assert!(f.event(&mut s, "edit", op("other.html")).is_err());
    f.event(&mut s, "edit", op("docs/新 規.html")).unwrap();
    let moved = f.text("public/docs/新 規.html");
    let css = f.text("public/docs/新 規.css");
    let refs = f.text("public/other.html");
    let manifest = f.text("日本語🎨.ogp");
    assert!(!f.root.join("public/index.html").exists());
    assert_eq!(
        f.text("public/other.css"),
        r#"@import url("docs/%E6%96%B0%20%E8%A6%8F.css");"#
    );
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：クエリ、フラグメント、無関係な値を保ち、一回の Undo で全ファイルが戻る（Then）
    assert_eq!(manifest.matches("docs/新 規.html").count(), 2);
    for raw in [
        "href=\"ignored/\"",
        "href=\"%E6%96%B0%20%E8%A6%8F.css\"",
        "src=\"../pic.svg\"",
        "../pic.svg?a&amp;b 1x, /pic.svg 2x",
        "href=\"../other.html?one=1&amp;two=2#ok\"",
        "url('../pic.svg'); color: &#35;abc",
    ] {
        assert!(moved.contains(raw), "{raw}: {moved}");
    }
    assert!(
        refs.contains("href=\"docs/%E6%96%B0%20%E8%A6%8F.html?x#here\"")
            && refs.contains("https://example.org/index.html")
    );
    assert_eq!(css, before[1].replace("pic.svg", "../pic.svg"));
    assert!(!f.root.join("public/docs/新 規.css").exists());
    assert_eq!(files.map(|name| f.text(name)), before);
}

#[test]
fn copy_retains_owned_styles_and_local_label_associations_across_breakpoints() {
    // コンディション：選択対象の子孫間の関連と、範囲外への参照を区別する（Given）
    let f = Fixture::new();
    let css = "[data-og-internal-id='source'] { width: 100px; }\r\n#control { color: red; }\r\n@media (max-width: 800px) {\r\n  [data-og-id=\"field\"], .outside { width: 70px !important; }\r\n}\r\n";
    f.setup(r##"<main><h2 id="outside">情報</h2><div data-og-id="field" data-og-internal-id="source"><label id="caption" for='control'>色</label><input id="control" data-og-id="input" data-og-internal-id="input" aria-labelledby="outside  caption"><a href="#control">選択</a></div></main>"##,css);
    let mut p = f.project();
    let before = f.text("public/index.html");
    let params = [
        ("id", "source"),
        ("position", "after"),
        ("target", "source"),
        ("id-prefix", "copy-"),
    ];
    // 検証内容：子孫を複製し、複製側の基本の幅だけを独立して調整する（When）
    let result = run(&mut p, "node copy", &params);
    let node = &result["insertedNodes"][0];
    let key = node["internalID"].as_str().unwrap();
    assert_eq!(node["id"], "copy-field");
    assert_eq!(node["cssResolvedValues"]["width"], "100px");
    assert_eq!(
        result["insertedNodes"][1]["cssResolvedValues"]["color"],
        "red"
    );
    run(
        &mut p,
        "node style set",
        &[("id", key), ("var", "width"), ("value", "120px")],
    );
    let narrow = run(
        &mut p,
        "node get",
        &[("id", key), ("active-media", "(max-width: 800px)")],
    );
    let html = f.text("public/index.html");
    let after = f.text("public/index.css");
    // 期待値：参照、メディア条件、元の寸法を保ち、重複時は両ファイルとも書き込まない（Then）
    assert_eq!(get(&mut p, key)["cssResolvedValues"]["width"], "120px");
    assert_eq!(get(&mut p, "source")["cssResolvedValues"]["width"], "100px");
    assert_eq!(narrow["node"]["cssResolvedValues"]["width"], "70px");
    assert!(html.starts_with(before.split("</main>").next().unwrap()));
    for raw in [
        "id=\"copy-caption\"",
        "for='copy-control'",
        "href=\"#copy-control\"",
        "aria-labelledby=\"outside  copy-caption\"",
    ] {
        assert!(html.contains(raw), "{raw}: {html}");
    }
    assert_eq!(after.matches(".outside").count(), 1);
    assert_eq!(after.matches('\n').count(), after.matches("\r\n").count());
    assert!(p.execute(&command("node copy", &params)).is_err());
    assert_eq!(f.text("public/index.html"), html);
    assert_eq!(f.text("public/index.css"), after);
}

#[test]
fn inserting_or_moving_rows_keeps_the_indentation_and_the_closing_line() {
    for (end, indent) in [("\r\n", "\t"), ("\n", "  ")] {
        // コンディション：複数行の要素には字下げがあり、親の終了タグが独立した行にある（Given）
        let f = Fixture::new();
        let row = |id: &str| format!("<div data-og-internal-id=\"{id}\">{id}</div>");
        let source = |ids: &[&str]| {
            format!(
                "<main data-og-internal-id=\"root\">{}{end}</main>",
                ids.iter()
                    .map(|id| format!("{end}{indent}{}", row(id)))
                    .collect::<String>()
            )
        };
        f.write("public/index.html", source(&["a", "b"]));
        let mut p = f.project();
        // 検証内容：先頭、末尾、兄弟の前後へ挿入し、その後並びを変える（When）
        for (id, at, anchor) in [
            ("c", "append", "root"),
            ("d", "prepend", "root"),
            ("e", "after", "a"),
            ("f", "before", "b"),
        ] {
            run(
                &mut p,
                "node html insert",
                &[("id", anchor), ("position", at), ("html", &row(id))],
            );
        }
        let inserted = f.text("public/index.html");
        run(
            &mut p,
            "node move",
            &[("id", "a"), ("target", "root"), ("position", "append")],
        );
        // 期待値：単独の CR や空行が増えず既存の字下げに揃う（Then）
        assert_eq!(inserted, source(&["d", "a", "e", "f", "b", "c"]));
        assert_eq!(
            f.text("public/index.html"),
            source(&["d", "e", "f", "b", "c", "a"])
        );
    }
}

#[test]
fn copy_remaps_local_fragments_and_preserves_generated_overrides() {
    // コンディション：id を持つ図形、共有ルール、内外の SVG 参照と URL に似た文字列が混在する（Given）
    let f = Fixture::new();
    let body = r##"<main><figure id="hero" data-og-id="figure" data-og-internal-id="pic">
<svg><defs><linearGradient id="paint"/><clipPath id="clip"/></defs>
<path fill="url(#paint)" clip-path="url(&quot;#clip&quot;)" stroke="url(icons.svg#paint)"
style="filter:url(#outside); --t:'url(#paint)'; mask:url('#clip')"/>
<use href="#paint"/></svg></figure></main>"##;
    let css = "#hero { mask: url( '#clip' ); --t: 'url(#paint)'; /* url(#clip) */ }\r\n#hero:hover { opacity: .5 }\r\n";
    f.setup(body, css);
    f.write(
        "CSS/OpenGraphite.css",
        "main #hero { width: 100px !important; }",
    );
    let mut p = f.project();
    // 検証内容：既存の優先指定を上書きしてから複製し、元の幅を再編集する（When）
    let set = |p: &mut Project, px: &str| {
        run(
            p,
            "node style set",
            &[("id", "pic"), ("var", "width"), ("value", px)],
        )
    };
    set(&mut p, "120px");
    let copied = run(
        &mut p,
        "node copy",
        &[
            ("id", "pic"),
            ("target", "pic"),
            ("position", "after"),
            ("id-prefix", "new-"),
        ],
    );
    let key = copied["insertedNodes"][0]["internalID"].as_str().unwrap();
    set(&mut p, "130px");
    let html = f.text("public/index.html");
    let styles = f.text("public/index.css");
    // 期待値：複製後に内部の URL と優先指定だけを独立させ、引用、コメント、外部参照、改行を保持する（Then）
    assert_eq!(
        get(&mut p, key)["cssResolvedValues"]["width"],
        "120px",
        "{styles}"
    );
    assert_eq!(get(&mut p, "pic")["cssResolvedValues"]["width"], "130px");
    assert!(
        styles.contains(
            "#new-hero { mask: url( '#new-clip' ); --t: 'url(#paint)'; /* url(#clip) */ }"
        )
    );
    assert!(styles.contains("#new-hero:hover { opacity: .5 }"));
    assert_eq!(styles.matches('\n').count(), styles.matches("\r\n").count());
    assert!(html.contains(r##"fill="url(#new-paint)" clip-path="url(&quot;#new-clip&quot;)" stroke="url(icons.svg#paint)""##));
    assert!(
        html.contains(
            r##"style="filter:url(#outside); --t:'url(#paint)'; mask:url('#new-clip')""##
        )
    );
    assert!(html.contains(r##"<use href="#new-paint"/>"##));
}
