//! Exercise the read-only origin through a real socket on each platform.
mod common;
use common::*;
use og_core::session::Session;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

fn request(url: &str, method: &str, headers: &str) -> String {
    let (authority, path) = url
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut socket = TcpStream::connect(authority).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    write!(
        socket,
        "{method} /{path} HTTP/1.1\r\nHost: {authority}\r\n{headers}Connection: close\r\n\r\n"
    )
    .unwrap();
    let mut text = String::new();
    socket.read_to_string(&mut text).unwrap();
    text
}
fn get(url: &str) -> String {
    request(url, "GET", "")
}
fn page(f: &Fixture, s: &mut Session, n: usize) -> Value {
    let id = s.project.manifest["chapters"][0]["pages"][n]["internalID"].clone();
    f.event(s, "preview", json!({"card":id,"width":720}))
        .unwrap()
}

/// 論理名（日本語）: 公開ディレクトリ基準のプレビュー
/// 概要: HTML、埋め込み、外部 CSS の URL の解決と原稿の不変性を確認する。
#[test]
fn rooted_urls_and_srcset_are_resolved_only_in_memory() {
    // コンディション：ルート基準と相対指定の画像、data URI、CSS を併用（Given）
    let f = Fixture::new();
    let html = r#"<!doctype html><html><head><base href="/pages/"><link rel="stylesheet" href="/index.css">
<style>body {background: url('/画像.png')}</style></head>
<body><img style="background-image:url(/背景.png)" srcset="data:image/png;base64,AA== 1x, /画像.png 2x, a.png 3x"></body></html>"#;
    let css = "/* url(/fake.png) */ @import '/theme.css'; a {background:url(/背景.png#i)}";
    f.write("public/index.html", html);
    f.write("public/index.css", css);
    f.write("public/theme.css", "@media (width > 5px) {a{color:red}}");
    for name in ["画像.png", "背景.png", "pages/a.png"] {
        f.write(&format!("public/{name}"), "image")
    }
    let mut session = Session::open(f.project());
    // 検証内容：実際の描画用 URL にアクセスする（When）
    let view = page(&f, &mut session, 0);
    let url = view["url"].as_str().unwrap();
    let root = url.strip_suffix("/index.html").unwrap();
    let response = get(url);
    let sheet = get(&format!("{root}/index.css"));
    // 期待値：対象だけに接頭辞が付く。重複読み込みやファイル変更はない（Then）
    assert_eq!(view["diagnostics"], json!([]));
    assert!(response.contains(&format!(
        "data:image/png;base64,AA== 1x, {root}/画像.png 2x, a.png 3x"
    )));
    assert!(response.contains(&format!("url('{root}/画像.png')")));
    assert!(response.contains(&format!("url({root}/背景.png)")));
    assert_eq!(response.matches("rel=\"stylesheet\"").count(), 2);
    assert!(sheet.contains(&format!("/* url(/fake.png) */ @import '{root}/theme.css'")));
    assert!(sheet.contains(&format!("url({root}/背景.png#i)")));
    assert!(get(&format!("{root}/pages/a.png")).ends_with("image"));
    assert_eq!(html, f.text("public/index.html"));
    assert_eq!(css, f.text("public/index.css"));
    assert_eq!(session.state()["history"]["cursor"], 0);
}

/// 論理名（日本語）: プレビューで取得できる資源
/// 概要: セッションごとの読み取り専用範囲と動画の部分取得を確認する。
#[test]
fn capabilities_methods_ranges_and_invalidations() {
    // コンディション：動画と未参照ファイルを同じ場所に置く（Given）
    let f = Fixture::new();
    f.setup(r#"<video src="movie.mp4"></video>"#, "");
    f.write("public/movie.mp4", "0123456789");
    f.write("public/private.json", "secret");
    let mut s = Session::open(f.project());
    let view = page(&f, &mut s, 0);
    let url = view["url"].as_str().unwrap();
    let root = url.strip_suffix("/index.html").unwrap();
    let media = format!("{root}/movie.mp4");
    // 検証内容：別メソッド、範囲、許可されないパス、別セッションを使う（When）
    let html = get(url);
    let part = request(&media, "GET", "Range: bytes=1-4\r\n");
    let suffix = request(&media, "GET", "Range: bytes=-2\r\n");
    let invalid = request(&media, "GET", "Range: bytes=99-\r\n");
    let mut other = Session::open(f.project());
    let second = page(&f, &mut other, 0);
    // 期待値：動画の範囲と有効な URL だけが読める（Then）
    assert!(html.contains("frame-src 'none'") && html.contains("form-action 'none'"));
    assert!(
        part.starts_with("HTTP/1.1 206") && part.contains("bytes 1-4/10") && part.ends_with("1234")
    );
    assert!(suffix.ends_with("89"));
    assert!(invalid.starts_with("HTTP/1.1 416") && invalid.contains("bytes */10"));
    assert!(request(&media, "HEAD", "").ends_with("\r\n\r\n"));
    assert!(request(url, "POST", "").starts_with("HTTP/1.1 404"));
    for file in [
        "private.json",
        "../%E6%97%A5.ogp",
        "%2e%2e/OpenGraphite.ogp",
        "../Client/shell.js",
    ] {
        assert!(get(&format!("{root}/{file}")).starts_with("HTTP/1.1 404"));
    }
    assert!(s.owns_preview(url) && !s.owns_preview(&media));
    assert!(!other.owns_preview(url));
    assert_eq!(view["revision"], second["revision"]);
    assert_ne!(view["url"], second["url"]);
    f.write("public/movie.mp4", "new movie");
    assert!(get(&media).starts_with("HTTP/1.1 409"));
    let result = f.event(&mut s, "poll", json!({"force":true})).unwrap();
    assert_eq!(result["changed"], json!(["public/movie.mp4"]));
    assert!(!s.owns_preview(url));
    assert!(get(url).starts_with("HTTP/1.1 404"));
    assert_ne!(page(&f, &mut s, 0)["revision"], view["revision"]);
}

/// 論理名（日本語）: 欠落資源の監視
/// 概要: 後から追加された画像が必要なプレビューだけを更新する。
#[test]
fn only_dependent_sheets_expire_after_a_new_asset_appears() {
    // コンディション：最初のページだけが未作成の画像を参照する（Given）
    let f = Fixture::new();
    f.setup("<img src=\"missing.png\">", "");
    let mut s = Session::open(f.project());
    f.event(&mut s,"edit",json!({"label":"2 枚目","operations":[
        {"command":"project page create","options":{"page-id":"next","title":"次","path":"next.html"}}]})).unwrap();
    let a = page(&f, &mut s, 0);
    let b = page(&f, &mut s, 1);
    // 検証内容：画像を追加し、通知の取りこぼしと重複を再現する（When）
    f.write("public/missing.png", "png");
    let changed = f.event(&mut s, "poll", json!({"force":true})).unwrap();
    let duplicate = f.event(&mut s, "poll", json!({"force":true})).unwrap();
    // 期待値：欠落が解消し、無関係な文書と履歴は保持される（Then）
    assert_eq!(changed["changed"], json!(["public/missing.png"]));
    assert!(duplicate.is_null());
    assert!(!s.owns_preview(a["url"].as_str().unwrap()));
    assert!(s.owns_preview(b["url"].as_str().unwrap()));
    assert!(!a["diagnostics"].as_array().unwrap().is_empty());
    assert_eq!(page(&f, &mut s, 0)["diagnostics"], json!([]));
    assert_eq!(changed["history"]["cursor"], 1);
    let manual = f.event(&mut s, "reload", json!({})).unwrap();
    assert_eq!(manual["refresh"], true);
    assert_eq!(manual["history"], changed["history"]);
}

/// 論理名（日本語）: ブラウザの並列読み込み
/// 概要: 先行接続が維持されても defer スクリプトを含む全応答を返す。
#[test]
fn parallel_resources_do_not_wait_for_idle_browser_connections() {
    // コンディション：同一ページの CSS とスクリプトを先読みする（Given）
    let f = Fixture::new();
    f.setup("<p>並列</p>", "p { color: green; }");
    for _ in 0..16 {
        let mut s = Session::open(f.project());
        let view = page(&f, &mut s, 0);
        let (authority, path) = view["url"]
            .as_str()
            .unwrap()
            .strip_prefix("http://")
            .unwrap()
            .split_once('/')
            .unwrap();
        // 検証内容：読み終わった接続をクライアントから閉じずに後続資源を読む（When）
        let mut clients = (0..6)
            .map(|_| TcpStream::connect(authority).unwrap())
            .collect::<Vec<_>>();
        for socket in &mut clients {
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            write!(
                socket,
                "GET /{path} HTTP/1.1\r\nHost: {authority}\r\nConnection: keep-alive\r\n\r\n"
            )
            .unwrap();
        }
        // 期待値：全接続でヘッダと本文を読み取れる（Then）
        for socket in &mut clients {
            let mut reader = std::io::BufReader::new(socket);
            let mut len = 0;
            let mut line = String::new();
            loop {
                line.clear();
                assert!(std::io::BufRead::read_line(&mut reader, &mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(size) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                    len = size.trim().parse::<usize>().unwrap();
                }
            }
            assert!(len > 0);
            let mut content = vec![0; len];
            reader.read_exact(&mut content).unwrap();
            assert!(String::from_utf8(content).unwrap().contains("並列"));
        }
    }
}

#[test]
fn each_page_only_grants_its_own_translation_assets() {
    // コンディション：既定の場所に未参照 JSON を置き、別の基準 URL で言語ごとのファイルを参照する（Given）
    let f = Fixture::new();
    f.setup("<p>本文</p>", "");
    f.write("public/locales/ja.json", "private");
    let mut plain = Session::open(f.project());
    let first = page(&f, &mut plain, 0);
    let base = first["url"]
        .as_str()
        .unwrap()
        .strip_suffix("index.html")
        .unwrap();
    assert!(get(&format!("{base}locales/ja.json")).starts_with("HTTP/1.1 404"));
    f.write("public/index.html", r#"<html lang="ja"><head><base href="./assets/"><script src="app.js"></script></head></html>"#);
    f.write("public/assets/app.js", r#"i18n.init({lng: selectedLanguage(), fallbackLng:'ja', backend: { loadPath:'./l10n/{{lng}}/message.json' }})"#);
    for lang in ["ja", "eng", "fr"] {
        f.write(
            &format!("public/assets/l10n/{lang}/message.json"),
            format!(r#"{{"key":"{lang}"}}"#),
        );
    }
    // 検証内容：英語表示のプレビューと、翻訳を使わないページへ同じ URL で問い合わせる（When）
    let mut s = Session::open(f.project());
    let id = s.project.manifest["chapters"][0]["pages"][0]["internalID"].clone();
    let view = f
        .event(
            &mut s,
            "preview",
            json!({"card":id,"context":{"fieldMocks":{"selectedLanguage":"fr"}},"language":"eng"}),
        )
        .unwrap();
    let base = view["url"]
        .as_str()
        .unwrap()
        .strip_suffix("index.html")
        .unwrap();
    let load = |lang: &str| get(&format!("{base}assets/l10n/{lang}/message.json"));
    // 期待値：選択中とフォールバックの JSON だけが読める（Then）
    assert_eq!(view["diagnostics"], json!([]));
    for lang in ["ja", "eng"] {
        assert!(load(lang).ends_with(&format!(r#"{{"key":"{lang}"}}"#)))
    }
    assert!(load("fr").starts_with("HTTP/1.1 404"));
    assert!(get(&format!("{base}locales/ja.json")).starts_with("HTTP/1.1 404"));
}

/// 論理名（日本語）: ファイル名とリンクの対応
/// 概要: 予約文字を含む原稿と部品の参照が、同じファイルを一度だけエンコードして指すことを確認する。
#[test]
fn generated_links_load_the_named_page_and_component_styles() {
    // コンディション：ファイル名に日本語、空白、#、エンコード済みのように見える %23 を含める（Given）
    let f = Fixture::new();
    let mut session = Session::open(f.project());
    let operations = json!([
        {"command":"project page create","options":{"page-id":"art","path":"作 品#%23.html","title":"絵",
            "body-html":"<main data-og-internal-id=\"root\"></main>"}},
        {"command":"project component create","options":{"component-id":"my-icon","path":"素材/印 #%23.html","title":"部品"}}
    ]);
    // 検証内容：新しいページに部品を置いてプレビューを開き、同名 CSS の取得まで確認する（When）
    let state = f
        .event(&mut session, "edit", json!({"operations":operations}))
        .unwrap();
    let card = &state["project"]["chapters"][0]["pages"][1];
    let master = &state["project"]["collections"][0]["components"][0];
    let insert = json!({"command":"node component insert","card":card["internalID"],"options":{
        "master":master["internalID"],"component":"my-icon","id":"root","position":"append"}});
    f.event(&mut session, "edit", json!({"operations":[insert]}))
        .unwrap();
    let preview = page(&f, &mut session, 1);
    let url = preview["url"].as_str().unwrap();
    let doc = get(url);
    let source = f.text("public/作 品#%23.html");
    // 期待値：登録は元の名前、HTML と配信 URL は同じエスケープで、別名の資源は参照しない（Then）
    assert_eq!(card["path"], "作 品#%23.html");
    assert_eq!(preview["diagnostics"], json!([]));
    const PAGE: &str = "%E4%BD%9C%20%E5%93%81%23%2523";
    const COMPONENT: &str = "%E7%B4%A0%E6%9D%90/%E5%8D%B0%20%23%2523";
    let root = url.strip_suffix(&format!("{PAGE}.html")).unwrap();
    assert!(source.contains(&format!("{COMPONENT}.html")));
    let alias = format!("{root}{}%2Ecss", COMPONENT.to_ascii_lowercase());
    assert!(get(&alias).starts_with("HTTP/1.1 200"));
    for path in [
        COMPONENT.replace('/', "%2F"),
        COMPONENT.replace('/', "%5c"),
        format!("%2e/{COMPONENT}"),
        "%FF".into(),
    ] {
        assert!(get(&format!("{root}{path}.css")).starts_with("HTTP/1.1 404"));
    }
    for name in [PAGE, COMPONENT] {
        let relative = format!("{name}.css");
        assert!(source.contains(&relative) && doc.contains(&relative));
        assert!(get(&format!("{root}{relative}")).starts_with("HTTP/1.1 200"));
    }
    assert!(
        get(&format!("{root}{}.css", PAGE.replace("%2523", "%23"))).starts_with("HTTP/1.1 404")
    );
}
