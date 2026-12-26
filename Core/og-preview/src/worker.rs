use super::*;
use packs::Runtime;
use process::{OwnedChild, command};
use std::io::{BufRead, BufReader};

const SCRIPT: &str = include_str!("../../../Preview/worker.cjs");
const MAX_REPLY: u64 = 112 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct Worker {
    process: OwnedChild,
    requests: Option<mpsc::SyncSender<Vec<u8>>>,
    responses: mpsc::Receiver<Vec<u8>>,
    _lease: Option<File>,
    pub info: Value,
}
impl Worker {
    pub fn open(catalog: &Catalog, engine: Engine, cancel: &Cancel) -> Result<Self> {
        Self::start(engine, catalog.ready(engine, cancel)?, cancel)
    }
    pub(super) fn start(engine: Engine, runtime: Runtime, cancel: &Cancel) -> Result<Self> {
        cancel.check()?;
        let node = runtime
            .driver
            .join(if cfg!(windows) { "node.exe" } else { "node" });
        let mut cmd = command(node);
        cmd.arg("-e")
            .arg(SCRIPT)
            .arg("--")
            .arg(display(&runtime.driver))
            .arg(engine.name())
            .arg(display(&runtime.executable))
            .arg(&runtime.revision)
            .env("PLAYWRIGHT_BROWSERS_PATH", "0")
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .env_remove("PWDEBUG")
            .env_remove("DEBUG")
            .env_remove("WK_CHECKOUT_PATH")
            .current_dir(&runtime.driver)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let process = OwnedChild::launch(&mut cmd)?;
        let mut worker = Self::attach(process, runtime.lease)?;
        let info = worker.exchange(&json!({"op":"start"}), cancel)??;
        if info["engine"] != engine.name()
            || info["driver"] != runtime.version
            || info["build"] != runtime.revision
            || (!runtime.expected.is_empty() && info["version"] != runtime.expected)
            || text(&info, "version").is_empty()
        {
            return Err(format!("起動した検証エンジンの版が指定と異なります。{info}").into());
        }
        worker.info = info;
        Ok(worker)
    }
    fn attach(mut process: OwnedChild, lease: Option<File>) -> Result<Self> {
        let mut pipe = process
            .child
            .stdin
            .take()
            .ok_or("検証エンジンの入力を開けません。")?;
        let stdout = process
            .child
            .stdout
            .take()
            .ok_or("検証エンジンの出力を開けません。")?;
        // A paused or crashed driver may never drain its input. Keep the
        // caller's deadline and cancellation active even for a full pipe.
        let (requests, rx) = mpsc::sync_channel::<Vec<u8>>(1);
        thread::Builder::new()
            .name("og-preview-input".into())
            .spawn(move || {
                for line in rx {
                    if pipe.write_all(&line).and_then(|()| pipe.flush()).is_err() {
                        break;
                    }
                }
            })?;
        let (tx, responses) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("og-preview-output".into())
            .spawn(move || {
                let mut input = BufReader::new(stdout);
                loop {
                    let mut line = Vec::new();
                    if !matches!(
                        input.by_ref().take(MAX_REPLY).read_until(b'\n', &mut line),
                        Ok(1..)
                    ) || !line.ends_with(b"\n")
                        || tx.send(line).is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            process,
            requests: Some(requests),
            responses,
            _lease: lease,
            info: Value::Null,
        })
    }
    pub fn render(&mut self, request: &Value, cancel: &Cancel) -> Result<Value> {
        self.render_reply(request, cancel)?
    }
    /// A rejected document is scoped to its ticket. An interrupted control
    /// pipe or a missing reply invalidates the entire worker instead.
    pub(super) fn render_reply(
        &mut self,
        request: &Value,
        cancel: &Cancel,
    ) -> Result<Result<Value>> {
        let mut message = request.clone();
        message["op"] = json!("render");
        Ok(self.exchange(&message, cancel)?.map(|mut payload| {
            payload["actual"] = self.info.clone();
            payload
        }))
    }
    pub fn stopped(&mut self) -> bool {
        !matches!(self.process.child.try_wait(), Ok(None))
    }
    fn exchange(&mut self, message: &Value, cancel: &Cancel) -> Result<Result<Value>> {
        self.exchange_with_limit(message, cancel, TIMEOUT)
    }
    fn exchange_with_limit(
        &mut self,
        message: &Value,
        cancel: &Cancel,
        limit: Duration,
    ) -> Result<Result<Value>> {
        cancel.check()?;
        let start = Instant::now();
        let mut line = serde_json::to_vec(message)?;
        if line.len() > 1024 * 1024 {
            return Ok(Err("検証リクエストが大きすぎます。".into()));
        }
        line.push(b'\n');
        self.requests
            .as_ref()
            .ok_or("検証エンジンが停止しました。")?
            .try_send(line)
            .map_err(|_| "検証エンジンに送信できません。")?;
        loop {
            cancel.check()?;
            if start.elapsed() >= limit {
                return Err("検証エンジンがタイムアウトしました。".into());
            }
            match self.responses.recv_timeout(
                limit
                    .saturating_sub(start.elapsed())
                    .min(Duration::from_millis(50)),
            ) {
                Ok(line) => {
                    let mut reply: Value = serde_json::from_slice(&line)?;
                    return match reply["ok"].as_bool() {
                        Some(true) if reply["data"].is_object() => Ok(Ok(reply["data"].take())),
                        Some(false) => Ok(Err(text(&reply, "error").into())),
                        _ => Err("検証エンジンの応答が不正です。".into()),
                    };
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("検証エンジンが予期せず終了しました。".into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            }
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        // EOF also closes Playwright if the application exits unexpectedly.
        self.requests.take();
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(1200) && !self.stopped() {
            thread::sleep(Duration::from_millis(15));
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn blocked_pipe_times_out_and_a_crashed_process_disconnects() {
        // コンディション：標準入力を消費しない専用プロセスを所有する（Given）
        let mut cmd = command("/bin/sleep");
        cmd.arg("12").stdin(Stdio::piped()).stdout(Stdio::piped());
        let process = OwnedChild::launch(&mut cmd).unwrap();
        let mut worker = Worker::attach(process, None).unwrap();
        let cancel = Cancel::default();
        // 検証内容：パイプ容量を超える要求を送り、次に相手の終了を検出する（When）
        let start = Instant::now();
        let timeout = worker
            .exchange_with_limit(
                &json!({"message":"x".repeat(800_000)}),
                &cancel,
                Duration::from_millis(80),
            )
            .unwrap_err();
        let elapsed = start.elapsed();
        worker.process.child.kill().unwrap();
        let death = worker
            .exchange_with_limit(&json!({}), &cancel, Duration::from_secs(2))
            .unwrap_err();
        // 期待値：書き込み中も時間切れが機能し、切断と識別できる（Then）
        assert!(timeout.message.contains("タイムアウト"));
        assert!(elapsed < Duration::from_secs(2));
        assert!(!death.message.contains("タイムアウト"));
    }
}
