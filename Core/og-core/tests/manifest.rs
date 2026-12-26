mod common;
use common::*;
use og_core::{Args, Project, display, session::Session};
use serde_json::{Value, json};
use std::fs;

/// 論理名（日本語）: 現行の .ogp 契約
/// 概要: 不完全なマニフェストを読み込み時に自動で書き換えないことを確認する。
#[test]
fn reject_invalid_identities_and_frames_without_rewriting() {
    // コンディション：正常なプロジェクトから異なる種類の不正データを作る（Given）
    let f = Fixture::new();
    let initial = f.project().manifest;
    let page = initial["chapters"][0]["pages"][0].clone();
    let path = "chapters/0/pages/0";
    for (field, value) in [
        ("internalID", Value::Null),
        ("internalID", json!("wrong:id")),
        ("internalID", initial["chapters"][0]["internalID"].clone()),
        ("canvas", json!("unsupported")),
        ("canvas/width", json!(0)),
        ("canvas/height", json!(1e20)),
        ("canvas/x", json!("2")),
    ] {
        let mut invalid = initial.clone();
        *invalid.pointer_mut(&format!("/{path}/{field}")).unwrap() = value;
        let bytes = serde_json::to_vec(&invalid).unwrap();
        fs::write(&f.file, &bytes).unwrap();
        // 検証内容：不足を補完しないで開く（When）
        let result = Project::open(&f.file);
        // 期待値：読み込みは失敗し原本が変わらない（Then）
        assert!(result.is_err(), "{field}");
        assert_eq!(fs::read(&f.file).unwrap(), bytes);
    }
    let mut root = initial;
    root.as_object_mut().unwrap().remove("chapters");
    root["pages"] = json!([page]);
    fs::write(&f.file, root.to_string()).unwrap();
    assert!(Project::open(&f.file).is_err());
}

/// 論理名（日本語）: 読み込みと書き込みの分離
/// 概要: 表示時に原稿の改行や文字表現を変えず、未管理のメタデータを保持する。
#[test]
fn preserve_unknown_fields_and_unicode_across_history() {
    // コンディション：未知キーと合成文字を含む CRLF のプロジェクト（Given）
    let f = Fixture::new();
    let mut data = f.project().manifest;
    data["external"] = json!({"revision":"e\u{301}📐","choices":[false,0,{},null]});
    data["chapters"][0]["pages"][0]["external"] = json!({"designer":"担当 A"});
    let src = serde_json::to_string_pretty(&data)
        .unwrap()
        .replace('\n', "\r\n");
    fs::write(&f.file, &src).unwrap();
    let mut s = Session::open(f.project());
    let group = &data["chapters"][0];
    let page = &group["pages"][0];
    // 検証内容：読み込み、表示、幅の変更、取り消しとやり直し（When）
    s.project.inspect().unwrap();
    s.project.validate().unwrap();
    assert_eq!(fs::read_to_string(&f.file).unwrap(), src);
    f.event(
        &mut s,
        "edit",
        json!({"operations":[{"command":"canvas","segment":"pages","group":group["internalID"],
        "action":"updateCard","id":page["internalID"],"value":{"width":391}}]}),
    )
    .unwrap();
    let next = f.project().manifest;
    f.event(&mut s, "history", json!({"cursor":0})).unwrap();
    // 期待値：Undo はバイト一致、Redo は幅以外が JSON として同一（Then）
    assert_eq!(fs::read_to_string(&f.file).unwrap(), src);
    f.event(&mut s, "history", json!({"cursor":1})).unwrap();
    data["chapters"][0]["pages"][0]["canvas"]["width"] = json!(391);
    assert_eq!(next, data);
    assert_eq!(f.project().manifest, data);
}

/// 論理名（日本語）: 既存 Web 作業ディレクトリの登録
/// 概要: .ogp の配置先と HTML 正本のディレクトリを独立させる。
#[test]
fn existing_public_is_not_replaced_or_auto_registered() {
    // コンディション：ファイル作成先とプロジェクトの基準が異なる（Given）
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().canonicalize().unwrap();
    let root = dir.join("web");
    let file = dir.join("設計.ogp");
    let html = root.join("public/index.html");
    fs::create_dir_all(html.parent().unwrap()).unwrap();
    fs::write(&html, "<p>使い続ける</p>").unwrap();
    let mut args = Args::new("project create");
    args.set("root", display(&root));
    args.set("output", display(&file));
    // 検証内容：作成して再度同じファイル名で作成を試行（When）
    let project = Project::create(&args).unwrap();
    let original = fs::read(&file).unwrap();
    let second = Project::create(&args);
    // 期待値：ページは未登録、共有 CSS だけを作成し、既存の2ファイルは変わらない（Then）
    assert_eq!(project.manifest["repositoryRoot"], "web");
    assert!(project.cards().is_empty());
    assert!(project.library.is_file());
    assert_eq!(fs::read_to_string(&html).unwrap(), "<p>使い続ける</p>");
    assert!(second.is_err());
    assert_eq!(fs::read(&file).unwrap(), original);
}
