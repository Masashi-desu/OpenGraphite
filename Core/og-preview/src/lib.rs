//! Optional verification engines. Reading the catalog does not launch a process,
//! access the network, create a profile, or depend on a developer installation.
use og_core::{Failure, Result, display, text};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

mod controller;
mod packs;
mod process;
mod worker;
pub use controller::Controller;
pub use packs::Catalog;
pub use worker::Worker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    WebKit,
    Chromium,
}
impl Engine {
    pub fn parse(key: &str) -> Result<Self> {
        match key {
            "webkit" => Ok(Self::WebKit),
            "chromium" => Ok(Self::Chromium),
            _ => Err(Failure::usage(
                "検証用エンジンは webkit または chromium を指定してください。",
            )),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::WebKit => "webkit",
            Self::Chromium => "chromium",
        }
    }
}

#[derive(Default, Clone)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Acquire) {
            Err("操作を中断しました。".into())
        } else {
            Ok(())
        }
    }
}

/// Run the platform's small WebView capture target. Input and output travel on
/// inherited pipes and never contain arbitrary browser launch arguments.
pub fn system_capture(input: &Value) -> Result<Value> {
    let path = std::env::current_exe()?.with_file_name(if cfg!(windows) {
        "ogcapture.exe"
    } else {
        "ogcapture"
    });
    if !path.is_file() {
        return Err(
            "システム表示用の ogcapture がありません。アプリと同一の配布物を使用してください。"
                .into(),
        );
    }
    let mut cmd = process::command(path);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut owned = process::OwnedChild::launch(&mut cmd)?;
    let input_pipe = owned.child.stdin.take().ok_or("標準入力がありません。")?;
    serde_json::to_writer(input_pipe, input)?;
    let output = owned.child.stdout.take().ok_or("標準出力がありません。")?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut reply = Vec::new();
        let _ = tx.send(
            output
                .take(192 * 1024 * 1024)
                .read_to_end(&mut reply)
                .map(|_| reply),
        );
    });
    let bytes = rx
        .recv_timeout(Duration::from_secs(40))
        .map_err(|_| "システムの描画がタイムアウトしました。")??;
    if bytes.is_empty() {
        return Err("システムの描画プロセスが停止しました。".into());
    }
    let reply: Value = serde_json::from_slice(&bytes)?;
    if let Some(e) = reply["error"].as_str() {
        return Err(e.into());
    }
    if reply["measurement"]["revision"] != input["revision"]
        || reply["actual"]["engine"] != "system"
    {
        return Err("システムの描画結果が要求と異なります。".into());
    }
    Ok(reply)
}

/// Called only after the user chooses a family and requests its definition.
/// Restrict the request to CSS2. No user or project URL reaches curl.
pub fn fetch_font(family: &str) -> Result<String> {
    let url = og_core::fonts::google_font_url(family)?;
    let result = process::command(packs::system("curl"))
        .args([
            "-q",
            "--fail",
            "--silent",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            "2097152",
            "--user-agent",
            "Mozilla/5.0 AppleWebKit/537.36 Chrome/130.0.0.0 Safari/537.36",
            &url,
        ])
        .stdin(Stdio::null())
        .output()?;
    if !result.status.success() {
        return Err("Google Fonts から書体定義を取得できません。接続を確認してください。".into());
    }
    let source =
        std::str::from_utf8(&result.stdout).map_err(|_| "書体定義が UTF-8 ではありません。")?;
    og_core::fonts::definitions(family, source)
}
