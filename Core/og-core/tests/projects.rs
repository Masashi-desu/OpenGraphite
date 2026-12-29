//! Exercise the same operation envelopes that both desktop hosts send.
mod common;
use common::*;
use og_core::session::Session;
use serde_json::{Value, json};
use std::fs;

fn apply(f: &Fixture, s: &mut Session, op: Value) -> og_core::Result<Value> {
    f.event(s, "edit", json!({"label":"編集","operations":[op]}))
}
fn group(s: &Session) -> Value {
    s.project.manifest["chapters"][0].clone()
}

/// 論理名（日本語）: 新規作成と取り消し
/// 概要: 同名の CSS と Shadow DOM、特殊文字のエスケープ、依存ファイルの復元を確認する。
#[test]
fn default_document_and_master_can_be_edited_and_undone() {
    // コンディション：新しいプロジェクトにページと部品を1枚ずつ作る（Given）
    let f = Fixture::new();
    let mut s = Session::open(f.project());
    let title = "仕様 & <調整> 🎨 e\u{301}";
    let page = json!({"command":"project page create","options":{"page-id":"new","path":"nested/新規.html","title":title}});
    let master = json!({"command":"project component create","options":{"component-id":"my-badge","path":"_components/my-badge.html","title":title}});
    let bad = json!({"command":"project component create","options":{"component-id":"font-face","path":"bad.html","title":title}});
    // 検証内容：空白のテンプレートにはせず、生成したルートを編集して一括で取り消す（When）
    assert!(apply(&f, &mut s, bad).is_err());
    assert!(!f.root.join("public/bad.html").exists());
    apply(&f, &mut s, page).unwrap();
    apply(&f, &mut s, master).unwrap();
    let id = group(&s)["pages"][1]["internalID"].clone();
    let layers = s.dispatch(&json!({"op":"inspect","card":id})).unwrap();
    let root = &layers["layers"][0]["id"];
    apply(&f,&mut s,json!({"command":"styles","card":id,"edits":[{"id":root,"property":"background","value":"#fffeef"}]})).unwrap();
    // 期待値：生成直後から CSS を編集でき、Undo で今回作成した資源だけが消える（Then）
    assert!(
        f.text("public/nested/新規.html")
            .contains("仕様 &amp; &lt;調整&gt; 🎨 e\u{301}")
    );
    assert!(f.text("public/nested/新規.css").contains("#fffeef"));
    assert!(
        f.text("public/nested/新規.html")
            .contains(r#"href="%E6%96%B0%E8%A6%8F.css""#)
    );
    let source = f.text("public/_components/my-badge.html");
    assert!(source.contains(r#"<my-badge data-og-component="my-badge""#));
    assert!(
        source
            .split("<template>")
            .nth(1)
            .unwrap()
            .contains("my-badge.css")
    );
    assert!(source.contains("<slot></slot>"));
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    for p in [
        "public/_components/my-badge.css",
        "public/nested/新規.html",
        "public/nested/新規.css",
        "public/OpenGraphite.runtime.js",
    ] {
        assert!(!f.root.join(p).exists(), "{p}");
    }
    assert!(f.root.join("public/index.html").is_file());
    f.event(&mut s, "history", json!({"cursor":3})).unwrap();
    assert_eq!(f.text("public/_components/my-badge.html"), source);
}

/// 論理名（日本語）: グループを隠す
/// 概要: 登録とガイドを保持し、復帰できなくなる操作を拒否する。
#[test]
fn hide_restore_and_reject_last_visible_chapter() {
    // コンディション：グループを追加し、一方にガイドを置く（Given）
    let f = Fixture::new();
    let mut s = Session::open(f.project());
    let first = group(&s)["internalID"].clone();
    let data = apply(
        &f,
        &mut s,
        json!({"command":"canvas","segment":"pages","action":"newGroup","value":{"title":"確認"}}),
    )
    .unwrap();
    let next = &data["result"]["group"];
    apply(
        &f,
        &mut s,
        json!({"command":"canvas","action":"add","kind":"guide","segment":"pages","group":first,
        "value":{"position":128,"orientation":"vertical"}}),
    )
    .unwrap();
    let before = fs::read(&f.file).unwrap();
    let visibility = |key: &Value, visible: bool| json!({"command":"canvas","action":"showGroup","segment":"pages","group":key,"value":{"visible":visible}});
    // 検証内容：一方を隠したあと、最後の表示グループを隠したり削除したりする（When）
    apply(&f, &mut s, visibility(&first, false)).unwrap();
    assert!(apply(&f, &mut s, visibility(next, false)).is_err());
    assert!(
        apply(
            &f,
            &mut s,
            json!({"command":"canvas","action":"removeGroup","segment":"pages","group":next})
        )
        .is_err()
    );
    // 期待値：隠したグループだけが復帰し、内容に欠損がない（Then）
    assert_eq!(group(&s)["isSidebarHidden"], true);
    apply(&f, &mut s, visibility(&first, true)).unwrap();
    assert_eq!(group(&s)["guides"][0]["position"], 128);
    assert_eq!(before, fs::read(&f.file).unwrap());
}

/// 論理名（日本語）: 初期ページの重複配置と削除
/// 概要: 同一ページを共有中は削除を拒否し、最後の配置を削除した後も元に戻せる。
#[test]
fn deleting_an_exclusive_document_is_distinct_from_removing_a_placement() {
    // コンディション：同じファイルに寸法の異なる配置と参照を追加する（Given）
    let f = Fixture::new();
    f.setup(BODY, "p{display:block}");
    let mut s = Session::open(f.project());
    let key = group(&s)["pages"][0]["internalID"].clone();
    let group_id = group(&s)["internalID"].clone();
    let reference = format!(
        "ogref:node:{}:{}:heading",
        group_id.as_str().unwrap(),
        key.as_str().unwrap()
    );
    apply(&f,&mut s,json!({"command":"canvas","action":"add","kind":"reference","segment":"pages","group":group_id,
        "value":{"referenceID":reference,"x":200,"y":90,"width":300,"height":200}})).unwrap();
    let before = fs::read(&f.file).unwrap();
    let duplicate = json!({"command":"project page add","options":{"page-id":"mobile","path":"index.html","width":390,"height":844}});
    assert!(apply(&f, &mut s, duplicate.clone()).is_err());
    let mut duplicate = duplicate;
    duplicate["allowDuplicate"] = json!(true);
    apply(&f, &mut s, duplicate).unwrap();
    // 検証内容：共有中の削除を試し、片方を解除してから削除する（When）
    let delete = json!({"command":"project page remove","card":key,"deleteFile":true});
    assert!(apply(&f, &mut s, delete.clone()).is_err());
    let other = group(&s)["pages"][1]["internalID"].clone();
    apply(
        &f,
        &mut s,
        json!({"command":"project page remove","card":other}),
    )
    .unwrap();
    assert_eq!(fs::read(&f.file).unwrap(), before);
    apply(&f, &mut s, delete).unwrap();
    // 期待値：他の配置は破壊されず、参照を含む全変更を一操作で取り消せる（Then）
    assert!(
        !f.root.join("public/index.html").exists() && !f.root.join("public/index.css").exists()
    );
    assert_eq!(group(&s)["references"], json!([]));
    f.event(&mut s, "history", json!({"cursor":3})).unwrap();
    assert!(f.text("public/index.html").contains(BODY));
    assert_eq!(f.text("public/index.css"), "p{display:block}");
    assert_eq!(fs::read(&f.file).unwrap(), before);
}

/// 論理名（日本語）: 履歴の依存関係
/// 概要: 外部保存に依存する変更だけを無効化し、独立した取り消しを維持する。
#[test]
fn external_edits_prune_only_dependent_undo_and_redo_steps() {
    // コンディション：HTML とスタイルを別の操作で変更し、後者だけを取り消す（Given）
    let f = Fixture::new();
    f.setup(BODY, "h1 { color: red; }");
    let mut s = Session::open(f.project());
    let key = group(&s)["pages"][0]["internalID"].clone();
    apply(
        &f,
        &mut s,
        json!({"command":"node text set","card":key,"options":{"id":"heading","value":"変更"}}),
    )
    .unwrap();
    apply(&f,&mut s,json!({"command":"styles","card":key,"edits":[{"id":"heading","property":"color","value":"blue"}]})).unwrap();
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    // 検証内容：外部で CSS を変更した後に HTML だけを取り消す（When）
    f.write("public/index.css", "h1 { color: green; }");
    let state = s.dispatch(&json!({"op":"poll","force":true})).unwrap();
    assert_eq!(state["external"], true);
    assert_eq!(state["history"]["cursor"], 1);
    assert_eq!(state["history"]["entries"].as_array().unwrap().len(), 1);
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：外部 CSS と元の HTML の双方を保持する（Then）
    assert_eq!(f.text("public/index.css"), "h1 { color: green; }");
    assert!(f.text("public/index.html").contains(BODY));
    assert!(
        s.dispatch(&json!({"op":"poll","force":true}))
            .unwrap()
            .is_null()
    );
}

/// 論理名（日本語）: 筆跡のフレーム変更
/// 概要: キャンバス上での移動と伸縮を区別し、筆圧と傾きを保持する。
#[test]
fn ink_coordinates_resize_relative_to_frame_and_undo() {
    // コンディション：筆圧と傾きが異なる二つの点を持つストロークを用意する（Given）
    let f = Fixture::new();
    let mut s = Session::open(f.project());
    let first = group(&s)["internalID"].clone();
    let source = json!({"kind":"ink","frame":{"x":30,"y":80,"width":100,"height":60},
        "strokes":[{"inputDevice":"pen","lineWidth":3,"color":"#ef4522","points":[
        {"x":1,"y":8,"pressure":0.45,"tiltX":0.32},{"x":85,"y":45,"pressure":0.7,"tiltY":-0.3}]}]});
    let add=apply(&f,&mut s,json!({"command":"canvas","action":"add","kind":"annotation","segment":"pages","group":first,
        "value":source})).unwrap();
    let id = &add["result"]["id"];
    let before = fs::read(&f.file).unwrap();
    let change = |frame: Value| {
        json!({"command":"canvas","action":"update","kind":"annotation","segment":"pages",
        "group":first,"id":id,"value":{"frame":frame}})
    };
    // 検証内容：負座標へ移動してから幅を二倍、高さを半分にする（When）
    apply(&f, &mut s, change(json!({"x":-50,"y":-100}))).unwrap();
    assert_eq!(group(&s)["annotations"][0]["strokes"], source["strokes"]);
    apply(&f, &mut s, change(json!({"width":200,"height":30}))).unwrap();
    let item = &group(&s)["annotations"][0];
    // 期待値：ローカル座標だけが変わり、一括 Undo で元のデータが復元される（Then）
    assert_eq!(item["frame"]["x"], -50);
    assert_eq!(
        item["strokes"][0]["points"],
        json!([
            {"x":2,"y":4,"pressure":0.45,"tiltX":0.32},{"x":170,"y":22.5,"pressure":0.7,"tiltY":-0.3}
        ])
    );
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    assert_eq!(before, fs::read(&f.file).unwrap());
}

/// 論理名（日本語）: 参照先を移動・削除しない
/// 概要: 同名 CSS の実体が別のファイルなら原稿と登録を残したまま操作を中止する。
#[cfg(unix)]
#[test]
fn linked_companion_never_moves_or_deletes_the_referenced_file() {
    use std::os::unix::fs::symlink;
    for dest in ["CSS/OpenGraphite.css", "public/another.css"] {
        // コンディション：同名 CSS が共有ファイルまたは別ページのファイルを指す（Given）
        let f = Fixture::new();
        f.write("public/another.css", ".shared { color: blue }");
        let source = f.text(dest);
        let sheet = f.root.join("public/index.css");
        fs::remove_file(&sheet).unwrap();
        symlink(f.root.join(dest), &sheet).unwrap();
        let html = f.text("public/index.html");
        let manifest = fs::read(&f.file).unwrap();
        let mut s = Session::open(f.project());
        // 検証内容：リンクを経由し得る改名と実ファイル削除を試みる（When）
        let moved = apply(
            &f,
            &mut s,
            json!({"command":"project page rename","options":{"page-id":"home","path":"next.html"}}),
        );
        let deleted = apply(
            &f,
            &mut s,
            json!({"command":"project page remove","options":{"page-id":"home"},"deleteFile":true}),
        );
        // 期待値：元ファイル、リンク、登録、履歴のすべてが変化しない（Then）
        assert!(moved.is_err() && deleted.is_err());
        assert!(sheet.is_symlink());
        assert_eq!(f.text(dest), source);
        assert_eq!(f.text("public/index.html"), html);
        assert_eq!(fs::read(&f.file).unwrap(), manifest);
        assert!(!f.root.join("public/next.html").exists());
        assert!(!f.root.join("public/next.css").exists());
        assert_eq!(s.state()["history"]["cursor"], 0);
    }
}

#[cfg(unix)]
#[test]
fn linked_html_and_linked_parent_cannot_redirect_project_edits() {
    use std::os::unix::fs::symlink;

    // コンディション：原稿を開いた後、HTML または移動先の親をリンクに差し替える（Given）
    let f = Fixture::new();
    let manifest = fs::read(&f.file).unwrap();
    let mut s = Session::open(f.project());
    let public = f.root.join("public");
    let html = f.text("public/index.html");
    let css = f.text("public/index.css");
    fs::create_dir(public.join("original")).unwrap();
    symlink("original", public.join("alias")).unwrap();
    // 検証内容：親リンク配下への移動と、別原稿を指す HTML の削除・再読込を試す（When）
    let moved = apply(
        &f,
        &mut s,
        json!({"command":"project page rename","options":{"page-id":"home","path":"alias/new.html"}}),
    );
    assert!(moved.is_err());
    assert!(!public.join("original/new.html").exists());
    assert!(!public.join("original/new.css").exists());
    fs::rename(public.join("index.html"), public.join("other.html")).unwrap();
    f.write("public/other.css", ".protected { color: blue }");
    symlink("other.html", public.join("index.html")).unwrap();
    let opened = og_core::Project::open(&f.file);
    let deleted = apply(
        &f,
        &mut s,
        json!({"command":"project page remove","options":{"page-id":"home"},"deleteFile":true}),
    );
    // 期待値：別原稿と同名 CSS、登録、履歴がすべて保持される（Then）
    assert!(opened.is_err() && deleted.is_err());
    assert!(public.join("index.html").is_symlink());
    assert_eq!(f.text("public/other.html"), html);
    assert_eq!(f.text("public/other.css"), ".protected { color: blue }");
    assert_eq!(f.text("public/index.css"), css);
    assert_eq!(fs::read(&f.file).unwrap(), manifest);
    assert_eq!(s.state()["history"]["cursor"], 0);
}

/// 論理名（日本語）: ノード参照から配置の特定
/// 概要: 同一ファイルを複数回配置したときも参照中のグループと配置で読み書き先を決定する。
#[test]
fn typed_node_targets_require_the_exact_placement() {
    // コンディション：ページの別配置と、同じノード ID を持つ部品を用意する（Given）
    let f = Fixture::new();
    f.setup(BODY, "");
    let mut p = f.project();
    let mut second = p.manifest["chapters"][0]["pages"][0].clone();
    second["id"] = json!("another");
    second["internalID"] = json!("other");
    p.manifest["chapters"][0]["pages"]
        .as_array_mut()
        .unwrap()
        .push(second);
    p.manifest["collections"] = json!([{"internalID":"collection","components":[
        {"id":"comp","internalID":"master","path":"part.html"}
    ]}]);
    f.write("public/part.html", BODY);
    f.write("public/part.css", "");
    let page = p.card("another", false).unwrap();
    let component = p.card("comp", true).unwrap();

    // 検証内容：配置を省略した参照、明示した配置との矛盾、不完全な参照を照合する（When）
    let mut request = og_core::Args::new("node get");
    for card in [page, component] {
        let reference = card.reference(&p, Some("heading"));
        request.set("id", &reference);
        // 期待値：完全な参照だけが一意に解決し、別の配置への書き込みは拒否される（Then）
        assert_eq!(p.target(&request).unwrap(), card);
        assert_eq!(p.query(&request).unwrap()["node"]["reference"], reference);
        let mut conflict = request.clone();
        conflict.command = "node text set".into();
        conflict.set("page-id", "home");
        conflict.set("value", "wrong target");
        assert!(p.edit(&conflict).is_err());
    }
    request.command = "screenshot node".into();
    for id in [
        "heading",
        "ogref:node::other:heading",
        "ogref:node:missing:other:heading",
        "ogref:page:collection:master",
        "ogref:node:collection:master:heading",
        "ogref:component-node:collection:master:",
        "ogref:component-node:collection:master:heading:extra",
    ] {
        request.set("id", id);
        assert!(p.target(&request).is_err(), "{id}");
    }
}
