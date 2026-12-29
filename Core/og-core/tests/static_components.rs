mod common;

use common::Fixture;

/// 論理名（日本語）: インスタンスの属性を静的出力へ引き継ぐ
/// 概要: ページ側のセレクター、アクセシビリティ、空の属性と部品の識別情報を保つ。
#[test]
fn static_host_uses_the_attributes_of_each_instance() {
    // コンディション：同じ部品を別々のクラスと状態で使う（Given）
    let f = Fixture::new();
    let master = r#"<sample-card data-og-component="card" data-og-id="master" data-og-internal-id="original" class="default" variant="large" part="root" style="padding: 1px;"><template><slot></slot></template></sample-card>"#;
    f.write("public/_components/card.html", master);
    f.setup(
        r#"<link rel="opengraphite-components" href="_components/card.html">
<og-instance data-og-component="card" data-og-id="first" data-og-internal-id="item" id="intro" class="docs-code-viewer" aria-label="A &amp; B" lang="ja" data-view="inline" variant="" style="padding: 2px" slot="lead">本文</og-instance>
<og-instance data-og-component="card" data-og-id="second" hidden aria-expanded="false">詳細</og-instance>"#,
        ".docs-code-viewer { color: white; }",
    );
    let source = f.text("public/index.html");

    // 検証内容：ページと部品を静的 HTML に展開する（When）
    f.project().build(&f.root.join("site"), false).unwrap();
    let output = f.text("site/index.html");
    let cards: Vec<_> = output.split("<sample-card ").skip(1).collect();

    // 期待値：各属性はそのホストだけに適用され、元の HTML は変わらない（Then）
    assert_eq!(cards.len(), 2);
    for pair in [
        r#"id="intro""#,
        r#"class="docs-code-viewer""#,
        r#"aria-label="A &amp; B""#,
        r#"lang="ja""#,
        r#"data-view="inline""#,
        r#"variant="""#,
        r#"style="padding: 1px; padding: 2px""#,
        r#"slot="lead""#,
        r#"part="root""#,
        r#"data-og-id="first""#,
        r#"data-og-internal-id="original""#,
    ] {
        assert!(cards[0].contains(pair), "{pair} missing from {}", cards[0]);
    }
    assert!(!cards[0].contains("hidden"));
    assert!(!cards[0].contains("default"));
    assert!(cards[1].contains(" hidden"));
    assert!(cards[1].contains(r#"aria-expanded="false""#));
    assert!(cards[1].contains(r#"class="default" variant="large""#));
    assert!(!cards[1].contains("intro"));
    assert_eq!(source, f.text("public/index.html"));
    assert_eq!(master, f.text("public/_components/card.html"));
}

/// 論理名（日本語）: 部品とインスタンスの相対 URL
/// 概要: インスタンスが指定した URL はページ基準、部品に残った URL は部品基準で解決する。
#[test]
fn instance_urls_and_master_urls_keep_their_own_base_directory() {
    // コンディション：ホストと部品の内部で異なる階層の画像を使う（Given）
    let f = Fixture::new();
    f.write("public/page.svg", "<svg/>");
    f.write("public/_components/art/icon.svg", "<svg/>");
    f.write("public/_components/card.html", r#"<sample-card data-og-component="card" href="art/icon.svg#default"><template><img src="art/icon.svg?size=24#mark"></template></sample-card>"#);
    f.setup(
        r#"<link rel="opengraphite-components" href="_components/card.html">
<og-instance data-og-component="card" href="page.svg?x=1&amp;y=2#local"></og-instance>
<og-instance data-og-component="card"></og-instance>"#,
        "",
    );

    // 検証内容：上書きする場合と既定 URL を使う場合を一緒に展開する（When）
    f.project().build(&f.root.join("site"), false).unwrap();
    let output = f.text("site/index.html");

    // 期待値：ページの指定を二重に書き換えず、既定値と子要素だけを再解決する（Then）
    assert_eq!(
        output
            .matches(r#"href="page.svg?x=1&amp;y=2#local""#)
            .count(),
        1,
        "{output}"
    );
    assert_eq!(
        output.matches("_components/art/icon.svg#default").count(),
        1,
        "{output}"
    );
    assert_eq!(
        output
            .matches("_components/art/icon.svg?size=24#mark")
            .count(),
        2,
        "{output}"
    );
}

/// 論理名（日本語）: スロットで同じ部品を再利用する
/// 概要: 呼び出し側が有限個の部品を重ねてもマスターの循環とは判定しない。
#[test]
fn slotted_instances_can_reuse_their_host_master() {
    // コンディション：ページ側で同じカードを名前付きスロットに渡す（Given）
    let f = Fixture::new();
    f.write(
        "public/_components/card.html",
        r#"<my-card data-og-component="card"><template><slot name="detail"></slot><slot></slot></template></my-card>"#,
    );
    let link = r#"<link rel="opengraphite-components" href="_components/card.html">"#;
    let child = r#"<og-instance data-og-component="card" slot="detail">詳細</og-instance>"#;
    f.setup(
        &format!(r#"{link}<og-instance data-og-component="card">概要{child}</og-instance>"#),
        "",
    );

    // 検証内容：同じページを検証してから書き出す（When）
    let project = f.project();
    let check = project.validate().unwrap();
    assert_eq!(check["valid"], true, "{check}");
    project.build(&f.root.join("site"), false).unwrap();
    let output = f.text("site/index.html");

    // 期待値：両方のホストとスロットの内容、順序が保たれる（Then）
    assert_eq!(output.matches("<my-card ").count(), 2);
    assert!(output.contains(r#"概要<my-card data-og-component="card" slot="detail">"#));
    assert!(output.contains("詳細</my-card></my-card>"));
    assert!(!output.contains("<og-instance"));
}

/// 論理名（日本語）: スロットを経由する循環と深さの制限
/// 概要: マスター自身への参照と、過剰な入れ子は引き続き拒否する。
#[test]
fn slot_content_keeps_its_authors_cycle_and_depth_guards() {
    // コンディション：別の部品のスロットを介して自分を参照するマスターを作る（Given）
    let f = Fixture::new();
    let start = r#"<og-instance data-og-component="box">"#;
    let end = "</og-instance>";
    let card = r#"<og-instance data-og-component="card"></og-instance>"#;
    let link = r#"<link rel="opengraphite-components" href="_components/cards.html">"#;
    f.write(
        "public/_components/cards.html",
        format!(
            r#"<my-box data-og-component="box"><template><slot></slot></template></my-box>
<my-card data-og-component="card"><template>{start}{card}{end}</template></my-card>"#
        ),
    );

    // 検証内容：マスターが循環するページと深さの制限を超えるページを検証する（When）
    for body in [
        card.to_owned(),
        format!("{}{}", start.repeat(33), end.repeat(33)),
    ] {
        f.setup(&format!("{link}{body}"), "");
        let check = f.project().validate().unwrap();

        // 期待値：どちらも展開する前に停止し、原因を診断する（Then）
        assert_eq!(check["valid"], false);
        assert_eq!(
            check["diagnostics"][0]["code"], "component-expansion-cycle",
            "{check}"
        );
    }
}

/// 論理名（日本語）: 書き出し前の部品参照の検証
/// 概要: マスターの未指定、読み取り失敗と循環を静的出力と同じ診断で返す。
#[test]
fn validation_checks_component_expansion_without_writing() {
    // コンディション：リンクの欠落、存在しない原稿、マスターの自己参照（Given）
    let f = Fixture::new();
    let instance = r#"<og-instance data-og-component="card"></og-instance>"#;
    f.write(
        "public/_components/recursive.html",
        format!(r#"<my-card data-og-component="card"><template>{instance}</template></my-card>"#),
    );
    for (link, code) in [
        ("", "missing-component-master"),
        (
            r#"<link rel="opengraphite-components" href="_components/absent.html">"#,
            "component-build-failed",
        ),
        (
            r#"<link rel="opengraphite-components" href="_components/recursive.html">"#,
            "component-expansion-cycle",
        ),
    ] {
        f.setup(&format!("{link}{instance}"), "");
        let source = f.text("public/index.html");
        let project = f.project();

        // 検証内容：同じ原稿でプロジェクトの検証と静的出力を試す（When）
        let check = project.validate().unwrap();
        let dest = f.root.join("output");
        let failure = project.build(&dest, false).unwrap_err().result.unwrap();

        // 期待値：原因と対象が一致し、どちらも原稿や出力先を変更しない（Then）
        assert_eq!(check["valid"], false);
        assert_eq!(check["diagnostics"][0]["code"], code, "{check}");
        assert_eq!(check["diagnostics"], failure["diagnostics"]);
        assert!(!dest.exists());
        assert_eq!(source, f.text("public/index.html"));
    }
}
