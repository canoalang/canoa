//! Native directory notifications and the host-only lifecycle of CLI watch mode.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::{HostError, io};

const QUIET: Duration = Duration::from_millis(30);
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
static HANDLER: OnceLock<Result<(), String>> = OnceLock::new();

/// Install only for watch mode. The handler sets a flag; it never interrupts a write plan.
pub fn watch_interrupts() -> Result<(), HostError> {
    HANDLER
        .get_or_init(|| {
            ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed))
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|message| io(Path::new("SIGINT"), std::io::Error::other(message.clone())))
        .copied()
}

pub fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::Relaxed)
}

/// Local wall time for the human round summary. Compiler timings still use `Stopwatch`.
pub fn local_time() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// A persistent watcher: roots can change without discarding events queued during a build.
pub struct Watch {
    watcher: RecommendedWatcher,
    events: Receiver<notify::Result<Event>>,
    deep: Vec<PathBuf>,
    flat: Vec<PathBuf>,
    registered: BTreeSet<PathBuf>,
}

impl Watch {
    pub fn new(deep: &[PathBuf], flat: &[PathBuf]) -> Result<Self, HostError> {
        let (sender, events) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            // Reading the inputs must not keep the debounce timer alive.
            if !accept_event(&event) {
                return;
            }
            let _ = sender.send(event);
        })
        .map_err(|error| failure(Path::new("watch"), error))?;
        let mut watch = Self {
            watcher,
            events,
            deep: Vec::new(),
            flat: Vec::new(),
            registered: BTreeSet::new(),
        };
        watch.set_roots(deep, flat)?;
        Ok(watch)
    }

    /// Poll pending filesystem events without blocking an interactive protocol loop.
    pub fn has_changes(&mut self) -> bool {
        self.events.try_iter().count() > 0
    }

    /// Add new roots before removing old ones so a configuration change has no unwatched interval.
    pub fn set_roots(&mut self, deep: &[PathBuf], flat: &[PathBuf]) -> Result<(), HostError> {
        let desired = folders(deep, flat)?;
        for path in desired.difference(&self.registered) {
            self.watcher
                .watch(path, RecursiveMode::NonRecursive)
                .map_err(|error| failure(path, error))?;
        }
        for path in self.registered.difference(&desired) {
            let _ = self.watcher.unwatch(path);
        }
        self.deep = deep.to_vec();
        self.flat = flat.to_vec();
        self.registered = desired;
        Ok(())
    }

    /// A sorted, deduplicated batch after 30 ms of quiet. `None` means Ctrl-C was requested.
    pub fn next_changes(&mut self) -> Result<Option<Vec<PathBuf>>, HostError> {
        loop {
            if interrupted() {
                return Ok(None);
            }
            let first = match self.events.recv_timeout(QUIET) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(disconnected()),
            };
            let mut batch = Batch::default();
            batch.push(first);
            loop {
                if interrupted() {
                    return Ok(None);
                }
                match self.events.recv_timeout(QUIET) {
                    Ok(event) => batch.push(event),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return Err(disconnected()),
                }
            }
            // Reconcile after folder changes (also recreation under the same name).
            // Non-recursive registrations never enter ignored or linked subfolders.
            batch.directory_change |= batch
                .paths
                .iter()
                .any(|path| self.registered.contains(path) || path.is_dir());
            if batch.rescan || batch.directory_change {
                let deep = self.deep.clone();
                let flat = self.flat.clone();
                // Deleted folders may still be in our set after the backend drops their watches.
                let gone: Vec<_> = self
                    .registered
                    .iter()
                    .filter(|path| {
                        batch.rescan
                            || !path.is_dir()
                            || batch
                                .invalidated
                                .iter()
                                .any(|prefix| path.starts_with(prefix))
                    })
                    .cloned()
                    .collect();
                for path in gone {
                    self.registered.remove(&path);
                    let _ = self.watcher.unwatch(&path);
                }
                self.set_roots(&deep, &flat)?;
            }
            if batch.rescan {
                batch
                    .paths
                    .extend(self.deep.iter().chain(&self.flat).cloned());
                batch.paths.extend(self.registered.iter().cloned());
            }
            if !batch.paths.is_empty() {
                return Ok(Some(batch.paths.into_iter().collect()));
            }
        }
    }
}

/// The callback form of the architecture's host API. Dynamic CLI roots use `Watch` directly.
pub fn watch(
    deep: &[PathBuf],
    flat: &[PathBuf],
    mut on_change: impl FnMut(Vec<PathBuf>) -> bool,
) -> Result<(), HostError> {
    let mut watch = Watch::new(deep, flat)?;
    while let Some(paths) = watch.next_changes()? {
        if !on_change(paths) {
            break;
        }
    }
    Ok(())
}

fn accept_event(event: &notify::Result<Event>) -> bool {
    match event {
        Ok(event) => event.need_rescan() || !matches!(event.kind, EventKind::Access(_)),
        Err(_) => true,
    }
}

#[derive(Default)]
struct Batch {
    paths: BTreeSet<PathBuf>,
    rescan: bool,
    directory_change: bool,
    invalidated: BTreeSet<PathBuf>,
}
impl Batch {
    fn push(&mut self, event: notify::Result<Event>) {
        match event {
            Ok(event) => {
                self.rescan |= event.need_rescan();
                self.directory_change |= matches!(
                    event.kind,
                    EventKind::Create(notify::event::CreateKind::Folder)
                        | EventKind::Remove(notify::event::RemoveKind::Folder)
                );
                if matches!(
                    event.kind,
                    EventKind::Remove(_) | EventKind::Modify(notify::event::ModifyKind::Name(_))
                ) {
                    self.invalidated.extend(event.paths.iter().cloned());
                }
                self.paths.extend(event.paths);
            }
            Err(_) => {
                self.rescan = true;
                self.directory_change = true;
            }
        }
    }
}

fn folders(deep: &[PathBuf], flat: &[PathBuf]) -> Result<BTreeSet<PathBuf>, HostError> {
    let mut desired = BTreeSet::new();
    for path in flat {
        desired.insert(nearest_folder(path)?);
    }
    let mut pending = deep.to_vec();
    let mut visited = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if ignored(&path) || !visited.insert(path.clone()) {
            continue;
        }
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                desired.insert(nearest_folder(&path)?);
                continue;
            }
            Err(error) => return Err(io(&path, error)),
        };
        desired.insert(path.clone());
        for entry in entries {
            let entry = entry.map_err(|error| io(&path, error))?;
            if entry
                .file_type()
                .map_err(|error| io(&entry.path(), error))?
                .is_dir()
                && !ignored(&entry.path())
            {
                pending.push(entry.path());
            }
        }
    }
    Ok(desired)
}

fn ignored(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|s| s.to_str()),
        Some("node_modules" | ".canoa")
    )
}
fn nearest_folder(path: &Path) -> Result<PathBuf, HostError> {
    for path in path.ancestors() {
        match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => return Ok(path.to_path_buf()),
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) => {}
            Err(error) => return Err(io(path, error)),
        }
    }
    Err(io(
        path,
        std::io::Error::other("no existing parent folder to watch"),
    ))
}
fn failure(path: &Path, error: notify::Error) -> HostError {
    io(path, std::io::Error::other(error.to_string()))
}
fn disconnected() -> HostError {
    io(
        Path::new("watch"),
        std::io::Error::other("file-event channel closed"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, DataChange, Flag, ModifyKind};

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("canoa-watch-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn directory_set_keeps_flat_roots_and_skips_ignored_or_linked_subfolders() {
        let root = folder("directories");
        for path in ["live/sub", "node_modules/pkg", ".canoa/cache"] {
            std::fs::create_dir_all(root.join(path)).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("live"), root.join("link")).unwrap();
        let selected = folders(std::slice::from_ref(&root), std::slice::from_ref(&root)).unwrap();
        assert_eq!(
            selected,
            BTreeSet::from([root.clone(), root.join("live"), root.join("live/sub")])
        );
        let missing = root.join("missing/deep");
        assert_eq!(
            folders(&[missing], &[]).unwrap(),
            BTreeSet::from([root.clone()])
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn errors_and_pathless_rescans_are_never_filtered_out() {
        let access = Event::new(EventKind::Access(AccessKind::Any));
        assert!(!accept_event(&Ok(access.clone())));
        let rescan = access.set_flag(Flag::Rescan);
        assert!(accept_event(&Ok(rescan.clone())));
        let mut batch = Batch::default();
        batch.push(Ok(rescan));
        assert!(batch.rescan);
        assert!(batch.paths.is_empty());
        batch.push(Err(notify::Error::generic("lost events")));
        assert!(batch.directory_change);
    }

    #[test]
    fn quiet_batches_are_sorted_and_rescans_return_watched_folders() {
        let root = folder("batches");
        let mut watcher = Watch::new(std::slice::from_ref(&root), &[]).unwrap();
        let (sender, receiver) = mpsc::channel();
        watcher.events = receiver;
        for name in ["b.cn", "a.cn", "b.cn"] {
            sender
                .send(Ok(Event::new(EventKind::Modify(ModifyKind::Data(
                    DataChange::Content,
                )))
                .add_path(root.join(name))))
                .unwrap();
        }
        let start = std::time::Instant::now();
        assert_eq!(
            watcher.next_changes().unwrap().unwrap(),
            [root.join("a.cn"), root.join("b.cn")]
        );
        assert!(start.elapsed() >= QUIET);
        sender
            .send(Err(notify::Error::generic("lost events")))
            .unwrap();
        assert_eq!(
            watcher.next_changes().unwrap().unwrap().as_slice(),
            std::slice::from_ref(&root)
        );
        drop(watcher);
        std::fs::remove_dir_all(root).unwrap();
    }
}
