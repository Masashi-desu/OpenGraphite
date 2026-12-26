//! Use FSEvents or ReadDirectoryChangesW as a wakeup. A periodic content
//! reconciliation catches coalescing, dropped events and editor atomic saves.
use super::hash_file;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

#[derive(PartialEq, Eq)]
enum Tracked {
    Source(Option<String>),
    Asset(Option<(u64, SystemTime)>),
}

pub struct Monitor {
    _watcher: Option<RecommendedWatcher>,
    dirty: Arc<AtomicBool>,
    files: BTreeMap<PathBuf, Tracked>,
    last: Instant,
}
impl Monitor {
    pub fn new(root: &Path) -> Self {
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = dirty.clone();
        let watcher = notify::recommended_watcher(move |_| flag.store(true, Ordering::Release))
            .and_then(|mut w| {
                w.watch(root, RecursiveMode::Recursive)?;
                Ok(w)
            })
            .ok();
        Self {
            _watcher: watcher,
            dirty,
            files: BTreeMap::new(),
            last: Instant::now(),
        }
    }
    pub fn track(&mut self, path: PathBuf, hash: Option<String>) {
        self.files.insert(path, Tracked::Source(hash));
    }
    /// Avoid copying a video into memory every time the watcher wakes up.
    /// Registering another placement must not swallow a pending change.
    pub fn track_asset(&mut self, path: PathBuf, stamp: Option<(u64, SystemTime)>) {
        self.files.entry(path).or_insert(Tracked::Asset(stamp));
    }
    pub fn poll(&mut self, force: bool) -> io::Result<Vec<PathBuf>> {
        if !force
            && !self.dirty.swap(false, Ordering::AcqRel)
            && self.last.elapsed() < Duration::from_secs(3)
        {
            return Ok(Vec::new());
        }
        let mut changed = Vec::new();
        for (path, old) in &self.files {
            let new = match old {
                Tracked::Source(_) => Tracked::Source(hash_file(path)?),
                Tracked::Asset(_) => Tracked::Asset(match path.symlink_metadata() {
                    Ok(data) if data.is_file() => Some((data.len(), data.modified()?)),
                    Ok(_) => None,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e),
                }),
            };
            if &new != old {
                changed.push((path.clone(), new));
            }
        }
        self.last = Instant::now();
        Ok(changed
            .into_iter()
            .map(|(path, hash)| {
                self.files.insert(path.clone(), hash);
                path
            })
            .collect())
    }
}
