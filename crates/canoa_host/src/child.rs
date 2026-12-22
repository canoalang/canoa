//! A long-lived child process that speaks with `Content-Length` frames (architecture, section 13.2, rule 5).
use std::io::BufReader;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::{HostError, read_frame, write_frame};

/// The TypeScript engine of TOOL7. A dropped child is killed, so none is left behind.
pub struct Child {
    process: std::process::Child,
    /// The writer thread owns the standard input and closes it when this sender is gone.
    input: Option<mpsc::Sender<Vec<u8>>>,
}

impl Child {
    /// Each frame that the child writes goes to `on_event`, on the reader thread; `None` when the child has ended.
    // spec gap: section 13 has no event for bytes that are not a frame. They come as one empty frame, which no
    // protocol accepts, and the reader ends: no later frame can be found.
    pub fn start(
        program: &Path,
        args: &[&str],
        dir: &Path,
        mut on_event: impl FnMut(Option<Vec<u8>>) + Send + 'static,
    ) -> Result<Child, HostError> {
        let mut process = Command::new(program)
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| HostError::Spawn {
                program: program.to_path_buf(),
                error,
            })?;
        let mut stdin = process.stdin.take().expect("the input is a pipe");
        let stdout = process.stdout.take().expect("the output is a pipe");
        let (input, frames) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            // A child that no longer reads has ended or will be stopped: the reader thread reports it.
            let _ = frames
                .iter()
                .try_for_each(|frame| write_frame(&mut stdin, &frame));
        });
        std::thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            loop {
                match read_frame(&mut stdout) {
                    Ok(Some(frame)) => on_event(Some(frame.into_bytes())),
                    Ok(None) => break,
                    Err(_) => {
                        on_event(Some(Vec::new()));
                        break;
                    }
                }
            }
            on_event(None);
        });
        Ok(Child {
            process,
            input: Some(input),
        })
    }

    /// Gives the frame to the writer thread, so the caller never waits on a pipe.
    pub fn send(&mut self, frame: Vec<u8>) {
        if let Some(input) = &self.input {
            let _ = input.send(frame);
        }
    }

    /// Closes the standard input of the child, waits at most `wait` for it to end, then kills it.
    pub fn stop(mut self, wait: Duration) {
        self.input = None;
        let _ = crate::wait(&mut self.process, Some(wait));
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    fn start(script: &str) -> (Child, mpsc::Receiver<Option<Vec<u8>>>) {
        let (sender, events) = mpsc::channel();
        let child = Child::start(
            Path::new("/bin/sh"),
            &["-c", script],
            &std::env::temp_dir(),
            move |event| {
                let _ = sender.send(event);
            },
        )
        .unwrap();
        (child, events)
    }
    fn next(events: &mpsc::Receiver<Option<Vec<u8>>>) -> Option<Vec<u8>> {
        events.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn frames_go_both_ways_and_a_closed_input_ends_the_child() {
        let (mut child, events) = start("cat");
        for frame in ["{}", "\"é\""] {
            child.send(frame.into());
            assert_eq!(next(&events), Some(frame.into()));
        }
        let start = Instant::now();
        child.stop(Duration::from_secs(10));
        assert!(start.elapsed() < Duration::from_secs(5));
        assert_eq!(next(&events), None);
    }

    #[test]
    fn a_child_that_does_not_end_is_killed_after_the_wait() {
        for wait in [Duration::ZERO, Duration::from_millis(50)] {
            let (child, events) = start("exec sleep 60");
            let id = child.process.id();
            let start = Instant::now();
            child.stop(wait);
            assert!(start.elapsed() >= wait && start.elapsed() < Duration::from_secs(5));
            assert_eq!(next(&events), None);
            assert!(!Path::new(&format!("/proc/{id}")).exists());
        }
        let (child, events) = start("exec sleep 60");
        drop(child);
        assert_eq!(next(&events), None);
    }

    #[test]
    fn bytes_that_are_not_a_frame_give_one_empty_frame_and_the_end() {
        let (_child, events) = start("echo hello; exec sleep 60");
        assert_eq!(next(&events), Some(Vec::new()));
        assert_eq!(next(&events), None);
    }

    #[test]
    fn a_program_that_does_not_exist_is_an_error() {
        let result = Child::start(
            Path::new("/no/such/tsc"),
            &[],
            &std::env::temp_dir(),
            |_| {},
        );
        assert!(matches!(result, Err(HostError::Spawn { .. })));
    }
}
