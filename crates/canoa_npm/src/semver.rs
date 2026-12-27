//! The versions and the ranges of npm (`node-semver`), with the loose words that old packages have.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<Part>,
}

/// One part of a pre-release. A number is below a text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Text(String),
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.tuple().cmp(&other.tuple()).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let partial = Partial::parse(text.strip_prefix(['v', '=']).unwrap_or(text))?;
        Some(Self {
            major: partial.major?,
            minor: partial.minor?,
            patch: partial.patch?,
            pre: partial.pre,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    fn tuple(&self) -> (u64, u64, u64) {
        (self.major, self.minor, self.patch)
    }

    fn release(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
            pre: Vec::new(),
        }
    }

    /// `1.2.3-0`: below every version of 1.2.3.
    fn floor(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            pre: vec![Part::Number(0)],
            ..Self::release(major, minor, patch)
        }
    }
}

/// `1`, `1.2`, `1.x`, `*` or a whole version.
struct Partial {
    /// A number stands after an `x`. Only `^` and `~` allow it, and they leave the number out.
    gap: bool,
    major: Option<u64>,
    minor: Option<u64>,
    patch: Option<u64>,
    pre: Vec<Part>,
}

/// The largest number that JavaScript holds exactly; `node-semver` refuses a larger one.
const MAX: u64 = (1 << 53) - 1;

impl Partial {
    fn parse(text: &str) -> Option<Self> {
        let (text, build) = match text.split_once('+') {
            Some((text, build)) => (text, Some(build)),
            None => (text, None),
        };
        if build.is_some_and(|build| !build.split('.').all(is_identifier)) {
            return None;
        }
        let (numbers, pre) = match text.split_once('-') {
            Some((numbers, pre)) => (numbers, Some(pre)),
            // `1.0.0beta` is `1.0.0-beta`.
            None => match text.find(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'x' | 'X')) {
                Some(at) => (&text[..at], Some(&text[at..])),
                None => (text, None),
            },
        };
        let mut parts = Vec::new();
        if !numbers.is_empty() {
            for part in numbers.split('.') {
                parts.push(match part {
                    "x" | "X" | "*" => None,
                    part => Some(number(part)?),
                });
            }
        }
        if parts.len() > 3 || (parts.len() < 3 && (pre.is_some() || build.is_some())) {
            return None;
        }
        let pre = match pre {
            None => Vec::new(),
            Some(pre) => pre
                .split('.')
                .map(|part| {
                    if !is_identifier(part) {
                        None
                    } else if part.bytes().all(|byte| byte.is_ascii_digit()) {
                        number(part).map(Part::Number)
                    } else {
                        Some(Part::Text(part.into()))
                    }
                })
                .collect::<Option<_>>()?,
        };
        let major = parts.first().copied().flatten();
        let minor = major.and(parts.get(1).copied().flatten());
        let patch = minor.and(parts.get(2).copied().flatten());
        let pre = if patch.is_some() { pre } else { Vec::new() };
        Some(Self {
            gap: !parts.is_sorted_by_key(Option::is_none),
            major,
            minor,
            patch,
            pre,
        })
    }

    fn low(&self) -> Version {
        Version {
            major: self.major.unwrap_or(0),
            minor: self.minor.unwrap_or(0),
            patch: self.patch.unwrap_or(0),
            pre: self.pre.clone(),
        }
    }
}

fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse().ok().filter(|value| *value <= MAX)
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
}

/// A version fits a range when it fits every comparator of one of its sets.
#[derive(Clone, Debug)]
pub struct Range(Vec<Vec<(Op, Version)>>);

impl Range {
    pub fn parse(text: &str) -> Option<Self> {
        let sets: Vec<_> = text.split("||").filter_map(set).collect();
        (!sets.is_empty()).then_some(Self(sets))
    }

    /// A pre-release fits only when a comparator of the set names a pre-release of the same three numbers.
    pub fn contains(&self, version: &Version) -> bool {
        self.0.iter().any(|set| {
            set.iter().all(|(op, bound)| match op {
                Op::Less => version < bound,
                Op::LessEqual => version <= bound,
                Op::Greater => version > bound,
                Op::GreaterEqual => version >= bound,
                Op::Equal => version == bound,
            }) && (!version.is_prerelease()
                || set
                    .iter()
                    .any(|(_, bound)| bound.is_prerelease() && bound.tuple() == version.tuple()))
        })
    }
}

fn set(text: &str) -> Option<Vec<(Op, Version)>> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if let [low, "-", high] = words[..] {
        let (low, high) = (Partial::parse(plain(low))?, Partial::parse(plain(high))?);
        let mut set = vec![(Op::GreaterEqual, low.low())];
        match (high.major, high.minor, high.patch) {
            (None, ..) => {}
            (Some(major), None, _) => set.push((Op::Less, Version::floor(major + 1, 0, 0))),
            (Some(major), Some(minor), None) => {
                set.push((Op::Less, Version::floor(major, minor + 1, 0)));
            }
            _ => set.push((Op::LessEqual, high.low())),
        }
        return Some(set);
    }
    let mut set = Vec::new();
    let mut is_known = words.is_empty();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let split = word
            .find(|c: char| !matches!(c, '<' | '>' | '=' | '~' | '^'))
            .unwrap_or(word.len());
        let (op, version) = word.split_at(split);
        // `~=1.0` is `~1.0`, and `<==2` is `<=2`.
        let op = match op.trim_end_matches('=') {
            "" if !op.is_empty() => "=",
            short @ ("<" | ">") if short != op => {
                if short == "<" {
                    "<="
                } else {
                    ">="
                }
            }
            short => short,
        };
        // `>= 1.2` has a space after the operator.
        let version = Some(version).filter(|version| !version.is_empty());
        let version = version.or_else(|| words.next());
        // npm leaves out a word that it does not know, such as `>=1,` in `>=1, <2`.
        let version = version.and_then(|version| Partial::parse(plain(version)));
        is_known |= version.is_some_and(|version| comparator(op, version, &mut set).is_some());
    }
    is_known.then_some(set)
}

fn plain(version: &str) -> &str {
    version.strip_prefix(['v', '=']).unwrap_or(version)
}

fn comparator(op: &str, version: Partial, set: &mut Vec<(Op, Version)>) -> Option<()> {
    if version.gap && !matches!(op, "^" | "~" | "~>") {
        return None;
    }
    let low = version.low();
    let (major, minor, patch) = (version.major, version.minor, version.patch);
    // The first version after all that the written parts name.
    let next = |major: u64, minor: Option<u64>| match minor {
        None => Version::floor(major + 1, 0, 0),
        Some(minor) => Version::floor(major, minor + 1, 0),
    };
    let whole = patch.is_some();
    match (op, major) {
        ("" | "=" | "~" | "~>" | "^" | ">=" | "<=", None) => {}
        // Nothing is above or below every version.
        ("<" | ">", None) => set.push((Op::Less, Version::floor(0, 0, 0))),
        ("" | "=", Some(_)) if whole => set.push((Op::Equal, low)),
        ("" | "=" | "~" | "~>", Some(major)) => {
            set.push((Op::GreaterEqual, low));
            set.push((Op::Less, next(major, minor)));
        }
        ("^", Some(major)) => {
            let end = match (major, minor, patch) {
                (0, None, _) => Version::floor(1, 0, 0),
                (0, Some(0), Some(patch)) => Version::floor(0, 0, patch + 1),
                (0, Some(minor), _) => Version::floor(0, minor + 1, 0),
                _ => Version::floor(major + 1, 0, 0),
            };
            set.push((Op::GreaterEqual, low));
            set.push((Op::Less, end));
        }
        (">=", Some(_)) => set.push((Op::GreaterEqual, low)),
        (">", Some(_)) if whole => set.push((Op::Greater, low)),
        (">", Some(major)) => {
            let end = next(major, minor);
            set.push((
                Op::GreaterEqual,
                Version::release(end.major, end.minor, end.patch),
            ));
        }
        ("<", Some(_)) if whole => set.push((Op::Less, low)),
        ("<", Some(_)) => set.push((Op::Less, Version::floor(low.major, low.minor, low.patch))),
        ("<=", Some(_)) if whole => set.push((Op::LessEqual, low)),
        ("<=", Some(major)) => set.push((Op::Less, next(major, minor))),
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fits(range: &str, version: &str) -> bool {
        Range::parse(range)
            .unwrap_or_else(|| panic!("{range}"))
            .contains(&Version::parse(version).unwrap())
    }

    #[test]
    fn versions_are_ordered_by_numbers_and_then_by_the_pre_release() {
        let sorted = [
            "1.0.0-0",
            "1.0.0-2",
            "1.0.0-10",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-beta",
            "1.0.0",
            "1.0.1",
            "1.2.0",
            "1.10.0",
            "2.0.0",
        ];
        for pair in sorted.windows(2) {
            assert!(
                Version::parse(pair[0]) < Version::parse(pair[1]),
                "{pair:?}"
            );
        }
        for bad in [
            "1",
            "1.2",
            "1.2.x",
            "01.2.3",
            "1.2.3-",
            "1.2.3-a..b",
            "a.b.c",
            "",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    /// The expected values come from `semver` 7, the package that npm uses.
    #[test]
    fn ranges_give_the_answers_of_node_semver() {
        for line in include_str!("semver-cases.txt").lines() {
            let [range, version, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{line}");
            };
            let found = match Range::parse(range) {
                None => "invalid",
                Some(range) if range.contains(&Version::parse(version).unwrap()) => "true",
                Some(_) => "false",
            };
            assert_eq!(found, expected, "{line}");
        }
    }

    #[test]
    fn old_packages_have_loose_words() {
        for (range, fitting, other) in [
            ("~=1.0", "1.0.4", "1.1.0"),
            ("<==2", "2.9.0", "3.0.0"),
            (">=1.0.0beta <2", "1.0.0-rc", "2.0.0"),
            ("^1.0.0, <2", "1.9.0", "2.0.0"),
            ("none || 1", "1.9.0", "2.0.0"),
        ] {
            assert!(fits(range, fitting) && !fits(range, other), "{range}");
        }
        assert_eq!(Version::parse("1.0.0beta"), Version::parse("1.0.0-beta"));
    }

    #[test]
    fn a_pre_release_needs_a_comparator_with_its_numbers() {
        assert!(fits("^1.2.3-beta.1", "1.2.3-beta.2"));
        assert!(!fits("^1.2.3-beta.1", "1.2.4-beta.2"));
        assert!(!fits("*", "1.0.0-rc.1"));
    }
}
