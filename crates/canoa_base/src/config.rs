#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Target {
    Ts,
    Rust,
    Swift,
    Kotlin,
}

impl Target {
    pub const ALL: [Target; 4] = [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin];
    pub fn index(self) -> usize {
        self as usize
    }
    /// The tag of raw text and the name in an `#if`.
    pub fn word(self) -> &'static str {
        match self {
            Target::Ts => "ts",
            Target::Rust => "rust",
            Target::Swift => "swift",
            Target::Kotlin => "kotlin",
        }
    }
    /// The extension of a source file.
    pub fn extension(self) -> &'static str {
        match self {
            Target::Ts => "ts",
            Target::Rust => "rs",
            Target::Swift => "swift",
            Target::Kotlin => "kt",
        }
    }
    pub fn from_word(word: &str) -> Option<Target> {
        Self::ALL.into_iter().find(|target| target.word() == word)
    }
}

/// The platform names of SYN13. On Swift and Rust the platform is the system.
/// `OtherSystem` is the system "other" of Swift and Rust: no name of an `#if` stands for it (CD-interop-28).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Platform {
    Browser,
    Node,
    Bun,
    Deno,
    Android,
    Jvm,
    Ios,
    Macos,
    Linux,
    Windows,
    OtherSystem,
}

/// One name of an `#if` condition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum CfgName {
    Target(Target),
    Platform(Platform),
    Debug,
}

impl CfgName {
    /// The closed list of `language/interop.md`, section 7.1, in its order.
    pub const WORDS: [(&'static str, CfgName); 15] = [
        ("ts", CfgName::Target(Target::Ts)),
        ("rust", CfgName::Target(Target::Rust)),
        ("swift", CfgName::Target(Target::Swift)),
        ("kotlin", CfgName::Target(Target::Kotlin)),
        ("browser", CfgName::Platform(Platform::Browser)),
        ("node", CfgName::Platform(Platform::Node)),
        ("bun", CfgName::Platform(Platform::Bun)),
        ("deno", CfgName::Platform(Platform::Deno)),
        ("android", CfgName::Platform(Platform::Android)),
        ("jvm", CfgName::Platform(Platform::Jvm)),
        ("ios", CfgName::Platform(Platform::Ios)),
        ("macos", CfgName::Platform(Platform::Macos)),
        ("linux", CfgName::Platform(Platform::Linux)),
        ("windows", CfgName::Platform(Platform::Windows)),
        ("debug", CfgName::Debug),
    ];

    pub fn parse(word: &str) -> Option<CfgName> {
        Self::WORDS
            .iter()
            .find(|(name, _)| *name == word)
            .map(|(_, name)| *name)
    }
}

/// An `#if` condition as written: names, not configurations.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum CfgExpr {
    True,
    False,
    Name(CfgName),
    Not(Box<CfgExpr>),
    And(Box<CfgExpr>, Box<CfgExpr>),
    Or(Box<CfgExpr>, Box<CfgExpr>),
}

impl CfgExpr {
    /// Replaces the names that `known` resolves and simplifies (`language/interop.md`, section 7.2).
    pub fn resolve(&self, known: &impl Fn(CfgName) -> Option<bool>) -> CfgExpr {
        use CfgExpr::{And, False, Name, Not, Or, True};
        match self {
            True | False => self.clone(),
            Name(name) => match known(*name) {
                Some(true) => True,
                Some(false) => False,
                None => self.clone(),
            },
            Not(a) => match a.resolve(known) {
                True => False,
                False => True,
                a => Not(Box::new(a)),
            },
            And(a, b) => match (a.resolve(known), b.resolve(known)) {
                (False, _) | (_, False) => False,
                (True, x) | (x, True) => x,
                (a, b) => And(Box::new(a), Box::new(b)),
            },
            Or(a, b) => match (a.resolve(known), b.resolve(known)) {
                (True, _) | (_, True) => True,
                (False, x) | (x, False) => x,
                (a, b) => Or(Box::new(a), Box::new(b)),
            },
        }
    }

    /// Both conditions together; `true` and a repeated condition add nothing.
    pub fn and(&self, other: &CfgExpr) -> CfgExpr {
        match (self, other) {
            (CfgExpr::True, only) | (only, CfgExpr::True) => only.clone(),
            (a, b) if a == b => a.clone(),
            (a, b) => CfgExpr::And(Box::new(a.clone()), Box::new(b.clone())),
        }
    }

    pub fn negated(&self) -> CfgExpr {
        match self {
            CfgExpr::Not(a) => (**a).clone(),
            _ => CfgExpr::Not(Box::new(self.clone())),
        }
    }

    /// How tightly the operator binds: `||`, `&&`, `!`, a name.
    fn level(&self) -> u8 {
        match self {
            CfgExpr::Or(..) => 1,
            CfgExpr::And(..) => 2,
            _ => 3,
        }
    }

    /// The text with the names that `word` gives; `!`, `&&` and `||` are those of Canoa and Swift.
    pub fn spell(&self, word: &impl Fn(CfgName) -> &'static str) -> String {
        let part = |part: &CfgExpr, level: u8| {
            let text = part.spell(word);
            if part.level() < level {
                format!("({text})")
            } else {
                text
            }
        };
        match self {
            CfgExpr::True => "true".into(),
            CfgExpr::False => "false".into(),
            CfgExpr::Name(name) => word(*name).into(),
            CfgExpr::Not(a) => format!("!{}", part(a, 3)),
            CfgExpr::And(a, b) => format!("{} && {}", part(a, 2), part(b, 2)),
            CfgExpr::Or(a, b) => format!("{} || {}", part(a, 1), part(b, 1)),
        }
    }
}

impl std::fmt::Display for CfgExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.spell(&|name| {
            CfgName::WORDS
                .iter()
                .find(|(_, other)| *other == name)
                .map_or("other", |(word, _)| word)
        }))
    }
}

/// One build configuration (`language/interop.md`, section 7.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Configuration {
    pub target: Target,
    pub platform: Platform,
    pub debug: bool,
}

impl Configuration {
    pub fn holds(&self, name: CfgName) -> bool {
        match name {
            CfgName::Target(target) => target == self.target,
            CfgName::Platform(platform) => platform == self.platform,
            CfgName::Debug => self.debug,
        }
    }
    pub fn eval(&self, cond: &CfgExpr) -> bool {
        match cond {
            CfgExpr::True => true,
            CfgExpr::False => false,
            CfgExpr::Name(name) => self.holds(*name),
            CfgExpr::Not(a) => !self.eval(a),
            CfgExpr::And(a, b) => self.eval(a) && self.eval(b),
            CfgExpr::Or(a, b) => self.eval(a) || self.eval(b),
        }
    }
}

/// The configurations of a build unit, in a fixed order. A build unit has at most 26.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Configs {
    pub list: Vec<Configuration>,
}

/// A set of configurations: bit `i` stands for `Configs::list[i]`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct CfgSet(pub u64);

impl CfgSet {
    pub fn is_subset(self, of: CfgSet) -> bool {
        self.0 & !of.0 == 0
    }
}

impl Configs {
    pub fn all(&self) -> CfgSet {
        CfgSet((1u64 << self.list.len()) - 1)
    }
    pub fn eval(&self, cond: &CfgExpr) -> CfgSet {
        let mut set = 0u64;
        for (i, config) in self.list.iter().enumerate() {
            if config.eval(cond) {
                set |= 1 << i;
            }
        }
        CfgSet(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: CfgName) -> Box<CfgExpr> {
        Box::new(CfgExpr::Name(name))
    }

    #[test]
    fn target_index_follows_the_order_of_all() {
        for (i, target) in Target::ALL.into_iter().enumerate() {
            assert_eq!(target.index(), i);
        }
    }

    #[test]
    fn a_configuration_evaluates_a_condition() {
        let config = Configuration {
            target: Target::Swift,
            platform: Platform::Ios,
            debug: true,
        };
        let swift = name(CfgName::Target(Target::Swift));
        let linux = name(CfgName::Platform(Platform::Linux));
        assert!(config.eval(&CfgExpr::And(swift.clone(), name(CfgName::Debug))));
        assert!(!config.eval(&CfgExpr::And(swift.clone(), linux.clone())));
        assert!(config.eval(&CfgExpr::Or(linux.clone(), swift)));
        assert!(config.eval(&CfgExpr::Not(linux)));
        assert!(config.eval(&CfgExpr::True) && !config.eval(&CfgExpr::False));
    }

    #[test]
    fn configs_give_a_set_with_one_bit_for_each_configuration() {
        let configs = Configs {
            list: vec![
                Configuration {
                    target: Target::Ts,
                    platform: Platform::Browser,
                    debug: false,
                },
                Configuration {
                    target: Target::Ts,
                    platform: Platform::Browser,
                    debug: true,
                },
                Configuration {
                    target: Target::Kotlin,
                    platform: Platform::Jvm,
                    debug: false,
                },
            ],
        };
        let debug = configs.eval(&CfgExpr::Name(CfgName::Debug));
        assert_eq!(debug, CfgSet(0b010));
        assert_eq!(configs.all(), CfgSet(0b111));
        assert!(debug.is_subset(configs.all()));
        assert!(!configs.all().is_subset(debug));
        assert_eq!(configs.eval(&CfgExpr::False), CfgSet::default());
    }

    #[test]
    fn a_condition_keeps_only_the_names_that_stay_open() {
        use CfgExpr::{And, Not, Or};
        let name = |word: &str| Box::new(CfgExpr::Name(CfgName::parse(word).unwrap()));
        let swift = |name: CfgName| match name {
            CfgName::Target(target) => Some(target == Target::Swift),
            CfgName::Platform(Platform::Ios) | CfgName::Debug => None,
            CfgName::Platform(_) => Some(false),
        };
        let ios = And(name("swift"), name("ios"));
        assert_eq!(ios.resolve(&swift), *name("ios"));
        assert_eq!(ios.to_string(), "swift && ios");
        assert_eq!(
            Or(name("rust"), name("node")).resolve(&swift),
            CfgExpr::False
        );
        let either = And(
            Box::new(Not(Box::new(Or(name("ios"), name("debug"))))),
            name("swift"),
        );
        assert_eq!(either.resolve(&swift).to_string(), "!(ios || debug)");
        assert_eq!(either.resolve(&swift).negated().to_string(), "ios || debug");
        assert!(CfgName::parse("release").is_none());
    }
}
