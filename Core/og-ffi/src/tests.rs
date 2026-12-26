use super::*;
use tempfile::tempdir;

fn config(resources: &Path) -> Value {
    json!({"resources":display(resources),"version":"0.1.0","system":"unit"})
}

#[test]
fn releases_valid_and_invalid_responses() {
    let dir = tempdir().unwrap();
    let input = config(dir.path());
    let bytes = serde_json::to_vec(&input).unwrap();
    unsafe {
        let window = og_new(bytes.as_ptr(), bytes.len());
        assert!(!window.is_null());
        for (msg, success) in [
            (br#"{"op":"home"}"#.as_slice(), true),
            (&[0xff], false),
            (b"{", false),
            (&[], false),
            (b"{}", false),
        ] {
            let result = og_call(window, msg.as_ptr(), msg.len());
            let json: Value =
                serde_json::from_slice(slice::from_raw_parts(result.bytes, result.len)).unwrap();
            assert_eq!(json["ok"], success);
            og_free(result);
        }
        og_drop(window);
        og_drop(ptr::null_mut());
        assert!(og_new(ptr::null(), 1).is_null());
    }
}

#[test]
fn unicode_project_and_private_preview_capability() {
    let dir = tempdir().unwrap();
    let support = dir.path().join("利用者");
    let mut host = Window::with_support(&config(dir.path()), support.clone()).unwrap();
    let path = dir.path().join("日本語 🧑‍🎨.ogp");
    let state = host
        .dispatch(&json!({"op":"create","path":display(&path)}))
        .unwrap();
    assert_eq!(state["project"]["name"], "日本語 🧑‍🎨");
    let card = &state["project"]["chapters"][0]["pages"][0]["internalID"];
    let preview = host
        .dispatch(&json!({"op":"preview","card":card,"window":state["window"],"revision":1}))
        .unwrap();
    assert!(text(&preview, "url").starts_with("http://127.0.0.1:"));
    for url in [
        "file:///etc/passwd",
        "https://example.invalid",
        "http://127.0.0.1:80/",
    ] {
        let err = host
            .dispatch(&json!({"op":"engine.render","url":url}))
            .unwrap_err();
        assert!(err.message.contains("URL"));
    }
    let home = host.dispatch(&json!({"op":"close"})).unwrap();
    assert_eq!(home["recent"][0]["path"], state["file"]);
    assert!(
        host.dispatch(&json!({"op":"recent","path":state["file"]}))
            .is_ok()
    );
    assert!(
        host.dispatch(&json!({"op":"recent","path":"wrong.ogp"}))
            .is_err()
    );
}

#[test]
fn help_copies_once_and_never_repairs_over_user_work() {
    let dir = tempdir().unwrap();
    let support = dir.path().join("User");
    let resources = dir.path().join("Resources");
    let source = resources.join("Examples/AppUI");
    fs::create_dir_all(&source).unwrap();
    let mut args = Args::new("project create");
    args.set("root", display(&source));
    args.set("output", display(&source.join("OpenGraphiteUI.ogp")));
    Project::create(&args).unwrap();
    let mut cfg = config(&resources);
    let request = json!({"op":"example","example":"design"});
    let mut window = Window::with_support(&cfg, support.clone()).unwrap();
    let state = window.dispatch(&request).unwrap();
    let project = PathBuf::from(text(&state, "file"));
    let copy = project.parent().unwrap().join("public/index.css");
    fs::write(&copy, ".changed { color: gold; }").unwrap();
    window.dispatch(&request).unwrap();
    assert_eq!(
        fs::read_to_string(&copy).unwrap(),
        ".changed { color: gold; }"
    );
    assert_eq!(
        fs::read_to_string(source.join("public/index.css")).unwrap(),
        ""
    );
    fs::remove_file(&project).unwrap();
    assert!(window.dispatch(&request).is_err());
    assert!(!project.exists());
    cfg["version"] = json!("0.2.0");
    let mut next = Window::with_support(&cfg, support).unwrap();
    assert_ne!(next.dispatch(&request).unwrap()["file"], state["file"]);
    assert_eq!(
        fs::read_to_string(&copy).unwrap(),
        ".changed { color: gold; }"
    );
}
