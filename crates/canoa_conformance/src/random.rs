//! Seed selection for TEST7 replay. Program generation and execution land with M2-15.

use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Replay {
    File(PathBuf),
    Search { first: u64, count: u64 },
}

impl Replay {
    pub fn search(first: &str, count: &str) -> Result<Self, String> {
        let first = first
            .parse::<u64>()
            .map_err(|_| "--random-search first must be a u64 seed")?;
        let count = count
            .parse::<u64>()
            .map_err(|_| "--random-search count must be a positive u64")?;
        if count == 0 || first.checked_add(count - 1).is_none() {
            return Err("--random-search needs a nonempty range of u64 seeds".into());
        }
        Ok(Self::Search { first, count })
    }

    /// Validate replay input before reporting the unavailable generator; no seed can silently pass.
    pub fn unavailable(&self) -> String {
        let selection = match self {
            Self::File(path) => {
                let text = match canoa_host::read_text(path) {
                    Ok(Some(text)) => text,
                    Ok(None) => return format!("{}: no seed file", path.display()),
                    Err(error) => return error.to_string(),
                };
                match seeds(&text) {
                    Ok(seeds) => format!("{} seeds from {}", seeds.len(), path.display()),
                    Err(error) => return format!("{}: {error}", path.display()),
                }
            }
            Self::Search { first, count } => format!("{count} seeds starting at {first}"),
        };
        format!(
            "random replay ({selection}) requires the M2-15 SplitMix64 program generator; no programs ran"
        )
    }
}

/// Decimal seeds retain file order, including repeated entries, for deterministic replay.
fn seeds(text: &str) -> Result<Vec<u64>, String> {
    let seeds: Vec<_> = text
        .lines()
        .enumerate()
        .map(|(line, text)| {
            if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(format!("seed line {} must be a decimal u64", line + 1));
            }
            text.parse::<u64>()
                .map_err(|_| format!("seed line {} is outside u64", line + 1))
        })
        .collect::<Result<_, _>>()?;
    if seeds.is_empty() {
        return Err("the seed file is empty".into());
    }
    Ok(seeds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_preserves_seed_order_and_accepts_u64_boundaries() {
        assert_eq!(
            seeds("42\n0\n42\n18446744073709551615\n").unwrap(),
            [42, 0, 42, u64::MAX]
        );
        for text in ["", "1\n\n2\n", "-1\n", "1e3\n", "18446744073709551616\n"] {
            assert!(seeds(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn seed_search_refuses_empty_or_wrapping_ranges() {
        assert!(Replay::search("1", "0").is_err());
        assert!(Replay::search("18446744073709551615", "2").is_err());
        assert_eq!(
            Replay::search("18446744073709551615", "1").unwrap(),
            Replay::Search {
                first: u64::MAX,
                count: 1
            }
        );
        assert!(Replay::search("-1", "2").is_err());
    }
}
