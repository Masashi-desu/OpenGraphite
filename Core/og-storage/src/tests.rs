use super::*;

fn fixture() -> (tempfile::TempDir, Workspace, Vec<Change>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir(&root).unwrap();
    let ws = Workspace::with_state(&root, &dir.path().join("state")).unwrap();
    let changes = ["同名.html", "同名.css", "test.ogp"]
        .into_iter()
        .map(|name| {
            let path = root.join(name);
            fs::write(&path, name).unwrap();
            Change::write(&path, format!("{name} edited 🎨")).unwrap()
        })
        .collect();
    (dir, ws, changes)
}

fn assert_original(changes: &[Change]) {
    for c in changes {
        assert_eq!(read_optional(&c.path).unwrap(), c.before)
    }
}

#[test]
fn roundtrip_siblings_create_remove_undo_and_redo() {
    let (_dir, ws, mut changes) = fixture();
    changes.push(Change::write(&ws.root.join("new/icons.svg"), "hello").unwrap());
    changes[2].after = None;
    ws.commit(&changes).unwrap();
    let undo: Vec<_> = changes.iter().map(Change::invert).collect();
    assert_original(&undo);
    ws.commit(&undo).unwrap();
    assert_original(&changes);
    ws.commit(&changes).unwrap();
    assert_original(&undo);
    assert!(!ws.recover().unwrap());
}

#[test]
fn before_and_mid_commit_conflicts_keep_newer_bytes() {
    for stage in [false, true] {
        let (_dir, ws, changes) = fixture();
        if !stage {
            fs::write(&changes[2].path, "external").unwrap();
        }
        let result = ws.commit_checked(&changes, |i| {
            if i == 2 {
                fs::write(&changes[i].path, "external")?;
            }
            Ok(())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_original(&changes[..2]);
        assert_eq!(fs::read_to_string(&changes[2].path).unwrap(), "external");
        assert_eq!(ws.root.read_dir().unwrap().count(), 3);
    }
}

#[test]
fn failed_third_write_rolls_back_both_files() {
    let (_dir, ws, changes) = fixture();
    let result = ws.commit_checked(&changes, |i| {
        if i == 2 {
            Err(io::Error::other("fault"))
        } else {
            Ok(())
        }
    });
    assert!(result.is_err());
    assert_original(&changes);
    assert_eq!(ws.root.read_dir().unwrap().count(), 3);
}

#[test]
fn interrupted_commit_recovers_and_keeps_external_changes() {
    for external in [false, true] {
        let (dir, ws, changes) = fixture();
        let stopped = std::panic::catch_unwind(|| {
            ws.commit_checked(&changes, |i| {
                assert_ne!(i, 2, "simulate interruption before third replace");
                Ok(())
            })
        });
        assert!(stopped.is_err());
        if external {
            fs::write(&changes[0].path, "outside").unwrap();
        }
        let reopened = Workspace::with_state(&ws.root, &dir.path().join("state")).unwrap();
        if external {
            assert_eq!(
                reopened.recover().unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
            assert_eq!(fs::read_to_string(&changes[0].path).unwrap(), "outside");
            assert_original(&changes[1..]);
        } else {
            assert!(reopened.recover().unwrap());
            assert_original(&changes);
        }
        assert!(!reopened.recover().unwrap());
        assert_eq!(ws.root.read_dir().unwrap().count(), 3);
    }
}

#[test]
fn no_op_and_lock_conflict_never_overwrite() {
    let (dir, ws, mut changes) = fixture();
    ws.commit(&[]).unwrap();
    assert!(!ws.state.exists());
    let lock = ws.lock().unwrap();
    assert_eq!(
        ws.commit(&changes).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    drop(lock);
    assert_original(&changes);
    changes[0].path = dir.path().join("outside");
    assert!(ws.commit(&changes).is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path(), ws.root.join("alias")).unwrap();
        assert!(ws.resolve(Path::new("alias/new.html")).is_err());
    }
}

#[cfg(windows)]
#[test]
fn locked_file_keeps_both_files_intact() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_dir, ws, changes) = fixture();
    let locked = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&changes[2].path)
        .unwrap();
    assert!(ws.commit(&changes).is_err());
    drop(locked);
    assert_original(&changes);
}

#[test]
fn repeated_notifications_and_missing_events_are_reconciled_by_content() {
    let (_dir, ws, changes) = fixture();
    let mut m = Monitor::new(ws.root());
    let p = &changes[0].path;
    m.track(p.clone(), hash_file(p).unwrap());
    assert!(m.poll(true).unwrap().is_empty());
    fs::write(p, "change").unwrap();
    assert_eq!(m.poll(true).unwrap(), std::slice::from_ref(p));
    assert!(m.poll(true).unwrap().is_empty());
}

/// 論理名（日本語）: Undo 直前の保存先変更
/// 概要: 別の原稿に差し替わったリンクを履歴が辿らないことを確認する。
#[cfg(unix)]
#[test]
fn undo_rejects_redirected_destination_even_if_bytes_match() {
    // コンディション：編集後のファイルを同一内容の別ファイルへのリンクで置き換える（Given）
    let (_dir, ws, changes) = fixture();
    let mut undo = changes[0].invert();
    undo.path = ws.resolve(&undo.path).unwrap();
    ws.commit(&changes).unwrap();
    let other = ws.root.join("copy.html");
    fs::rename(&undo.path, &other).unwrap();
    std::os::unix::fs::symlink(&other, &undo.path).unwrap();
    // 検証内容：直前の編集を取り消す（When）
    let result = ws.commit(&[undo]);
    // 期待値：見かけ上の内容が同じでも、別のファイルには書き込まない（Then）
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(read_optional(&other).unwrap(), changes[0].after);
}

/// 論理名（日本語）: 保存の準備中に中断した場合の復旧
/// 概要: 他の編集者が作った同内容の新規ファイルは消さず、準備用ファイルだけを清掃する。
#[test]
fn interrupted_staging_keeps_an_independently_created_empty_sheet() {
    // コンディション：HTML の準備直後に中断し、別プロセスが空の CSS を作成する（Given）
    let (_dir, ws, _) = fixture();
    let journal = Journal {
        id: Uuid::new_v4().simple().to_string(),
        records: ["new.html", "new.css"]
            .map(|name| Record {
                path: name.into(),
                before: None,
                after: Some(digest(b"")),
            })
            .into(),
    };
    fs::create_dir_all(&ws.state).unwrap();
    let marker = ws.state.join(STAGING);
    fs::write(&marker, serde_json::to_vec(&journal).unwrap()).unwrap();
    let html = ws.files(&journal, 0).unwrap();
    let css = ws.files(&journal, 1).unwrap();
    fs::write(&html.pending, "").unwrap();
    fs::write(&css.target, "").unwrap();
    // 検証内容：再起動後に未完了の保存を処理する（When）
    let recovered = ws.recover().unwrap();
    // 期待値：置換前の準備ファイルだけが消え、同名・同内容の CSS は残る（Then）
    assert!(recovered && !ws.recover().unwrap());
    assert!(!marker.exists() && !html.pending.exists() && !html.target.exists());
    assert_eq!(fs::read(css.target).unwrap(), b"");
}
