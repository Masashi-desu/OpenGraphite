//! Exercise the public command API against source files, including spellings
//! that a DOM serializer or a plain search-and-replace would change.
mod common;
use common::*;
use og_core::Project;
use serde_json::{Value, json};

fn request(project: &mut Project, cmd: &str, params: &[(&str, &str)]) -> Value {
    project.execute(&command(cmd, params)).unwrap().data
}

fn nodes(f: &Fixture) -> Vec<Value> {
    f.project().query(&command("page graph", &[])).unwrap()["nodes"]
        .as_array()
        .unwrap()
        .to_vec()
}

#[test]
fn ambiguous_attributes_and_identities_do_not_create_stable_references() {
    // コンディション：同名属性、空白だけが異なる重複、未確定の文字参照を含む（Given）
    let f = Fixture::new();
    f.setup(
        r#"<main ID="first" id="ignored" CLASS="active" class="ignored">
        <p data-og-id="valid" data-og-internal-id="first&amp;second">🧑‍🎨</p>
        <p data-og-id="a" data-og-internal-id="x">A</p>
        <p data-og-id=" a " data-og-internal-id=" x ">B</p>
        <span id="bad&copy" data-og-internal-id="bad&copy">C</span>
    </main>"#,
        "",
    );
    let before = f.text("public/index.html");
    // 検証内容：同じ入力から診断と要素の参照状態を読む（When）
    let mut project = f.project();
    let graph = project.query(&command("page graph", &[])).unwrap();
    let list = graph["nodes"].as_array().unwrap();
    let bad = project.execute(&command("node text set", &[("id", "x"), ("value", "new")]));
    // 期待値：確定した ID だけが安定し、重複する操作は書き込みを拒否する（Then）
    let root = list.iter().find(|n| n["tagName"] == "main").unwrap();
    assert_eq!(root["attributes"], json!({"id":"first","class":"active"}));
    assert_eq!(
        list.iter()
            .filter(|n| n["referenceStability"] == "stable")
            .count(),
        1
    );
    assert!(
        list.iter()
            .any(|n| n["internalID"] == "first&second" && n["referenceStability"] == "stable")
    );
    assert!(list.last().unwrap()["locator"]["selector"].is_null());
    let codes = graph["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        codes,
        [
            "unresolved-data-og-internal-id-character-reference",
            "duplicate-data-og-id",
            "duplicate-data-og-internal-id"
        ]
    );
    assert!(bad.is_err());
    assert_eq!(f.text("public/index.html"), before);
}

#[test]
fn inline_style_changes_retain_raw_quotes_comments_and_character_references() {
    // コンディション：宣言どうしの境界を数値参照、文字参照、エスケープで表す（Given）
    for style in [
        r#"--a:&quot;🎨&semi;a&quot;&semi;color&colon;red&semi;background:blue"#,
        r#"--raw:before&#92;&#59;after&#59;c&#111;lor&#58;red&#59;"#,
        r#"content:&quot;a\&quot;;b&quot;; /* 🎨 ; */ color : red &excl;important;color:blue"#,
        r#"--theme:{color:a; background:blue}; &Tab;co\lor&Tab;&colon;&Tab;red&NewLine;&semi;"#,
        r#"background-image:url(&quot;data:image/svg+xml;utf8,<svg></svg>&quot;);color:red"#,
    ] {
        let f = Fixture::new();
        f.setup(&format!(r#"<main title='&#169; &copy;' data-og-internal-id="target" style = "{style}">🖌</main>"#),"");
        let before = f.text("public/index.html");
        // 検証内容：色だけを変更し、同じ値を指定してから戻す（When）
        let mut p = f.project();
        let set = |p: &mut Project, value: &str| {
            request(
                p,
                "node style set",
                &[("id", "target"), ("var", "color"), ("value", value)],
            )
        };
        let result = set(&mut p, "green");
        // 期待値：色以外の生バイトは変化せず、同値指定では保存しない（Then）
        assert_eq!(result["updated"], true, "{style}");
        assert_eq!(
            f.text("public/index.html"),
            before.replace("red", "green"),
            "{style}"
        );
        assert_eq!(set(&mut p, "green")["updated"], false);
        set(&mut p, "red");
        assert_eq!(f.text("public/index.html"), before);
        assert_eq!(f.text("public/index.css"), "");
    }
}

#[test]
fn unquoted_values_bare_and_duplicate_attributes_are_edited_in_place() {
    // コンディション：引用符なし、重複、末尾のスラッシュを使う（Given）
    let f = Fixture::new();
    f.setup(r#"<main data-og-internal-id=m role=first hidden STYLE=color:red; data-og-locked=true DATA-OG-LOCKED='false'>
        <img src=/photos/ data-og-internal-id=pic data-extra=/keep/></main>"#,"");
    let original = f.text("public/index.html");
    let mut p = f.project();
    // 検証内容：属性の追加・削除、空文字、空白を含む色に変更する（When）
    request(
        &mut p,
        "node attr set",
        &[("id", "m"), ("name", "role"), ("value", "banner")],
    );
    request(
        &mut p,
        "node attr remove",
        &[("id", "m"), ("name", "data-og-locked")],
    );
    request(
        &mut p,
        "node attr set",
        &[("id", "pic"), ("name", "alt"), ("value", "")],
    );
    request(
        &mut p,
        "node style set",
        &[("id", "m"), ("var", "color"), ("value", "rgb(5, 6, 7)")],
    );
    // 期待値：無関係な slash と bare 属性を保ち、必要な箇所にだけ引用符を付ける（Then）
    assert_eq!(
        f.text("public/index.html"),
        original
            .replace("role=first", "role=banner")
            .replace(" data-og-locked=true DATA-OG-LOCKED='false'", "")
            .replace("data-extra=/keep/>", "data-extra=/keep/ alt=\"\">")
            .replace("STYLE=color:red;", "STYLE=\"color:rgb(5, 6, 7);\"")
    );
}

#[test]
fn omitted_end_tags_preserve_authored_parents_and_light_dom_base() {
    // コンディション：head、caption、colgroup、テーブルセルの終了を省略する（Given）
    let f = Fixture::new();
    f.write("public/index.html",r#"<!doctype html><html><head><title>Title</title>
        <!-- <base href="wrong/"> --><template><base href="wrong/"></template>
        <base target="_blank"><BASE href="styles/"><base href="wrong/">
        <link rel="stylesheet" href="theme.css"><main id="body"><p>A<em>B<div>C</div>
        <ol><li><em>X<li>Y</ol><table><caption>表<colgroup><col><thead><tr><th>A<th>B<tbody><tr><td>1<td>2</table>
        </main></html>"#);
    f.write("public/styles/theme.css", "main{width:328px}");
    let original = f.text("public/index.html");
    // 検証内容：省略を補完した結果をグラフで確認する（When）
    let list = nodes(&f);
    let find = |tag: &str| list.iter().find(|n| n["tagName"] == tag).unwrap();
    // 期待値：無効な base を使わず、隣接する要素が誤って入れ子にならない（Then）
    assert_eq!(find("main")["parentReference"], find("html")["reference"]);
    assert_eq!(find("main")["cssVariables"]["width"], "328px");
    for (tag, parent) in [
        ("div", "main"),
        ("li", "ol"),
        ("thead", "table"),
        ("colgroup", "table"),
        ("tbody", "table"),
    ] {
        for n in list.iter().filter(|n| n["tagName"] == tag) {
            assert_eq!(n["parentReference"], find(parent)["reference"], "{tag}");
        }
    }
    assert_eq!(find("caption")["textContent"], "表");
    assert_eq!(f.text("public/index.html"), original);
}

#[test]
fn implicit_parents_affect_cascade_without_changing_authored_indices() {
    // コンディション：文書とテーブルのセクションを明示・省略する（Given）
    for explicit in [false, true] {
        let f = Fixture::new();
        let css = r#":root { --tone: rgb(12, 34, 56); }
           body main { color: var(--tone) }
           html > body > main:first-child { background: red }
           table > col { width: 1px }
           table > colgroup > col { width: 42px }
           table > tr { color: black }
           table > tbody > tr:first-child { color: green }
           tbody > tr + tr { color: orange }"#;
        let cols = "<col id='col'>";
        let rows = "<tr id='row'><td id='cell'>A</td></tr><tr id='next'><td>B</td></tr>";
        let section = |name: &str, content: &str| {
            if explicit {
                format!("<{name}>{content}</{name}>")
            } else {
                content.to_string()
            }
        };
        let body = format!(
            "<main id='app'><table id='metrics'>{}{}</table></main>",
            section("colgroup", cols),
            section("tbody", rows)
        );
        let input = format!(
            "<!doctype html>{}",
            section(
                "html",
                &format!(
                    "{}{}",
                    section("head", "<title>表</title>"),
                    section("body", &body)
                )
            )
        );
        f.write("public/index.html", &input);
        f.write("public/index.css", css);
        // 検証内容：ブラウザ相当の木で継承とセレクタ一致を計算する（When）
        let list = nodes(&f);
        let node = |id: &str| list.iter().find(|n| n["attributes"]["id"] == id).unwrap();
        // 期待値：元のレイヤーを保ったまま、通常の CSS と同じ値が返る（Then）
        assert_eq!(list.len(), if explicit { 13 } else { 8 });
        assert_eq!(node("app")["cssResolvedValues"]["color"], "rgb(12, 34, 56)");
        assert_eq!(node("app")["cssVariables"]["background"], "red");
        assert_eq!(node("col")["cssVariables"]["width"], "42px");
        assert_eq!(
            node("col")["cssSourceTrace"]["width"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(node("cell")["cssResolvedValues"]["color"], "green");
        assert_eq!(node("next")["cssResolvedValues"]["color"], "orange");
        if !explicit {
            assert_eq!(node("row")["parentReference"], node("metrics")["reference"])
        }
        assert_eq!(f.text("public/index.html"), input);
    }
}

#[test]
fn media_contexts_and_shared_winners_have_one_safe_write_location() {
    // コンディション：共有 CSS に幅の指定と media 内の優先指定がある（Given）
    let f = Fixture::new();
    f.setup(
        r#"<main><p class=card data-og-internal-id="text">Body</p><p class=card>Other</p></main>"#,
        "/* 🪴 */\n.card { width: 20px; }\n",
    );
    let authored = "(MIN-WIDTH:500px)/**/and(400px<WIDTH<=1000px),PRINT";
    let canonical = "(min-width: 500px) and (400px < width <= 1000px), print";
    let shared =
        format!(".card {{width: 50px}}\n@media {authored} {{ .card {{width: 91px !important}} }}");
    f.write("CSS/OpenGraphite.css", &shared);
    let mut p = f.project();
    let mut query = command("page graph", &[]);
    query.options.insert(
        "active-media".into(),
        vec![authored.into(), canonical.into(), String::new()],
    );
    // 検証内容：条件を正規化し、同値指定と変更を繰り返す（When）
    let graph = p.query(&query).unwrap();
    let change = |p: &mut Project, value: &str| {
        request(
            p,
            "node style set",
            &[
                ("id", "text"),
                ("var", "width"),
                ("value", value),
                ("active-media", canonical),
            ],
        )
    };
    assert_eq!(graph["activeMediaQueries"], json!([canonical]));
    assert_eq!(change(&mut p, "91px")["updated"], false);
    assert_eq!(change(&mut p, "116px")["updated"], true);
    assert_eq!(change(&mut p, "116px")["updated"], false);
    // 期待値：共有 CSS と兄弟を保ち、同じ条件のローカル宣言だけを追加する（Then）
    let graph = p.query(&query).unwrap();
    let widths = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["tagName"] == "p")
        .map(|n| n["cssResolvedValues"]["width"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(widths, ["116px", "91px"]);
    assert_eq!(f.text("CSS/OpenGraphite.css"), shared);
    assert_eq!(
        f.text("public/index.css")
            .matches("116px !important")
            .count(),
        1
    );
    assert!(
        f.text("public/index.css")
            .starts_with("/* 🪴 */\n.card { width: 20px; }\n")
    );
}

#[test]
fn invalid_values_are_excluded_and_ambiguous_sources_are_never_rewritten() {
    // コンディション：宣言の不正、変数展開後の不正、条件と読み込み元の不確定を区別する（Given）
    for (css, display) in [
        ("p{display:grid;display:broken}", "grid"),
        (
            "p{display:flex;--flow:column nonsense;flex-flow:var(--flow)}",
            "flex",
        ),
        (
            "p{display:block}@supports (display:grid){p{display:grid}}",
            "block",
        ),
        (
            "@import 'theme.css';@layer a{p{display:flex}}p{display:grid}",
            "grid",
        ),
        ("p { color: red; /* incomplete", "block"),
    ] {
        let f = Fixture::new();
        f.setup(r#"<main><p data-og-internal-id="p">本文</p></main>"#, css);
        let html = f.text("public/index.html");
        let mut p = f.project();
        // 検証内容：表示値を求め、この状態での編集を試す（When）
        let n = request(&mut p, "node get", &[("id", "p")])["node"].clone();
        let result = p.execute(&command(
            "node style set",
            &[("id", "p"), ("var", "width"), ("value", "55px")],
        ));
        // 期待値：安全に判定できる値だけ表示し、曖昧な宣言の上書きを防ぐ（Then）
        assert_eq!(n["cssResolvedValues"]["display"], display, "{css}");
        assert_eq!(n["cssResolvedValues"]["flex-direction"], "row");
        assert_eq!(n["hasIncompleteCSSProvenance"], true);
        assert!(result.is_err(), "{css}");
        assert_eq!(f.text("public/index.html"), html);
        assert_eq!(f.text("public/index.css"), css);
    }
}
