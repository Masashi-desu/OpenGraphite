//! Project-scoped byte transactions. Neither the editor nor the CLI writes through
//! a path supplied by an iframe. The caller pins a workspace when opening a project.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;

mod platform;
mod watch;
pub use watch::Monitor;

pub fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut result, "{byte:02x}").unwrap();
    }
    result
}

pub fn app_support() -> PathBuf {
    if let Some(path) = std::env::var_os("OPENGRAPHITE_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return path;
    }
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        std::env::var_os("HOME").map(|v| PathBuf::from(v).join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.expect("OS user data directory").join("OpenGraphite")
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn conflict(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "外部変更と競合しています。上書きせずに再読み込みしてください。 {}",
            path.display()
        ),
    )
}

/// Resolve an existing ancestor before appending missing names. A link to a
/// missing file is not a missing file: following it could escape the workspace.
pub fn absolute(path: &Path) -> io::Result<PathBuf> {
    let mut current = std::path::absolute(path)?;
    let mut suffix = Vec::new();
    loop {
        match current.symlink_metadata() {
            Ok(_) => {
                let mut value = fs::canonicalize(current)?;
                for part in suffix.into_iter().rev() {
                    value.push(part);
                }
                return Ok(value);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                suffix.push(
                    current
                        .file_name()
                        .ok_or_else(|| invalid("不正なファイルパス"))?
                        .to_owned(),
                );
                if !current.pop() {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}
impl Change {
    pub fn invert(&self) -> Self {
        Self {
            path: self.path.clone(),
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
    pub fn write(path: &Path, data: impl Into<Vec<u8>>) -> io::Result<Self> {
        Ok(Self {
            path: path.into(),
            before: read_optional(path)?,
            after: Some(data.into()),
        })
    }
}

/// A journal contains no executable instructions or absolute destination paths.
/// Backups are always siblings, so replacement works on non-system volumes too.
#[derive(Debug, Serialize, Deserialize)]
struct Record {
    path: PathBuf,
    before: Option<String>,
    after: Option<String>,
}
// Only PENDING may have touched a live target. A staging interruption and
// a completed commit both require cleanup of temporary files only.
const STAGING: &str = "staging.json";
const PENDING: &str = "pending.json";
const COMMITTED: &str = "committed.json";
const MARKERS: [&str; 3] = [COMMITTED, PENDING, STAGING];

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    id: String,
    records: Vec<Record>,
}
struct Files {
    target: PathBuf,
    pending: PathBuf,
    saved: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
    state: PathBuf,
}

impl Workspace {
    pub fn open(root: &Path) -> io::Result<Self> {
        Self::with_state(root, &app_support().join("Transactions"))
    }
    pub fn with_state(root: &Path, directory: &Path) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(invalid("プロジェクトのルートがありません"));
        }
        let key = digest(root.as_os_str().as_encoded_bytes());
        Ok(Self {
            root,
            state: directory.join(key),
        })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        let resolved = absolute(&self.root.join(path))?;
        if !resolved.starts_with(&self.root) || resolved == self.root {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("プロジェクト外のパスです。 {}", path.display()),
            ));
        }
        Ok(resolved)
    }

    fn files(&self, journal: &Journal, index: usize) -> io::Result<Files> {
        let path = &journal.records[index].path;
        if path
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
            || journal.id.len() != 32
            || !journal.id.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(invalid("復旧記録を検証できません"));
        }
        let target = self.resolve(path)?;
        if target != self.root.join(path) {
            return Err(conflict(path));
        }
        let stem = format!(".ogtxn-{}-{index}", journal.id);
        let pending = target.with_file_name(format!("{stem}.new"));
        let saved = target.with_file_name(format!("{stem}.old"));
        for item in [&pending, &saved] {
            if item.is_symlink() {
                return Err(conflict(item));
            }
        }
        Ok(Files {
            target,
            pending,
            saved,
        })
    }

    fn lock(&self) -> io::Result<File> {
        fs::create_dir_all(&self.state)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.state.join("lock"))?;
        file.try_lock().map_err(|error| {
            io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("別の保存が進行中です。 {error}"),
            )
        })?;
        Ok(file)
    }

    /// Readers never create hidden files on an unedited project.
    pub fn recover(&self) -> io::Result<bool> {
        for name in MARKERS {
            if self.state.join(name).try_exists()? {
                let _guard = self.lock()?;
                return self.recover_locked();
            }
        }
        Ok(false)
    }

    fn recover_locked(&self) -> io::Result<bool> {
        let mut recovered = false;
        for name in MARKERS {
            let path = self.state.join(name);
            let Some(data) = read_optional(&path)? else {
                continue;
            };
            let journal: Journal = serde_json::from_slice(&data).map_err(io::Error::other)?;
            if let Err(e) = self.finish(&journal, name == PENDING) {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    // A conflict has already been preserved and will be reported
                    // once. Never replay a conflicting rollback on future opens.
                    fs::rename(
                        &path,
                        self.state.join(format!("conflict-{}.json", journal.id)),
                    )?;
                }
                return Err(e);
            }
            remove(&path)?;
            recovered = true;
        }
        Ok(recovered)
    }

    /// An external write wins, including one made while undoing a failed
    /// transaction. Restore the other files and retain conflicting backups.
    fn finish(&self, journal: &Journal, rollback: bool) -> io::Result<()> {
        let mut first_error = None;
        for (i, record) in journal.records.iter().enumerate().rev() {
            let result = (|| {
                let f = self.files(journal, i)?;
                if rollback {
                    let current = hash_file(&f.target)?;
                    let backup = hash_file(&f.saved)?;
                    let swapped = if record.before.is_some()
                        && backup.is_none()
                        && hash_file(&f.pending)? == record.before
                    {
                        Some(&f.pending)
                    } else {
                        None
                    };
                    let old = swapped.unwrap_or(&f.saved);
                    if current == record.before {
                        // No replacement, or a recovery that was itself interrupted.
                    } else if current == record.after {
                        if record.before.is_none() {
                            if !f.pending.try_exists()? {
                                remove(&f.target)?;
                            }
                        } else if hash_file(old)?.is_some() {
                            // Use the actual displaced bytes even if another writer
                            // won between the comparison and the OS exchange.
                            fs::rename(old, &f.target)?;
                        } else if !f.pending.try_exists()? {
                            return Err(conflict(&f.target));
                        }
                    } else if backup.is_some() || swapped.is_some() {
                        let copy = self.state.join(format!("conflict-{}-{i}.bak", journal.id));
                        write_new(&copy, &fs::read(old)?, None)?.sync_all()?;
                        remove(old)?;
                        remove(&f.pending)?;
                        return Err(conflict(&f.target));
                    }
                }
                remove(&f.pending)?;
                remove(&f.saved)?;
                Ok::<(), io::Error>(())
            })();
            if let Err(e) = result {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    pub fn commit(&self, changes: &[Change]) -> io::Result<()> {
        self.commit_checked(changes, |_| Ok(()))
    }

    /// Check read-only dependencies under the same lock as the changed files.
    /// Missing files also have a version (None), so a new dependency conflicts.
    pub fn commit_guarded(
        &self,
        changes: &[Change],
        snapshots: &[(PathBuf, Option<String>)],
    ) -> io::Result<()> {
        self.commit_impl(changes, snapshots, |_| Ok(()))
    }

    fn commit_checked(
        &self,
        changes: &[Change],
        before_replace: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        self.commit_impl(changes, &[], before_replace)
    }

    fn commit_impl(
        &self,
        changes: &[Change],
        snapshots: &[(PathBuf, Option<String>)],
        mut before_replace: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        let writes: Vec<_> = changes.iter().filter(|c| c.before != c.after).collect();
        if writes.is_empty() {
            return Ok(());
        }
        let _guard = self.lock()?;
        self.recover_locked()?;
        let check = || -> io::Result<()> {
            for (path, expected) in snapshots {
                if self.resolve(path)? != *path
                    || read_optional(path)?.as_deref().map(digest) != *expected
                {
                    return Err(conflict(path));
                }
            }
            Ok(())
        };
        check()?;
        let mut journal = Journal {
            id: Uuid::new_v4().simple().to_string(),
            records: Vec::new(),
        };
        let mut seen = HashSet::new();
        for c in &writes {
            let requested = self.root.join(&c.path);
            let path = self.resolve(&requested)?;
            // A previously resolved destination (including a history entry)
            // must still resolve to itself at the time of the write.
            if requested.starts_with(&self.root) && path != requested {
                return Err(conflict(&requested));
            }
            if !seen.insert(path.to_string_lossy().to_lowercase()) {
                return Err(invalid("同じファイルが重複しています"));
            }
            if read_optional(&path)? != c.before {
                return Err(conflict(&path));
            }
            journal.records.push(Record {
                path: path.strip_prefix(&self.root).unwrap().into(),
                before: c.before.as_deref().map(digest),
                after: c.after.as_deref().map(digest),
            });
        }
        let staging = self.state.join(STAGING);
        let pending = self.state.join(PENDING);
        let temp = self.state.join(format!("{}.journal", journal.id));
        platform::sync_staged(write_new(&temp, &serde_json::to_vec(&journal)?, None)?)?;
        fs::rename(temp, &staging)?;
        platform::sync_parent(&staging)?;
        let result = (|| {
            for (i, c) in writes.iter().enumerate() {
                let f = self.files(&journal, i)?;
                if let Some(bytes) = &c.after {
                    fs::create_dir_all(f.target.parent().unwrap())?;
                    let mode = if c.before.is_some() {
                        Some(fs::metadata(&f.target)?.permissions())
                    } else {
                        None
                    };
                    platform::sync_staged(write_new(&f.pending, bytes, mode)?)?;
                }
            }
            fs::rename(&staging, &pending)?;
            platform::sync_parent(&pending)?;
            for (i, c) in writes.iter().enumerate() {
                before_replace(i)?;
                let f = self.files(&journal, i)?;
                if read_optional(&f.target)? != c.before {
                    return Err(conflict(&f.target));
                }
                match (c.before.is_some(), c.after.is_some()) {
                    (true, true) => platform::replace(&f.target, &f.pending, &f.saved)?,
                    (true, false) => fs::rename(&f.target, &f.saved)?,
                    (false, true) => platform::install(&f.pending, &f.target)?,
                    (false, false) => unreachable!(),
                }
                platform::sync_parent(&f.target)?;
                if read_optional(&f.saved)? != c.before {
                    return Err(conflict(&f.target));
                }
            }
            for (i, c) in writes.iter().enumerate() {
                let f = self.files(&journal, i)?;
                if read_optional(&f.target)? != c.after {
                    return Err(conflict(&f.target));
                }
            }
            check()?;
            fs::rename(&pending, self.state.join(COMMITTED))?;
            Ok::<(), io::Error>(())
        })();
        if let Err(error) = result {
            self.recover_locked()?;
            return Err(error);
        }
        // The commit marker is durable before removal of the first old file.
        // Any delayed cleanup is retried on the next open.
        if platform::sync_parent(&pending).is_ok() {
            let _ = self.recover_locked();
        }
        Ok(())
    }
}

fn hash_file(path: &Path) -> io::Result<Option<String>> {
    Ok(read_optional(path)?.as_deref().map(digest))
}
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
fn write_new(path: &Path, bytes: &[u8], permissions: Option<fs::Permissions>) -> io::Result<File> {
    let mut file = File::create_new(path)?;
    if let Some(p) = permissions {
        file.set_permissions(p)?;
    }
    file.write_all(bytes)?;
    Ok(file)
}

#[cfg(test)]
mod tests;
