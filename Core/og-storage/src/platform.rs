//! OS-specific replacement primitives, selected only by the target triple.
use std::{fs, io, path::Path};

#[cfg(target_os = "macos")]
fn rename(from: &Path, to: &Path, mode: libc::c_uint) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: Both NUL-terminated buffers remain live for this synchronous call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), mode) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn replace(target: &Path, pending: &Path, backup: &Path) -> io::Result<()> {
    rename(pending, target, libc::RENAME_SWAP)?;
    fs::rename(pending, backup)
}

#[cfg(windows)]
pub fn replace(target: &Path, pending: &Path, backup: &Path) -> io::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (target, pending, backup) = (wide(target), wide(pending), wide(backup));
    // SAFETY: All buffers are owned UTF-16 strings. No pointers escape.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            pending.as_ptr(),
            backup.as_ptr(),
            0,
            null(),
            null(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn replace(target: &Path, pending: &Path, backup: &Path) -> io::Result<()> {
    fs::hard_link(target, backup)?;
    fs::rename(pending, target)
}

#[cfg(target_os = "macos")]
pub fn install(from: &Path, to: &Path) -> io::Result<()> {
    rename(from, to, libc::RENAME_EXCL)
}
#[cfg(not(target_os = "macos"))]
pub fn install(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}

#[cfg(unix)]
pub fn sync_parent(path: &Path) -> io::Result<()> {
    fs::File::open(path.parent().unwrap())?.sync_all()
}
#[cfg(windows)]
pub fn sync_parent(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Order each staging write before the rename in the same directory. The
/// subsequent sync_parent performs the durable flush on that volume. A
/// stand-alone recovery copy always uses sync_all instead.
pub fn sync_staged(file: fs::File) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: The descriptor belongs to the live File. F_BARRIERFSYNC
        // takes no pointer argument. Unsupported volumes use a full flush.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_BARRIERFSYNC) } == 0 {
            return Ok(());
        }
    }
    file.sync_all()
}
