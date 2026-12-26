//! Tier-2 work owns an immutable snapshot and never blocks the protocol loop.
use canoa_base::{Diagnostic, FileId};
use canoa_host::CheckFolder;
use canoa_project::{BuildOptions, CopyEntry, FactsMode, Files, Goal, Request, Snapshot};
use std::sync::{Arc, mpsc};

/// A job runs steps of the compiler, so its thread has their stack (architecture, section 5.8).
fn start_thread(job: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(canoa_base::STACK_SIZE)
        .spawn(job)
        .expect("a thread starts");
}

/// The diagnostics and the copies of the files of a tier-2 job.
type TierResult = (Vec<(FileId, Diagnostic)>, Vec<CopyEntry>);

pub(crate) struct Job {
    pub snapshot: Arc<Snapshot>,
    receiver: mpsc::Receiver<TierResult>,
}
impl Job {
    pub fn start(snapshot: Arc<Snapshot>, files: Vec<FileId>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let work = snapshot.clone();
        start_thread(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                canoa_base::fault("tier-2");
                let mut diagnostics = Vec::new();
                let mut copies = Vec::new();
                for file in files {
                    let built = work.build(&Request {
                        files: Files::One(file),
                        goal: Goal::Copies,
                        options: BuildOptions {
                            debug: true,
                            ownership: true,
                            facts: FactsMode::Inferred,
                            probe: false,
                        },
                    });
                    copies.extend(canoa_project::copy_entries(
                        &work,
                        &built,
                        Some(&[file]),
                        true,
                    ));
                    for diagnostic in built.diagnostics {
                        if !diagnostics.contains(&diagnostic) {
                            diagnostics.push(diagnostic);
                        }
                    }
                }
                (diagnostics, copies)
            }));
            let result = result.unwrap_or_else(|panic| {
                canoa_host::lsp_log(&crate::panic_message(panic.as_ref()));
                TierResult::default()
            });
            let _ = sender.send(result);
        });
        Self { snapshot, receiver }
    }
    pub fn poll(&self) -> Option<TierResult> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                canoa_host::lsp_log("A tier-2 worker ended without a result.");
                Some(TierResult::default())
            }
        }
    }
}

/// The diagnostics of a stage-B job, and what it wrote in the check folder.
type StageResult = (Vec<(FileId, Diagnostic)>, Option<CheckFolder>);

/// Save-triggered native checking is serialized separately from facts work.
pub(crate) struct StageJob {
    pub snapshot: Arc<Snapshot>,
    receiver: mpsc::Receiver<StageResult>,
}
impl StageJob {
    pub fn start(snapshot: Arc<Snapshot>, root: std::path::PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel();
        let work = snapshot.clone();
        start_thread(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let (result, folder) = canoa_host::check_typescript_folder(&work, &root);
                let result = result.unwrap_or_else(|error| {
                    canoa_host::lsp_log(&error.to_string());
                    canoa_project::typescript_unchecked(
                        &work,
                        &error.to_string(),
                        false,
                        Vec::new(),
                    )
                });
                let diagnostics = result
                    .diagnostics
                    .into_iter()
                    .filter_map(|(place, diagnostic)| match place {
                        canoa_project::ToolPlace::File(file) => Some((file, diagnostic)),
                        canoa_project::ToolPlace::Native(..) => None,
                    })
                    .collect();
                (diagnostics, folder)
            }));
            let result = result.unwrap_or_else(|panic| {
                canoa_host::lsp_log(&crate::panic_message(panic.as_ref()));
                Default::default()
            });
            let _ = sender.send(result);
        });
        Self { snapshot, receiver }
    }
    pub fn poll(&self) -> Option<StageResult> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Default::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_build_keeps_its_snapshot_and_reports_current_diagnostics() {
        let mut workspace = canoa_project::Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"name":"test","targets":{"ts":{"platform":"node"}}}"#),
        );
        workspace.set_text("src/main.cn", Arc::from("export fn main() {}"));
        let snapshot = workspace.snapshot();
        let job = Job::start(snapshot.clone(), snapshot.source_files().to_vec());
        let result = job
            .receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        assert!(Arc::ptr_eq(&job.snapshot, &snapshot));
        assert!(
            !result
                .0
                .iter()
                .any(|(_, diagnostic)| diagnostic.severity == canoa_base::Severity::Error),
            "{result:?}"
        );
        workspace.set_text("src/main.cn", Arc::from("export fn main() { print(1) }"));
        assert!(!Arc::ptr_eq(&job.snapshot, &workspace.snapshot()));
    }
}
