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
}
