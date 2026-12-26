use super::*;
use process::{OwnedChild, command};
use sha2::{Digest, Sha256};

static INDEX: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../Preview/catalog.json")).unwrap());

#[cfg(target_os = "macos")]
fn platform() -> (&'static str, &'static str) {
    let mut version = [0u8; 64];
    let mut len = version.len();
    // SAFETY: the output buffer and count are valid, and no new value is passed.
    let status = unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            version.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    let major = std::str::from_utf8(&version)
        .ok()
        .and_then(|s| s.split('.').next()?.parse::<u32>().ok())
        .unwrap_or(0);
    if status != 0 || major < 14 {
        return ("", "");
    }
    if cfg!(target_arch = "aarch64") {
        (
            "macosx_11_0_arm64",
            match major {
                14 => "mac14-arm64",
                15 => "mac15-arm64",
                _ => "mac26-arm64",
            },
        )
    } else {
        (
            "macosx_10_13_x86_64",
            match major {
                14 => "mac14",
                15 => "mac15",
                _ => "mac26",
            },
        )
    }
}
#[cfg(all(windows, target_arch = "x86_64"))]
fn platform() -> (&'static str, &'static str) {
    ("win_amd64", "win64")
}
#[cfg(not(any(target_os = "macos", all(windows, target_arch = "x86_64"))))]
fn platform() -> (&'static str, &'static str) {
    ("", "")
}

#[cfg(windows)]
pub(crate) fn system(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32")
        .join(format!("{name}.exe"))
}
#[cfg(not(windows))]
pub(crate) fn system(name: &str) -> PathBuf {
    Path::new("/usr/bin").join(name)
}

fn file_hash(path: &Path, buffer: &mut [u8], cancel: &Cancel) -> Result<String> {
    let mut input = File::open(path)?;
    let mut hash = Sha256::new();
    loop {
        cancel.check()?;
        let len = input.read(buffer)?;
        if len == 0 {
            break;
        }
        hash.update(&buffer[..len]);
    }
    Ok(hex(hash))
}

fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Detect damaged expanded files on first use, including the driver's JS and
/// framework links. The downloaded archive itself must match the embedded hash.
fn fingerprint(root: &Path, cancel: &Cancel) -> Result<String> {
    fn visit(path: &Path, sum: &mut Sha256, buffer: &mut [u8], cancel: &Cancel) -> Result<()> {
        let mut entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_unstable_by_key(|e| e.file_name());
        for entry in entries {
            cancel.check()?;
            if entry.file_name() == ".DS_Store" {
                continue;
            }
            sum.update(entry.file_name().as_encoded_bytes());
            sum.update([0]);
            let kind = entry.file_type()?;
            let item = entry.path();
            if kind.is_dir() {
                sum.update(b"directory");
                visit(&item, sum, buffer, cancel)?;
            } else if kind.is_symlink() {
                sum.update(b"symlink");
                sum.update(fs::read_link(&item)?.as_os_str().as_encoded_bytes());
            } else if kind.is_file() {
                sum.update(file_hash(&item, buffer, cancel)?);
            } else {
                return Err("パックに通常のファイル以外の項目があります。".into());
            }
            sum.update([0]);
        }
        Ok(())
    }
    let mut sum = Sha256::new();
    visit(root, &mut sum, &mut vec![0; 512 * 1024], cancel)?;
    Ok(hex(sum))
}

#[derive(Clone)]
pub struct Catalog {
    root: PathBuf,
    arch: &'static str,
    os: &'static str,
}
pub(super) struct Runtime {
    pub driver: PathBuf,
    pub executable: PathBuf,
    pub revision: String,
    pub version: String,
    pub expected: String,
    pub lease: Option<File>,
}
fn lease(path: &Path, exclusive: bool) -> Result<File> {
    let f = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    if exclusive {
        f.try_lock()
    } else {
        f.try_lock_shared()
    }
    .map_err(|_| "このパックは別のウィンドウで使用中です。")?;
    Ok(f)
}

impl Catalog {
    pub fn new(support: &Path) -> Self {
        let (arch, os) = platform();
        Self {
            root: support.join("Preview"),
            arch,
            os,
        }
    }
    fn directory(&self) -> PathBuf {
        self.root.join(text(&INDEX, "version")).join(self.arch)
    }
    fn archives(&self, engine: Engine) -> Result<(&'static Value, &'static Value)> {
        let key = if engine == Engine::WebKit {
            self.os.into()
        } else {
            format!("chromium-{}", self.arch)
        };
        let table = &INDEX["archives"];
        if table[self.arch].is_null() || table[&key].is_null() {
            return Err("この OS または CPU はサポート対象外です。".into());
        }
        Ok((&table[self.arch], &table[&key]))
    }
    fn revision(&self, engine: Engine) -> &'static str {
        if engine == Engine::WebKit && INDEX["webkitOverrides"][self.os].is_string() {
            text(&INDEX["webkitOverrides"], self.os)
        } else {
            text(&INDEX, engine.name())
        }
    }
    fn version(&self, engine: Engine) -> &'static str {
        if engine == Engine::WebKit && self.revision(engine) != text(&INDEX, "webkit") {
            ""
        } else {
            text(&INDEX, &format!("{}Version", engine.name()))
        }
    }
    fn runtime(&self, engine: Engine, driver: &Path, browser: &Path) -> Runtime {
        let file = match (engine, self.arch) {
            (Engine::WebKit, "win_amd64") => "Playwright.exe",
            (Engine::WebKit, _) => "pw_run.sh",
            (Engine::Chromium, "win_amd64") => "chrome-win64/chrome.exe",
            (Engine::Chromium, "macosx_11_0_arm64") => {
                "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
            }
            (Engine::Chromium, _) => {
                "chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
            }
        };
        Runtime {
            driver: driver.join("playwright/driver"),
            executable: browser.join(file),
            version: text(&INDEX, "version").into(),
            revision: self.revision(engine).into(),
            expected: self.version(engine).into(),
            lease: None,
        }
    }
    fn driver(&self) -> PathBuf {
        self.directory().join("shared")
    }
    fn browser(&self, engine: Engine) -> PathBuf {
        self.directory().join(engine.name())
    }
    fn receipt(&self, engine: Engine) -> PathBuf {
        self.directory().join(format!("{}.json", engine.name()))
    }
    fn receipt_data(&self, engine: Engine) -> Option<Value> {
        let (driver, browser) = self.archives(engine).ok()?;
        let info: Value = serde_json::from_slice(&fs::read(self.receipt(engine)).ok()?).ok()?;
        let run = self.runtime(engine, &self.driver(), &self.browser(engine));
        (info["browser"] == browser["sha256"]
            && info["driver"] == driver["sha256"]
            && run.executable.is_file()
            && run.driver.join("package/index.js").is_file()
            && run
                .driver
                .join(if cfg!(windows) { "node.exe" } else { "node" })
                .is_file())
        .then_some(info)
    }
    pub fn list(&self) -> Value {
        let packs=[Engine::WebKit,Engine::Chromium].map(|engine|{
            let mut item=json!({"engine":engine.name(),"build":self.revision(engine),"version":self.version(engine),
                "installed":false,"supported":false,"driver":INDEX["version"],"platform":self.os,
                "present":self.browser(engine).exists(),"location":display(&self.browser(engine))});
            if let Ok((driver,browser))=self.archives(engine){
                item["supported"]=json!(true);
                item["bytes"]=json!(browser["bytes"].as_u64().unwrap()+if self.driver().exists(){0}else{driver["bytes"].as_u64().unwrap()});
                item["source"]=browser["url"].clone();
                item["driverSource"]=driver["url"].clone();
                item["sha256"]=browser["sha256"].clone();
                if let Some(receipt)=self.receipt_data(engine){
                    item["installed"]=json!(true);
                    item["version"]=receipt["version"].clone();
                }
            }
            item
        });
        json!({"packs":packs})
    }
    pub(super) fn ready(&self, engine: Engine, cancel: &Cancel) -> Result<Runtime> {
        self.archives(engine)?;
        let receipt = self
            .receipt_data(engine)
            .ok_or("検証パックがありません。設定からインストールしてください。")?;
        let mut run = self.runtime(engine, &self.driver(), &self.browser(engine));
        run.lease = Some(lease(
            &self.directory().join(format!("{}.lock", engine.name())),
            false,
        )?);
        // Hash the independent trees concurrently, then authorize the launch only
        // once both match. The lease keeps the driver and engine paired throughout.
        let (driver, browser) = thread::scope(|scope| -> Result<_> {
            let driver = thread::Builder::new()
                .name("og-verify-driver".into())
                .spawn_scoped(scope, || fingerprint(&self.driver(), cancel))?;
            let browser = fingerprint(&self.browser(engine), cancel);
            Ok((
                driver
                    .join()
                    .map_err(|_| "ドライバの検証に失敗しました。")??,
                browser?,
            ))
        })?;
        if driver != receipt["driverFiles"] || browser != receipt["browserFiles"] {
            return Err(
                "パックのファイルが破損しています。設定から再インストールしてください。".into(),
            );
        }
        Ok(run)
    }

    pub fn install(
        &self,
        engine: Engine,
        cancel: &Cancel,
        mut progress: impl FnMut(&str, u64, u64),
    ) -> Result<Value> {
        let (driver, browser) = self.archives(engine)?;
        let dir = self.directory();
        fs::create_dir_all(&dir)?;
        let _change = lease(&dir.join("install.lock"), true)?;
        let _use = lease(&dir.join(format!("{}.lock", engine.name())), true)?;
        let temp = tempfile::Builder::new()
            .prefix(".install-")
            .tempdir_in(&dir)?;
        let other = if engine == Engine::WebKit {
            Engine::Chromium
        } else {
            Engine::WebKit
        };
        let shared = self.driver();
        let mut prepare_driver = true;
        let mut driver_files = String::new();
        for candidate in [engine, other] {
            if let Some(receipt) = self.receipt_data(candidate) {
                driver_files = fingerprint(&shared, cancel)?;
                prepare_driver = receipt["driverFiles"] != driver_files;
                break;
            }
        }
        let driver_size = if prepare_driver {
            driver["bytes"].as_u64().unwrap()
        } else {
            0
        };
        let total = driver_size + browser["bytes"].as_u64().unwrap();
        let mut new_driver = shared.clone();
        let _other_lease = if prepare_driver {
            let lock = lease(&dir.join(format!("{}.lock", other.name())), true)?;
            new_driver = temp.path().join("shared");
            unpack(driver, &new_driver, true, cancel, |size| {
                progress("driver", size, total)
            })?;
            driver_files = fingerprint(&new_driver, cancel)?;
            Some(lock)
        } else {
            None
        };
        let next = temp.path().join("engine");
        unpack(browser, &next, false, cancel, |size| {
            progress("browser", driver_size + size, total)
        })?;
        progress("verify", total, total);
        let browser_files = fingerprint(&next, cancel)?;
        let runtime = self.runtime(engine, &new_driver, &next);
        let worker = Worker::start(engine, runtime, cancel)?;
        let receipt = json!({"driver":driver["sha256"],"browser":browser["sha256"],"driverFiles":driver_files,
            "browserFiles":browser_files,"version":worker.info["version"],"build":self.revision(engine)});
        drop(worker);
        cancel.check()?;
        let pending = temp.path().join("receipt");
        fs::write(&pending, serde_json::to_vec(&receipt)?)?;
        let mut files = Vec::new();
        if prepare_driver {
            files.push((new_driver, shared));
        }
        files.push((next, self.browser(engine)));
        files.push((pending, self.receipt(engine)));
        replace_all(temp.path(), &files)?;
        Ok(self.list())
    }

    pub fn remove(&self, engine: Engine) -> Result<Value> {
        self.archives(engine)?;
        let dir = self.directory();
        if !dir.is_dir() {
            return Ok(self.list());
        }
        let _change = lease(&dir.join("install.lock"), true)?;
        let _use = lease(&dir.join(format!("{}.lock", engine.name())), true)?;
        let browser = self.browser(engine);
        if browser.exists() {
            fs::remove_dir_all(browser)?
        }
        if self.receipt(engine).exists() {
            fs::remove_file(self.receipt(engine))?
        }
        if !self.browser(Engine::Chromium).exists()
            && !self.browser(Engine::WebKit).exists()
            && self.driver().exists()
        {
            fs::remove_dir_all(self.driver())?
        }
        Ok(self.list())
    }
}

fn replace_all(directory: &Path, items: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    let mut previous = Vec::new();
    let result = (|| {
        for (index, (new, dest)) in items.iter().enumerate() {
            let backup = directory.join(format!("previous-{index}"));
            if dest.exists() {
                fs::rename(dest, &backup)?;
            }
            previous.push((new, dest, backup));
            fs::rename(new, dest)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (new, dest, backup) in previous.into_iter().rev() {
            if dest.exists() {
                fs::rename(dest, new)?
            }
            if backup.exists() {
                fs::rename(backup, dest)?
            }
        }
    }
    result
}

fn unpack(
    archive: &Value,
    target: &Path,
    driver: bool,
    cancel: &Cancel,
    mut report: impl FnMut(u64),
) -> Result<()> {
    let url = text(archive, "url");
    let size = archive["bytes"].as_u64().unwrap();
    let temp = target.with_extension("zip");
    let file = if let Some(cache) = std::env::var_os("OPENGRAPHITE_ARCHIVES") {
        PathBuf::from(cache).join(url.rsplit('/').next().unwrap())
    } else {
        let mut cmd = command(system("curl"));
        cmd.args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--max-redirs",
            "8",
            "--connect-timeout",
            "20",
            "--retry",
            "2",
            "--output",
        ])
        .arg(&temp)
        .arg(url);
        let mut previous = 0;
        OwnedChild::run(&mut cmd, cancel, Duration::from_secs(1800), || {
            let now = fs::metadata(&temp).map(|m| m.len()).unwrap_or(0);
            if now != previous {
                report(now);
                previous = now;
            }
        })?;
        temp
    };
    cancel.check()?;
    if !file.is_file()
        || file.metadata()?.len() != size
        || file_hash(&file, &mut vec![0; 512 * 1024], cancel)? != text(archive, "sha256")
    {
        return Err(format!("取得したパックの容量または SHA-256 が一致しません。{url}").into());
    }
    report(size);
    fs::create_dir(target)?;
    let mut cmd = command(system("tar"));
    cmd.arg("-xf").arg(&file).arg("-C").arg(target);
    if driver {
        cmd.arg("playwright/driver");
    }
    OwnedChild::run(&mut cmd, cancel, Duration::from_secs(300), || {})?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = target.join(if driver {
            "playwright/driver/node"
        } else {
            "pw_run.sh"
        });
        if executable.is_file() {
            fs::set_permissions(executable, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_an_incomplete_update_preserves_every_installed_file() {
        // コンディション：更新前の三資源と、最後の一つが欠けた更新候補を用意する（Given）
        let dir = tempfile::tempdir().unwrap();
        let files = ["driver", "browser", "manifest"].map(|name| {
            let existing = dir.path().join(name);
            let next = dir.path().join(format!("new-{name}"));
            fs::write(&existing, name).unwrap();
            if name != "manifest" {
                fs::write(&next, b"new").unwrap()
            }
            (next, existing)
        });
        // 検証内容：展開済みの資源を順に入れ替える（When）
        let failure = replace_all(dir.path(), &files);
        // 期待値：途中失敗に対して、先に置換した二資源を含めて復元する（Then）
        assert!(failure.is_err());
        for (_, path) in files {
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                path.file_name().unwrap().to_str().unwrap()
            )
        }
    }

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    fn missing_damaged_and_in_use_are_distinct_before_any_browser_launch() {
        // コンディション：一時領域に受領記録のある模擬パックを作り、実行は行わない（Given）
        let dir = tempfile::tempdir().unwrap();
        let catalog = Catalog::new(dir.path());
        let engine = Engine::Chromium;
        let cancel = Cancel::default();
        let missing = catalog.ready(engine, &cancel).err().unwrap();
        let (driver, browser) = catalog.archives(engine).unwrap();
        let paths = catalog.runtime(engine, &catalog.driver(), &catalog.browser(engine));
        fs::create_dir_all(paths.driver.join("package")).unwrap();
        fs::write(paths.driver.join("package/index.js"), "").unwrap();
        fs::write(
            paths
                .driver
                .join(if cfg!(windows) { "node.exe" } else { "node" }),
            "",
        )
        .unwrap();
        fs::create_dir_all(paths.executable.parent().unwrap()).unwrap();
        fs::write(&paths.executable, b"contents").unwrap();
        let record = json!({"driver":driver["sha256"],"browser":browser["sha256"],
            "driverFiles":fingerprint(&catalog.driver(),&cancel).unwrap(),
            "browserFiles":fingerprint(&catalog.browser(engine),&cancel).unwrap()});
        fs::write(catalog.receipt(engine), record.to_string()).unwrap();
        // 検証内容：使用中の削除と、受領記録に一致しないファイルの起動可否を調べる（When）
        let runtime = catalog.ready(engine, &cancel).unwrap();
        let busy = catalog.remove(engine).unwrap_err();
        drop(runtime);
        fs::write(&paths.executable, b"changed").unwrap();
        let damaged = catalog.ready(engine, &cancel).err().unwrap();
        // 期待値：未導入、使用中、破損を区別し、最後のパック削除で共有ドライバも外す（Then）
        assert!(missing.message.contains("ありません"));
        assert!(busy.message.contains("使用中"));
        assert!(damaged.message.contains("破損"));
        catalog.remove(engine).unwrap();
        assert!(!catalog.driver().exists() && !catalog.browser(engine).exists());
    }
}
