//! The host layer (architecture, section 13; TOOL3): the only crate that touches files, folders,
//! processes and the clock. It decides nothing about a program: it moves bytes between the disk, the
//! processes and `canoa_project`.

// The one crate that touches the machine (architecture, section 19, rule 2).
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

mod api;
mod child;
mod scaffold;
mod scratch;
pub use api::apply_recorded_apis;
pub use child::Child;
pub use scaffold::write_new_project;
pub use scratch::{
    ScratchFailure, ScratchLaunch, ScratchPrepared, check_scratch_tools, prepare_scratch,
};
mod lsp;
mod mirror;
mod packages;
mod registry;
pub use mirror::{apply_typescript_mirror, apply_typescript_mirror_result};
pub use packages::{
    Access, NativeClass, NativeKind, NativeName, NativePlace, Operand, Packages, Written,
    native_module,
};
pub use registry::{Client, ModulesLock, Outcome, lock_modules, npm_settings};
mod typescript;
mod watch;
pub use lsp::{lsp_log, read_frame, tool_log, with_stdio, write_frame};
pub use typescript::{
    CHECK_FOLDER, CheckFolder, EditorTsc, SUPPORTED_TSC, check_file, check_typescript,
    check_typescript_folder, editor_tsc, write_check_file,
};

pub use watch::{Watch, interrupted, local_time, watch, watch_interrupts};

use std::collections::HashSet;
use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use canoa_project::{Platform, TestCapture, TestExit, WritePlan, is_header_line};

/// The file of PRJ6 in each output folder.
pub const MANIFEST: &str = ".canoa-manifest.json";

/// The one error type of the host: what failed, and on which path or program.
#[derive(Debug)]
pub enum HostError {
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    // spec gap: `set_not_utf8` takes the valid text before the first bad byte (section 12.2), and a
    // command reads each file one time (section 13.1, point 5), so the error carries that text.
    /// `valid_up_to`: the offset of the first byte that is not part of well-formed UTF-8; `prefix`: the text before it.
    NotUtf8 {
        path: PathBuf,
        valid_up_to: u32,
        prefix: Arc<str>,
    },
    /// Larger than `u32::MAX` bytes (section 5.1).
    TooLarge { path: PathBuf },
    /// An existing unlisted output without the generated header (PRJ6).
    NotOurs(PathBuf),
    Spawn {
        program: PathBuf,
        error: std::io::Error,
    },
}

/// The message that the CLI prints before it exits with 2 (architecture, section 13).
impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            HostError::NotUtf8 {
                path, valid_up_to, ..
            } => {
                write!(
                    f,
                    "{}: the byte at offset {valid_up_to} is not UTF-8",
                    path.display()
                )
            }
            HostError::TooLarge { path } => {
                write!(
                    f,
                    "{}: the file has more than {} bytes",
                    path.display(),
                    u32::MAX
                )
            }
            HostError::NotOurs(path) => write!(
                f,
                "`{}` exists and canoa did not write it. Move it, or choose another output folder.",
                path.display()
            ),
            HostError::Spawn { program, error } => {
                write!(f, "{}: cannot start: {error}", program.display())
            }
        }
    }
}

pub(crate) fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn io(path: &Path, error: std::io::Error) -> HostError {
    HostError::Io {
        path: path.to_path_buf(),
        error,
    }
}

/// `None` when the file does not exist.
pub fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, HostError> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io(path, error)),
    };
    let too_large = || HostError::TooLarge {
        path: path.to_path_buf(),
    };
    let len = file.metadata().map_err(|error| io(path, error))?.len();
    if len > u64::from(u32::MAX) {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.read_to_end(&mut bytes)
        .map_err(|error| io(path, error))?;
    if bytes.len() > u32::MAX as usize {
        return Err(too_large());
    }
    Ok(Some(bytes))
}

/// `None` when the file does not exist, or the valid prefix in a `NotUtf8` error.
pub fn read_text(path: &Path) -> Result<Option<Arc<str>>, HostError> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(None);
    };
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Some(text.into())),
        Err(error) => {
            let valid_up_to = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid_up_to);
            Err(HostError::NotUtf8 {
                path: path.to_path_buf(),
                valid_up_to: valid_up_to as u32,
                prefix: String::from_utf8(bytes).unwrap_or_default().into(),
            })
        }
    }
}

/// Every `.cn` and `.canoa` file under the folders, sorted by path. It skips `node_modules` and `.canoa`,
/// and it does not follow a symbolic link to a folder, so a walk always ends (section 13.1, point 3).
pub struct Sources {
    pub files: Vec<PathBuf>,
    pub missing: Vec<PathBuf>,
}

pub fn find_sources(dirs: &[PathBuf]) -> Result<Sources, HostError> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    let mut stack = Vec::new();
    for dir in dirs {
        match std::fs::metadata(dir) {
            Ok(meta) if meta.is_dir() => stack.push(dir.clone()),
            Ok(_) => missing.push(dir.clone()),
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                missing.push(dir.clone())
            }
            Err(error) => return Err(io(dir, error)),
        }
    }
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|error| io(&dir, error))? {
            let entry = entry.map_err(|error| io(&dir, error))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|error| io(&path, error))?;
            if kind.is_dir() {
                let name = entry.file_name();
                if name != "node_modules" && name != ".canoa" {
                    stack.push(path);
                }
            } else if is_source(&path) && (kind.is_file() || path.is_file()) {
                found.push(path);
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(Sources {
        files: found,
        missing,
    })
}

/// Gives the workspace the native files that its modules import (FFI4). The caller sets the source texts first.
pub fn load_natives(
    workspace: &mut canoa_project::Workspace,
    root: &Path,
) -> Result<(), HostError> {
    let snapshot = workspace.snapshot();
    let named = snapshot.extern_files().into_iter();
    let mut paths = snapshot.native_imports();
    paths.extend(named.map(|path| extern_file(root, &path)));
    let mut natives = canoa_project::Natives::new();
    for path in paths {
        if let Some(text) = read_text(&root.join(&path))? {
            natives.insert(path.into(), text);
        }
    }
    workspace.set_natives(natives);
    Ok(())
}

/// The workspace path, in the spelling of the disk, of the file that an `extern fn` names with `path`; `path` itself when
/// there is none. A disk that ignores case finds a file under a name that another disk does not.
pub fn extern_file(root: &Path, path: &str) -> String {
    let (folder, _) = path.split_at(path.rfind('/').map_or(0, |at| at + 1));
    // The caller reads the path next, and that reports a folder with no access.
    let entries = folder_entries(&root.join(folder)).ok().flatten();
    let files: Vec<_> = (entries.into_iter().flatten())
        .filter(|(_, directory)| !directory)
        .filter_map(|(path, _)| Some(format!("{folder}{}", path.file_name()?.to_str()?)))
        .collect();
    canoa_project::find_extern_file(path, files.iter().map(String::as_str))
        .unwrap_or(path)
        .into()
}

fn is_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "cn" || ext == "canoa")
}

/// Directory classification for event hints; this never compares file times.
pub fn is_directory(path: &Path) -> Result<bool, HostError> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(false)
        }
        Err(error) => Err(io(path, error)),
    }
}

/// Whether any entry occupies a path, including a dangling symbolic link.
pub fn path_exists(path: &Path) -> Result<bool, HostError> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io(path, error)),
    }
}

/// The build files next to a `canoa.json`, for the default of `src` (cli-and-projects, section 5.4, rule 3).
pub fn build_files(manifest: &Path) -> Vec<&'static str> {
    canoa_project::BUILD_FILES
        .into_iter()
        .filter(|name| manifest.with_file_name(name).is_file())
        .collect()
}

/// Resolves an existing path through symbolic links; a missing path is not an I/O failure.
pub fn canonical_path(path: &Path) -> Result<Option<PathBuf>, HostError> {
    match std::fs::canonicalize(path) {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(path, error)),
    }
}

/// The path with the symbolic links of its existing part resolved. The rest need not exist yet.
pub fn real_path(path: &Path) -> PathBuf {
    // A relative path has no existing part of its own when its first folder is missing.
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.ancestors()
        .find_map(|part| {
            let rest = path.strip_prefix(part).ok()?;
            // A path without a rest takes no `/` at its end.
            Some(tool_path(part).ok()?.join(rest).components().collect())
        })
        .unwrap_or_else(|| path.clone())
}

/// The real path in the form that native tools take: they do not read the `\\?\` form of Windows.
pub(crate) fn tool_path(path: &Path) -> std::io::Result<PathBuf> {
    let path = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    let path = {
        let text = path.to_string_lossy();
        PathBuf::from(if let Some(tail) = text.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{tail}")
        } else {
            text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
        })
    };
    Ok(path)
}

/// A named process setting; callers choose which settings belong in their metadata.
pub fn environment_variable(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// Entries of a folder in path order; `None` for a missing folder.
/// The boolean identifies directories, without following symbolic links.
pub fn folder_entries(path: &Path) -> Result<Option<Vec<(PathBuf, bool)>>, HostError> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io(path, error)),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| io(path, error))?;
        let kind = entry
            .file_type()
            .map_err(|error| io(&entry.path(), error))?;
        found.push((entry.path(), kind.is_dir()));
    }
    found.sort();
    Ok(Some(found))
}

/// Makes a scratch folder empty. A link inside it is removed, never the files behind it.
pub fn fresh_folder(path: &Path) -> Result<(), HostError> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(io(path, error)),
        _ => {}
    }
    std::fs::create_dir_all(path).map_err(|error| io(path, error))
}

/// Creates a user-owned file exactly once; an existing path is never opened for writing.
pub fn create_file(path: &Path, bytes: &[u8]) -> Result<bool, HostError> {
    create_file_mode(path, bytes, false)
}
fn create_file_mode(path: &Path, bytes: &[u8], executable: bool) -> Result<bool, HostError> {
    use std::io::Write;
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|error| io(parent, error))?;
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(false),
        // Windows reports an occupied directory as PermissionDenied, not AlreadyExists.
        Err(_) if path_exists(path)? => return Ok(false),
        Err(error) => return Err(io(path, error)),
    };
    let written = file.write_all(bytes).and_then(|()| {
        #[cfg(unix)]
        if executable {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(not(unix))]
        let _ = executable;
        Ok(())
    });
    if let Err(error) = written {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(io(path, error));
    }
    Ok(true)
}

/// Serializes tools that share a reserved scratch directory across processes.
pub(crate) fn lock_tool_folder(folder: &Path) -> Result<File, HostError> {
    let file = lock_file(folder)?;
    file.lock()
        .map_err(|error| io(&folder.join(".lock"), error))?;
    Ok(file)
}

fn lock_file(folder: &Path) -> Result<File, HostError> {
    std::fs::create_dir_all(folder).map_err(|error| io(folder, error))?;
    let path = folder.join(".lock");
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|error| io(&path, error))
}

/// Completed paths and failures from one output plan.
#[derive(Debug, Default)]
pub struct ApplyResult {
    pub paths: Vec<PathBuf>,
    /// Listed files that are no output any more and have no header now: they stay (PRJ6).
    pub kept: Vec<PathBuf>,
    pub errors: Vec<HostError>,
}

/// Executes every independent operation; writes the manifest only after complete success.
pub fn apply(dir: &Path, plan: &WritePlan<'_>) -> ApplyResult {
    let mut result = ApplyResult::default();
    if !plan.tool_folder {
        for path in &plan.fresh {
            let path = dir.join(&**path);
            let check = (|| {
                if path.try_exists().map_err(|error| io(&path, error))?
                    && !starts_with_header(&path)?
                {
                    return Err(HostError::NotOurs(path.clone()));
                }
                Ok(())
            })();
            if let Err(error) = check {
                result.errors.push(error);
            }
        }
        if !result.errors.is_empty() {
            return result;
        }
    }
    for file in &plan.write {
        let path = dir.join(&*file.path);
        match write_if_changed(&path, file.text.as_bytes()) {
            Ok(true) => result.paths.push(path),
            Ok(false) => {}
            Err(error) => result.errors.push(error),
        }
    }
    // On a file system that ignores case, the old path of a renamed module names its new file.
    let live: HashSet<PathBuf> = if plan.remove.is_empty() {
        HashSet::new()
    } else {
        (plan.write.iter())
            .filter_map(|file| std::fs::canonicalize(dir.join(&*file.path)).ok())
            .collect()
    };
    for path in &plan.remove {
        let path = dir.join(&**path);
        if std::fs::canonicalize(&path).is_ok_and(|real| live.contains(&real)) {
            continue;
        }
        let removed = (|| {
            if !plan.tool_folder && !starts_with_header(&path)? {
                if path_exists(&path)? {
                    result.kept.push(path.clone());
                }
            } else {
                match std::fs::remove_file(&path) {
                    Ok(()) => return Ok(true),
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(io(&path, error)),
                }
            }
            Ok(false)
        })();
        match removed {
            Ok(true) => result.paths.push(path),
            Ok(false) => {}
            Err(error) => result.errors.push(error),
        }
    }
    if result.errors.is_empty() {
        let path = dir.join(MANIFEST);
        match write_if_changed(&path, plan.manifest.to_json().as_bytes()) {
            Ok(true) => result.paths.push(path),
            Ok(false) => {}
            Err(error) => result.errors.push(error),
        }
    }
    result.paths.sort();
    result
}

/// An equal file keeps its time. Else the bytes go to a temporary file in the same folder, which is
/// renamed to the path, so a reader never sees half a file.
fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<bool, HostError> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TEMP_ID: AtomicU64 = AtomicU64::new(0);

    match std::fs::read(path) {
        Ok(old) if old == bytes => return Ok(false),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(io(path, error)),
    }
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|error| io(folder, error))?;
    let pid = std::process::id();
    let mut temp = folder.join(format!(".canoa-{pid}.tmp"));
    let mut file = loop {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => break file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                temp = folder.join(format!(
                    ".canoa-{pid}.{}.tmp",
                    TEMP_ID.fetch_add(1, Ordering::Relaxed)
                ));
            }
            Err(error) => return Err(io(path, error)),
        }
    };
    if let Err(error) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(&temp);
        return Err(io(path, error));
    }
    drop(file);
    if let Ok(metadata) = std::fs::metadata(path) {
        std::fs::set_permissions(&temp, metadata.permissions()).map_err(|error| {
            let _ = std::fs::remove_file(&temp);
            io(path, error)
        })?;
    }
    std::fs::rename(&temp, path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        io(path, error)
    })?;
    Ok(true)
}

/// Atomically update a compiler-owned tool configuration, preserving equal bytes.
/// Callers must restrict this to reserved tool paths, never user source or manifests.
pub fn write_tool_text(path: &Path, text: &str) -> Result<bool, HostError> {
    write_if_changed(path, text.as_bytes())
}

/// Replaces source text only if the file still matches the checked snapshot.
/// Uses the same temporary-file and rename path as generated outputs.
pub fn replace_source(path: &Path, expected: &str, text: &str) -> Result<bool, HostError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| io(path, error))?;
    if !metadata.is_file()
        || std::fs::read(path).map_err(|error| io(path, error))? != expected.as_bytes()
    {
        return Err(io(
            path,
            std::io::Error::other("source changed since it was checked, or is not a regular file"),
        ));
    }
    write_if_changed(path, text.as_bytes())
}

/// Whether the file exists and its first line is the header line of PRJ6.
fn starts_with_header(path: &Path) -> Result<bool, HostError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(io(path, error)),
    };
    let line = bytes
        .split(|&byte| byte == b'\n')
        .next()
        .unwrap_or_default();
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    Ok(std::str::from_utf8(line).is_ok_and(is_header_line))
}

pub struct ToolRun {
    pub status: Option<i32>,
    /// The signal that ended the process, when it has no status.
    pub signal: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl ToolRun {
    /// The run of a test program.
    pub fn into_capture(self) -> TestCapture {
        TestCapture {
            exit: test_exit(self.status, self.signal),
            stdout: self.stdout.into_bytes(),
            stderr: self.stderr.into_bytes(),
        }
    }
}

/// Runs a program to its end, with no input. `None` waits with no limit. Standard output and standard
/// error are read on two threads, so a full pipe never stops the tool (section 13.2).
pub fn run(
    program: &Path,
    args: &[&str],
    dir: &Path,
    limit: Option<Duration>,
) -> Result<ToolRun, HostError> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| HostError::Spawn {
            program: program.to_path_buf(),
            error,
        })?;
    let stdout = child.stdout.take().map(read_all);
    let stderr = child.stderr.take().map(read_all);
    let (status, timed_out) = wait(&mut child, limit).map_err(|error| io(program, error))?;
    let text = |reader: Option<JoinHandle<Vec<u8>>>| {
        let bytes = reader
            .and_then(|reader| reader.join().ok())
            .unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(ToolRun {
        status: status.and_then(|status| status.code()),
        signal: status.and_then(signal_of),
        stdout: text(stdout),
        stderr: text(stderr),
        timed_out,
    })
}

fn read_all(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

#[cfg(unix)]
fn signal_of(status: ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(&status)
}

/// Windows has no signals.
#[cfg(not(unix))]
fn signal_of(_: ExitStatus) -> Option<i32> {
    None
}

/// How a test program ended (execution, section 8.6).
fn test_exit(status: Option<i32>, signal: Option<i32>) -> TestExit {
    match (status, signal) {
        (None, Some(signal)) => TestExit::Signal(signal),
        (code, _) => TestExit::Code(code.unwrap_or(1)),
    }
}

/// With a limit, a process that is still running when the time is over is stopped: `(None, true)`.
fn wait(
    child: &mut std::process::Child,
    limit: Option<Duration>,
) -> std::io::Result<(Option<ExitStatus>, bool)> {
    let Some(limit) = limit else {
        return Ok((Some(child.wait()?), false));
    };
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((Some(status), false));
        }
        if start.elapsed() >= limit {
            let _ = child.kill();
            child.wait()?;
            return Ok((None, true));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The system that a native test program of this machine runs on.
pub fn system_platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else if cfg!(target_os = "linux") {
        Platform::Linux
    } else if cfg!(target_os = "ios") {
        Platform::Ios
    } else {
        Platform::OtherSystem
    }
}

/// The thread count: `std::thread::available_parallelism`, or 1.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Runs the work of a client on a stack of `STACK_SIZE` (architecture, section 5.8). The main thread has it on Linux
/// and macOS, and only 1 MB on Windows.
pub fn on_work_thread<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    if !cfg!(windows) {
        // glibc gives another thread an arena of its own, and `check` takes 2 to 5 % more time with it.
        return work();
    }
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("main".into())
            .stack_size(canoa_project::STACK_SIZE)
            .spawn_scoped(scope, work)
            .expect("a thread starts")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

// spec gap: a client turns paths into workspace paths and finds the root `canoa.json` from where it
// runs (architecture, sections 12.8 and 13.1), and only the host may read the environment
// (section 19, rule 2), so the host gives the current folder.
/// The folder that the command runs in, as an absolute path.
pub fn current_dir() -> Result<PathBuf, HostError> {
    std::env::current_dir().map_err(|error| HostError::Io {
        path: PathBuf::from("."),
        error,
    })
}

// spec gap: `canoa_conformance` has arguments and may not use `lexopt` (architecture, section 4.1),
// and only the host may read the environment (section 19, rule 2), so the host gives them.
/// The arguments of the process, without the name of the program.
pub fn args() -> Vec<OsString> {
    std::env::args_os().skip(1).collect()
}

/// A Unicode environment value, or none when absent or not Unicode.
pub fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The real path of the running executable (TOOL5).
pub fn exe_path() -> Result<PathBuf, HostError> {
    let path = std::env::current_exe().map_err(|error| io(Path::new("canoa"), error))?;
    std::fs::canonicalize(&path).map_err(|error| io(&path, error))
}

/// Whether the human diagnostic stream is a terminal.
pub fn stderr_is_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stderr().is_terminal()
}

/// The one clock of the clients: `--timings` (TOOL5) measures each phase with it.
pub struct Stopwatch(Instant);

impl Stopwatch {
    pub fn start() -> Stopwatch {
        Stopwatch(Instant::now())
    }

    pub fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use canoa_project::{Manifest, OutputFile, plan_writes};

    use super::*;

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("canoa-host-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        std::fs::write(path, bytes).expect("a file");
    }

    fn output(path: &str, text: &str) -> OutputFile {
        OutputFile {
            path: path.into(),
            text: format!("// Generated by canoa from src/main.cn. Do not edit.\n{text}"),
            map: Default::default(),
            type_text: Vec::new(),
        }
    }

    fn names(dir: &Path, paths: &[PathBuf]) -> Vec<String> {
        let names = paths.iter().map(|path| {
            path.strip_prefix(dir)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/")
        });
        names.collect()
    }

    fn applied(dir: &Path, plan: &WritePlan<'_>) -> Vec<PathBuf> {
        let result = apply(dir, plan);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        result.paths
    }

    #[test]
    fn an_error_names_its_path() {
        let path = Path::new("workspace").join("src").join("main.cn");
        let error = HostError::NotUtf8 {
            path: path.clone(),
            valid_up_to: 7,
            prefix: Arc::from("fn main"),
        };
        assert_eq!(
            error.to_string(),
            format!("{}: the byte at offset 7 is not UTF-8", path.display())
        );
    }

    #[test]
    fn source_replacement_rejects_stale_missing_and_non_regular_files() {
        let dir = folder("replace-source");
        let path = dir.join("main.cn");
        write(&path, b"old");
        assert!(replace_source(&path, "stale", "replacement").is_err());
        assert_eq!(read_text(&path).unwrap().as_deref(), Some("old"));
        assert!(replace_source(&dir.join("missing.cn"), "", "new").is_err());
        assert!(replace_source(&dir, "", "new").is_err());
        assert!(replace_source(&path, "old", "new").unwrap());
        assert!(!replace_source(&path, "new", "new").unwrap());
        assert_eq!(read_text(&path).unwrap().as_deref(), Some("new"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
            replace_source(&path, "new", "last").unwrap();
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o640
            );
            let link = dir.join("link.cn");
            symlink(&path, &link).unwrap();
            assert!(replace_source(&link, "last", "replacement").is_err());
            assert_eq!(read_text(&path).unwrap().as_deref(), Some("last"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn setup_creates_only_missing_files_and_lists_folders_in_order() {
        let dir = folder("setup");
        let path = dir.join("nested/user.txt");
        assert!(create_file(&path, b"first").unwrap());
        assert!(!create_file(&path, b"second").unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"first");
        assert!(path_exists(&path).unwrap());
        assert!(!path_exists(&dir.join("missing")).unwrap());
        assert!(folder_entries(&dir.join("missing")).unwrap().is_none());
        assert!(folder_entries(&path).is_err());
        write(&dir.join("a.txt"), b"a");
        let entries = folder_entries(&dir).unwrap().unwrap();
        assert_eq!(
            entries,
            [(dir.join("a.txt"), false), (dir.join("nested"), true)]
        );
        assert!(!create_file(&dir.join("nested"), b"file").unwrap());
        #[cfg(unix)]
        {
            let link = dir.join("dangling");
            std::os::unix::fs::symlink("absent", &link).unwrap();
            assert!(path_exists(&link).unwrap());
            assert!(!create_file(&link, b"replacement").unwrap());
            assert!(!dir.join("absent").exists());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn atomic_writes_never_overwrite_existing_temporary_paths() {
        let dir = folder("temp-collision");
        let path = dir.join("main.cn");
        let pid = std::process::id();
        let legacy = dir.join(format!(".main.cn.{pid}.tmp"));
        let occupied = dir.join(format!(".canoa-{pid}.tmp"));
        write(&path, b"original");
        write(&legacy, b"legacy user file");
        write(&occupied, b"user file");
        assert!(replace_source(&path, "original", "updated").unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"updated");
        assert_eq!(std::fs::read(&legacy).unwrap(), b"legacy user file");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"user file");
        #[cfg(unix)]
        {
            std::fs::remove_file(&occupied).unwrap();
            let target = dir.join("user.txt");
            write(&target, b"protected");
            std::os::unix::fs::symlink(&target, &occupied).unwrap();
            assert!(replace_source(&path, "updated", "last").unwrap());
            assert_eq!(std::fs::read(&target).unwrap(), b"protected");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn there_is_at_least_one_thread() {
        assert!(threads() >= 1);
    }

    #[test]
    fn read_text_gives_the_text_none_or_the_valid_prefix() {
        let dir = folder("read");
        write(&dir.join("a.cn"), "fn é() {}".as_bytes());
        write(&dir.join("b.cn"), b"ab\ncd\xff\xfe");
        assert_eq!(
            read_text(&dir.join("a.cn")).expect("a text").as_deref(),
            Some("fn é() {}")
        );
        assert!(
            read_text(&dir.join("missing.cn"))
                .expect("no error")
                .is_none()
        );
        match read_text(&dir.join("b.cn")) {
            Err(HostError::NotUtf8 {
                valid_up_to,
                prefix,
                ..
            }) => assert_eq!((valid_up_to, &*prefix), (5, "ab\ncd")),
            _ => panic!("expected NotUtf8"),
        }
        assert!(matches!(read_text(&dir), Err(HostError::Io { .. })));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_sources_walks_the_folders_in_path_order() {
        let dir = folder("find");
        for path in [
            "src/main.cn",
            "src/b/util.canoa",
            "src/a.cn.ts",
            "src/node_modules/x.cn",
            "src/.canoa/y.cn",
            "src/b/c/d.cn",
        ] {
            write(&dir.join(path), b"");
        }
        let found = find_sources(&[dir.join("src")]).expect("sources");
        assert_eq!(
            names(&dir, &found.files),
            ["src/b/c/d.cn", "src/b/util.canoa", "src/main.cn"]
        );
        assert!(found.missing.is_empty());
        let absent = find_sources(&[dir.join("none"), dir.join("src/main.cn")])
            .expect("missing folders are not I/O errors");
        assert!(absent.files.is_empty());
        assert_eq!(absent.missing, [dir.join("none"), dir.join("src/main.cn")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_writes_changed_files_and_removes_only_its_own() {
        let dir = folder("apply");
        let owner = "../canoa.json";
        let first = [
            output("main.cn.ts", "1"),
            output("old.cn.ts", "2"),
            output("keep.cn.ts", "3"),
        ];
        let plan = plan_writes(&first, &Manifest::default(), owner, false).expect("owned folder");
        let done = applied(&dir, &plan);
        assert_eq!(
            names(&dir, &done),
            [
                ".canoa-manifest.json",
                "keep.cn.ts",
                "main.cn.ts",
                "old.cn.ts"
            ]
        );
        let manifest = Manifest::from_json(
            &read_text(&dir.join(MANIFEST))
                .expect("read")
                .expect("a manifest"),
        );
        assert_eq!(manifest, plan.manifest);

        // The same outputs: nothing is written again.
        assert_eq!(
            applied(
                &dir,
                &plan_writes(&first, &manifest, owner, false).expect("owned folder")
            ),
            Vec::<PathBuf>::new()
        );

        // A file that the user wrote over loses its header: it stays. A file not in the manifest stays.
        write(&dir.join("keep.cn.ts"), b"my own text\n");
        write(
            &dir.join("user.ts"),
            b"// Generated by canoa from x.cn. Do not edit.\n",
        );
        let second = [
            output("main.cn.ts", "changed"),
            output("api/new.cn.ts", "4"),
        ];
        let result = apply(
            &dir,
            &plan_writes(&second, &manifest, owner, false).expect("owned folder"),
        );
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.kept, [dir.join("keep.cn.ts")]);
        let done = result.paths;
        assert_eq!(
            names(&dir, &done),
            [
                ".canoa-manifest.json",
                "api/new.cn.ts",
                "main.cn.ts",
                "old.cn.ts"
            ]
        );
        assert!(!dir.join("old.cn.ts").exists());
        assert_eq!(
            std::fs::read(dir.join("keep.cn.ts")).expect("kept"),
            b"my own text\n"
        );
        assert!(dir.join("user.ts").exists());
        let text = read_text(&dir.join("main.cn.ts"))
            .expect("read")
            .expect("a file");
        assert!(text.ends_with("changed"));
        let left: Vec<_> = std::fs::read_dir(&dir)
            .expect("a folder")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert!(
            left.iter()
                .all(|name| !name.to_string_lossy().ends_with(".tmp"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn run_reads_both_pipes_and_stops_at_the_limit() {
        let dir = folder("run");
        let sh = Path::new("/bin/sh");
        let done = run(
            sh,
            &["-c", "printf out; printf err >&2; exit 3"],
            &dir,
            None,
        )
        .expect("a run");
        assert_eq!(
            (
                done.status,
                done.stdout.as_str(),
                done.stderr.as_str(),
                done.timed_out
            ),
            (Some(3), "out", "err", false)
        );
        let killed = run(sh, &["-c", "kill -KILL $$"], &dir, None).expect("a run");
        assert_eq!((killed.status, killed.signal), (None, Some(9)));
        assert_eq!(killed.into_capture().exit, TestExit::Signal(9));
        let slow = run(
            sh,
            &["-c", "exec sleep 5"],
            &dir,
            Some(Duration::from_millis(100)),
        )
        .expect("a run");
        assert_eq!((slow.status, slow.timed_out), (None, true));
        let missing = run(&dir.join("no-such-tool"), &[], &dir, None);
        assert!(matches!(missing, Err(HostError::Spawn { .. })));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn fresh_user_outputs_stop_the_plan_before_any_write() {
        let dir = folder("user-output");
        write(&dir.join("user.ts"), b"user source\n");
        let outputs = [
            output("added.ts", "generated"),
            output("user.ts", "replaced"),
        ];
        let plan = plan_writes(&outputs, &Manifest::default(), "../canoa.json", false).unwrap();
        assert!(
            matches!(apply(&dir, &plan).errors.as_slice(), [HostError::NotOurs(path)] if *path == dir.join("user.ts"))
        );
        assert!(!dir.join("added.ts").exists());
        assert!(!dir.join(MANIFEST).exists());
        assert_eq!(
            std::fs::read(dir.join("user.ts")).unwrap(),
            b"user source\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The new name of a module can be the same file as its old name: `Todo.cn` to `todo.cn` where the file
    /// system ignores case. A linked folder shows it on every system.
    #[cfg(unix)]
    #[test]
    fn a_removed_path_that_names_a_new_output_stays() {
        let dir = folder("renamed-case");
        std::fs::create_dir(dir.join("new")).unwrap();
        std::os::unix::fs::symlink("new", dir.join("Old")).unwrap();
        let before = Manifest {
            owner: "../canoa.json".into(),
            files: vec![("Old/a.cn.ts".into(), 0)],
            ..Manifest::default()
        };
        let outputs = [output("new/a.cn.ts", "x")];
        let plan = plan_writes(&outputs, &before, "../canoa.json", false).unwrap();
        applied(&dir, &plan);
        assert!(dir.join("new/a.cn.ts").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_real_path_resolves_the_links_before_a_missing_folder() {
        let dir = folder("real-path");
        std::fs::create_dir_all(dir.join("deep/er")).unwrap();
        std::os::unix::fs::symlink("deep/er", dir.join("link")).unwrap();
        let real = std::fs::canonicalize(&dir).unwrap().join("deep/er");
        assert_eq!(real_path(&dir.join("link/new/out")), real.join("new/out"));
        assert_eq!(real_path(&dir.join("link")), real);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tool_plans_remove_listed_copies_without_headers() {
        let dir = folder("tool-copy");
        write(&dir.join("old.json"), b"{}\n");
        let before = Manifest {
            owner: "../canoa.json".into(),
            files: vec![("old.json".into(), 0)],
            ..Manifest::default()
        };
        let outputs = [OutputFile {
            path: "new.json".into(),
            text: "[]\n".into(),
            map: Default::default(),
            type_text: Vec::new(),
        }];
        let plan = plan_writes(&outputs, &before, "../canoa.json", true).unwrap();
        applied(&dir, &plan);
        assert!(!dir.join("old.json").exists());
        assert_eq!(std::fs::read(dir.join("new.json")).unwrap(), b"[]\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_writes_preserve_the_manifest_and_allow_other_files() {
        let dir = folder("partial-write");
        write(&dir.join("blocked"), b"not a directory");
        write(&dir.join(MANIFEST), b"previous manifest");
        let outputs = [output("blocked/a.ts", "first"), output("ok.ts", "second")];
        let plan = plan_writes(&outputs, &Manifest::default(), "../canoa.json", true).unwrap();
        let result = apply(&dir, &plan);
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.paths, [dir.join("ok.ts")]);
        assert!(dir.join("ok.ts").is_file());
        assert_eq!(
            std::fs::read(dir.join(MANIFEST)).unwrap(),
            b"previous manifest"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn declaration_mirror_owns_its_folder_without_removing_native_maps() {
        let dir = folder("mirror-ownership");
        let native = dir.join(".canoa/maps/ts/source.json");
        write(&native, b"user map");
        let output = |path: &str, text: &str| canoa_project::OutputFile {
            path: path.into(),
            text: text.into(),
            map: Default::default(),
            type_text: Vec::new(),
        };
        let files = vec![
            output(
                "types/src/api.d.cn.ts",
                "// Generated by canoa from src/api.cn. Do not edit.\nexport type User = string;\n",
            ),
            output(
                "types/cn_rt.d.ts",
                "// Generated by canoa from canoa.json. Do not edit.\nexport {};\n",
            ),
            output(
                "tsconfig.json",
                "// Generated by canoa from canoa.json. Do not edit.\n{}\n",
            ),
        ];
        assert!(apply_typescript_mirror(&dir, &files).is_empty());
        assert!(dir.join(".canoa/types/src/api.d.cn.ts").is_file());
        assert!(apply_typescript_mirror(&dir, &files[1..]).is_empty());
        assert!(!dir.join(".canoa/types/src/api.d.cn.ts").exists());
        assert_eq!(std::fs::read(native).unwrap(), b"user map");
        assert!(dir.join(".canoa/types/cn_rt.d.ts").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

mod native;
pub use native::check_native;
