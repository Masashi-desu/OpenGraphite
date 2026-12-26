//! The host owns the lifetime of its private driver. Browsers launched by
//! Playwright also close when the private driver pipe is disconnected.
use super::*;
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;

pub struct OwnedChild {
    pub child: Child,
    #[cfg(windows)]
    job: Option<OwnedHandle>,
}

pub fn command(path: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

impl OwnedChild {
    pub fn launch(cmd: &mut Command) -> Result<Self> {
        let child = cmd.spawn()?;
        #[cfg(windows)]
        {
            let mut owner = Self { child, job: None };
            owner.attach_job()?;
            Ok(owner)
        }
        #[cfg(not(windows))]
        Ok(Self { child })
    }

    #[cfg(windows)]
    fn attach_job(&mut self) -> io::Result<()> {
        use windows_sys::Win32::System::JobObjects::*;
        // SAFETY: job ownership transfers to OwnedHandle exactly once. The
        // information block and both handles live across the synchronous calls.
        unsafe {
            let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            self.job = Some(OwnedHandle::from_raw_handle(raw));
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&info) as u32,
            ) == 0
                || AssignProcessToJobObject(raw, self.child.as_raw_handle()) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
    pub fn run(
        cmd: &mut Command,
        cancel: &Cancel,
        limit: Duration,
        mut tick: impl FnMut(),
    ) -> Result<()> {
        cancel.check()?;
        let start = Instant::now();
        let mut this = Self::launch(cmd)?;
        loop {
            if let Some(status) = this.child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "{} が終了しました ({status})。",
                        cmd.get_program().to_string_lossy()
                    )
                    .into())
                };
            }
            cancel.check()?;
            if start.elapsed() > limit {
                return Err("追加パックの処理がタイムアウトしました。".into());
            }
            tick();
            thread::sleep(Duration::from_millis(80));
        }
    }
}
impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            #[cfg(unix)]
            // SAFETY: we start and own a new process group per child, and
            // the leader has not been reaped so its ID cannot be reused.
            unsafe {
                libc::killpg(self.child.id() as i32, libc::SIGKILL);
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
