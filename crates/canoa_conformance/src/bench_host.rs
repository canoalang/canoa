//! Whole-process wall time and GNU time peak RSS. All machine access stays in `canoa_host`.

use std::path::{Path, PathBuf};

use canoa_host::Stopwatch;
use canoa_project::OutputFile;

use crate::bench_measure::Sample;
use crate::native::Launch;

#[derive(Debug)]
pub struct Capture {
    pub command: Vec<String>,
    pub directory: PathBuf,
    pub rss_path: PathBuf,
    pub rss_raw: String,
    pub rss_error: Option<String>,
    pub sample: Sample,
}

/// Only a positive, decimal GNU time `%M` line is a valid successful RSS sample.
fn rss(text: &str) -> Option<u64> {
    let value = text.strip_suffix('\n').unwrap_or(text);
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok().filter(|value| *value != 0)
}

pub fn measure(launch: &Launch, size: u64, rss_path: &Path) -> Result<Capture, String> {
    let timer = match std::env::consts::OS {
        "linux" => "/usr/bin/time",
        "macos" => "gtime",
        _ => return Err("benchmarks require Linux GNU time or macOS gtime".into()),
    };
    let parent = rss_path.parent().ok_or("RSS path has no parent")?;
    let file = OutputFile {
        path: rss_path
            .file_name()
            .ok_or("RSS path has no file name")?
            .to_string_lossy()
            .into_owned()
            .into(),
        text: String::new(),
        map: Default::default(),
        type_text: Vec::new(),
    };
    // Clearing before the clock starts prevents an old sample from surviving a failed launch.
    crate::native::write(parent, &[file])?;
    let mut command = vec![
        timer.into(),
        "-f".into(),
        "%M".into(),
        "-o".into(),
        rss_path.to_str().ok_or("RSS path is not UTF-8")?.into(),
        "--".into(),
        launch
            .program
            .to_str()
            .ok_or("program path is not UTF-8")?
            .into(),
    ];
    command.extend(launch.first.iter().cloned());
    command.push(size.to_string());
    let args: Vec<_> = command[1..].iter().map(String::as_str).collect();
    let clock = Stopwatch::start();
    // Section 12.2 times the whole process. It does not impose the conformance case's 10 s limit.
    let process = canoa_host::run(Path::new(timer), &args, &launch.dir, None)
        .map_err(|error| error.to_string())?;
    let seconds = clock.elapsed().as_secs_f64();
    let (rss_raw, rss_error) = match canoa_host::read_text(rss_path) {
        Ok(Some(text)) => (text.to_string(), None),
        Ok(None) => (String::new(), Some("RSS file is missing".into())),
        Err(error) => (String::new(), Some(error.to_string())),
    };
    let sample = Sample {
        stdout: process.stdout,
        stderr: process.stderr,
        status: process.status,
        timed_out: process.timed_out,
        seconds,
        peak_rss_kb: rss(&rss_raw).unwrap_or(0),
    };
    Ok(Capture {
        command,
        directory: launch.dir.clone(),
        rss_path: rss_path.into(),
        rss_raw,
        rss_error,
        sample,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_or_missing_rss_is_never_reused_as_a_measurement() {
        assert_eq!(rss("1234\n"), Some(1234));
        for text in [
            "",
            "0\n",
            "-1\n",
            "123\n456\n",
            "123 extra\n",
            "1e3\n",
            "Command exited with non-zero status 1\n123\n",
        ] {
            assert_eq!(rss(text), None, "{text:?}");
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    #[ignore = "needs Linux GNU time and python3"]
    fn whole_process_capture_preserves_output_command_and_raw_rss() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/benchmark-capture-fixture");
        let rss_path = root.join("sample.rss");
        let launch = Launch {
            variant: crate::native::Variant::Ts,
            program: "python3".into(),
            first: vec!["-c".into(), "import sys; print(sys.argv[1])".into()],
            dir: root.clone(),
        };
        let captured = measure(&launch, 123, &rss_path).unwrap();
        assert_eq!(captured.sample.stdout, "123\n");
        assert_eq!(captured.sample.status, Some(0));
        assert!(captured.sample.seconds > 0.0 && captured.sample.peak_rss_kb > 0);
        assert_eq!(rss(&captured.rss_raw), Some(captured.sample.peak_rss_kb));
        assert_eq!(captured.command.last().unwrap(), "123");
        assert_eq!(captured.directory, root);
        assert_eq!(captured.rss_path, rss_path);
    }
}
