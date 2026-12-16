//! The pure measurement protocol of testing §12.2. The host adapter supplies each process result.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Reference,
    Generated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Check,
    Size,
    Zero,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub stdout: String,
    pub stderr: String,
    pub status: Option<i32>,
    pub timed_out: bool,
    pub seconds: f64,
    pub peak_rss_kb: u64,
}

#[derive(Debug, PartialEq)]
pub struct Trial {
    pub phase: Phase,
    /// Zero is the discarded warmup pair in each timed phase.
    pub pair: u8,
    pub program: Program,
    pub size: u64,
    pub result: Result<Sample, String>,
}

#[derive(Debug, PartialEq)]
pub struct Statistics {
    pub size_seconds: f64,
    pub zero_seconds: f64,
    pub net_seconds: f64,
    pub peak_rss_kb: f64,
}

#[derive(Debug, PartialEq)]
pub struct Measurement {
    pub reference: Statistics,
    pub generated: Statistics,
    pub time_ratio: f64,
    pub memory_ratio: f64,
}

#[derive(Debug, PartialEq)]
pub struct Experiment {
    /// Includes preflight, warmups, retained samples, and the failed attempt if one occurred.
    pub trials: Vec<Trial>,
    pub result: Result<Measurement, String>,
}

fn sample(
    trials: &mut Vec<Trial>,
    run: &mut impl FnMut(Program, u64) -> Result<Sample, String>,
    phase: Phase,
    pair: u8,
    program: Program,
    size: u64,
) -> Result<Sample, String> {
    let result = run(program, size);
    trials.push(Trial {
        phase,
        pair,
        program,
        size,
        result: result.clone(),
    });
    let sample = result?;
    if sample.timed_out || sample.status != Some(0) {
        return Err(format!(
            "{program:?} {phase:?}: process failed (status {:?}, timeout {})",
            sample.status, sample.timed_out
        ));
    }
    if !sample.seconds.is_finite() || sample.seconds < 0.0 || sample.peak_rss_kb == 0 {
        return Err(format!(
            "{program:?} {phase:?}: invalid wall time or missing peak RSS"
        ));
    }
    if !sample
        .stdout
        .strip_suffix('\n')
        .is_some_and(|line| !line.contains('\n'))
    {
        return Err(format!(
            "{program:?} {phase:?}: expected one digest line ending with a line feed"
        ));
    }
    Ok(sample)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    (values[4] + values[5]) / 2.0
}

fn statistics(trials: &[Trial], program: Program) -> Result<Statistics, String> {
    let samples = |phase| {
        trials
            .iter()
            .filter(move |trial| {
                trial.program == program && trial.phase == phase && trial.pair != 0
            })
            .filter_map(|trial| trial.result.as_ref().ok())
    };
    let size_seconds = median(samples(Phase::Size).map(|sample| sample.seconds).collect());
    let zero_seconds = median(samples(Phase::Zero).map(|sample| sample.seconds).collect());
    let net_seconds = size_seconds - zero_seconds;
    if net_seconds <= 0.0 {
        return Err(format!("{program:?}: the size is too small"));
    }
    let peak_rss_kb = median(
        samples(Phase::Size)
            .map(|sample| sample.peak_rss_kb as f64)
            .collect(),
    );
    Ok(Statistics {
        size_seconds,
        zero_seconds,
        net_seconds,
        peak_rss_kb,
    })
}

pub fn collect(
    size: u64,
    mut run: impl FnMut(Program, u64) -> Result<Sample, String>,
) -> Experiment {
    let mut trials = Vec::new();
    let result = (|| {
        if size == 0 {
            return Err("workload size must be positive".into());
        }
        let reference = sample(
            &mut trials,
            &mut run,
            Phase::Check,
            0,
            Program::Reference,
            size / 100,
        )?;
        let generated = sample(
            &mut trials,
            &mut run,
            Phase::Check,
            0,
            Program::Generated,
            size / 100,
        )?;
        if reference.stdout != generated.stdout {
            return Err("the outputs differ before timing".into());
        }
        for (phase, n) in [(Phase::Size, size), (Phase::Zero, 0)] {
            let mut expected = None;
            for pair in 0..11 {
                for program in [Program::Reference, Program::Generated] {
                    let sample = sample(&mut trials, &mut run, phase, pair, program, n)?;
                    let expected = expected.get_or_insert_with(|| sample.stdout.clone());
                    if sample.stdout != *expected {
                        return Err(format!(
                            "{program:?} {phase:?} pair {pair}: the outputs differ"
                        ));
                    }
                }
            }
        }
        let reference = statistics(&trials, Program::Reference)?;
        let generated = statistics(&trials, Program::Generated)?;
        let time_ratio = generated.net_seconds / reference.net_seconds;
        let memory_ratio = generated.peak_rss_kb / reference.peak_rss_kb;
        if !time_ratio.is_finite() || !memory_ratio.is_finite() {
            return Err("measurement ratios are not finite".into());
        }
        Ok(Measurement {
            reference,
            generated,
            time_ratio,
            memory_ratio,
        })
    })();
    Experiment { trials, result }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(program: Program, size: u64) -> Result<Sample, String> {
        Ok(Sample {
            stdout: format!("{size}\n"),
            stderr: String::new(),
            status: Some(0),
            timed_out: false,
            seconds: 1.0
                + size as f64
                    * if program == Program::Reference {
                        1.0
                    } else {
                        2.0
                    },
            peak_rss_kb: if program == Program::Reference {
                100
            } else {
                150
            },
        })
    }

    #[test]
    fn ordered_pairs_and_raw_warmups_follow_the_prescribed_protocol() {
        let experiment = collect(100, run);
        assert_eq!(experiment.trials.len(), 46);
        assert_eq!(experiment.trials[0].size, 1);
        assert_eq!(experiment.trials[1].phase, Phase::Check);
        for (phase, pairs) in [Phase::Size, Phase::Zero]
            .into_iter()
            .zip(experiment.trials[2..].chunks(22))
        {
            for (pair, trials) in pairs.chunks(2).enumerate() {
                assert_eq!(
                    (trials[0].phase, trials[0].pair, trials[0].program),
                    (phase, pair as u8, Program::Reference)
                );
                assert_eq!(
                    (trials[1].phase, trials[1].pair, trials[1].program),
                    (phase, pair as u8, Program::Generated)
                );
            }
        }
        let measured = experiment.result.unwrap();
        assert_eq!(measured.time_ratio, 2.0);
        assert_eq!(measured.memory_ratio, 1.5);
        assert_eq!(measured.generated.net_seconds, 200.0);
    }

    #[test]
    fn warmups_are_discarded_in_both_phases_and_rss_uses_only_size() {
        let mut call = 0;
        let experiment = collect(100, |program, size| {
            let mut result = run(program, size)?;
            if [2, 3, 24, 25].contains(&call) {
                result.seconds = 10000.0;
                result.peak_rss_kb = 99999;
            }
            if size == 0 {
                result.peak_rss_kb = 88888;
            }
            call += 1;
            Ok(result)
        });
        let measured = experiment.result.unwrap();
        assert_eq!(measured.time_ratio, 2.0);
        assert_eq!(measured.memory_ratio, 1.5);
        assert_eq!(
            experiment.trials[2].result.as_ref().unwrap().seconds,
            10000.0
        );
    }

    #[test]
    fn ten_samples_use_the_middle_two_values_instead_of_the_mean() {
        let mut call = 0;
        let experiment = collect(100, |program, size| {
            let mut result = run(program, size)?;
            if call >= 2 {
                let pair = (call - 2) % 22 / 2;
                if pair != 0 {
                    let value = [1000.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0][pair - 1];
                    result.seconds = match (program, size) {
                        (Program::Reference, 0) => 0.5,
                        (Program::Generated, 0) => 4.0,
                        (Program::Reference, _) => value,
                        (Program::Generated, _) => value * 2.0 + 3.0,
                    };
                    result.peak_rss_kb = if program == Program::Reference {
                        value as u64 * 10
                    } else {
                        value as u64 * 20
                    };
                }
            }
            call += 1;
            Ok(result)
        });
        let measured = experiment.result.unwrap();
        assert_eq!(measured.reference.size_seconds, 5.5);
        assert_eq!(measured.reference.zero_seconds, 0.5);
        assert_eq!(measured.reference.net_seconds, 5.0);
        assert_eq!(measured.generated.net_seconds, 10.0);
        assert_eq!(measured.time_ratio, 2.0);
        assert_eq!(measured.memory_ratio, 2.0);
    }

    #[test]
    fn a_wrong_digest_stops_before_any_timed_trial() {
        let experiment = collect(100, |program, size| {
            let mut result = run(program, size)?;
            if program == Program::Generated {
                result.stdout = "wrong\n".into();
            }
            Ok(result)
        });
        assert_eq!(experiment.trials.len(), 2);
        assert_eq!(
            experiment.result.unwrap_err(),
            "the outputs differ before timing"
        );
    }

    #[test]
    fn failures_and_late_wrong_output_preserve_the_attempts() {
        for failure in ["status", "timeout", "rss", "nan", "lines", "spawn", "late"] {
            let mut calls = 0;
            let experiment = collect(100, |program, size| {
                calls += 1;
                let mut result = run(program, size)?;
                if failure == "late" && calls == 4 {
                    result.stdout = "wrong\n".into();
                }
                if calls == 1 {
                    match failure {
                        "status" => result.status = Some(70),
                        "timeout" => result.timed_out = true,
                        "rss" => result.peak_rss_kb = 0,
                        "nan" => result.seconds = f64::NAN,
                        "lines" => result.stdout = "two\nlines\n".into(),
                        "spawn" => return Err("could not start program".into()),
                        _ => {}
                    }
                }
                Ok(result)
            });
            assert!(experiment.result.is_err(), "{failure}");
            assert_eq!(
                experiment.trials.len(),
                if failure == "late" { 4 } else { 1 }
            );
        }
    }

    #[test]
    fn zero_or_negative_net_time_is_a_failure() {
        for size_seconds in [1.0, 0.5] {
            let experiment = collect(100, |program, size| {
                let mut result = run(program, size)?;
                result.seconds = if size == 0 { 1.0 } else { size_seconds };
                Ok(result)
            });
            assert!(
                experiment
                    .result
                    .unwrap_err()
                    .contains("the size is too small")
            );
        }
    }

    #[test]
    fn identical_inputs_and_results_are_reproducible() {
        assert_eq!(collect(100, run), collect(100, run));
    }
}
