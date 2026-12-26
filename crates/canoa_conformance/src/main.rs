//! The runner of `tests/conformance/` (TEST1) and `tests/check/` (TEST2); CI runs it with
//! `cargo run --release -p canoa_conformance` (architecture, section 4.4).
//!
//! A `run` case: one workspace for each case (section 12.8). For each target, `Snapshot::build` with
//! `Goal::Emit` and `EmitOptions { namespace, .. }` prints the case inside its own name space with
//! its own start function. The runner writes one native project for each target that holds all cases,
//! one runtime copy and one entry that chooses the case by its first argument, with the settings of
//! TEST3; builds each target one time; and runs each case as one process with a time limit
//! (`canoa_host::run`). A `check` case: `Goal::Copies`, and the diagnostics against the `//~` marks.
//! The module `json` imports `serde_json`, for `skip.json` (section 4.3).

// The runner reports to the terminal (architecture, section 18.2, rule 5).
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod bench;
mod bench_config;
mod bench_host;
mod bench_measure;
mod cases;
mod client;
mod compile;
#[cfg(test)]
mod growth_tests;
mod json;
#[cfg(test)]
mod labeled_tests;
mod marks;
mod native;
mod options;
mod random;
mod report;
mod rows;
mod selftest;
mod suite;

use std::process::ExitCode;

/// 0: every case passed; 1: a case failed; 2: the runner could not run (TEST1).
fn main() -> ExitCode {
    canoa_host::on_work_thread(work)
}

fn work() -> ExitCode {
    let options = match options::parse(canoa_host::args()) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("canoa_conformance: {error}\n\n{}", options::USAGE);
            return ExitCode::from(2);
        }
    };
    if options.help {
        print!("{}", options::USAGE);
        return ExitCode::SUCCESS;
    }
    let ran = if options.bench.is_some() {
        bench::run(&options)
    } else if options.self_test {
        selftest::run(&options)
    } else {
        suite::run(&options)
    };
    match ran {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("canoa_conformance: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod scalar_match_tests;

#[cfg(test)]
mod guard_match_tests;

#[cfg(test)]
mod source_match_tests;

#[cfg(test)]
mod payload_layout_tests;
