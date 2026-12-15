//! The bounded domain and scalar marks of numbers-and-text §§3.3–3.4.
use canoa_ir::{OpMark, Proof};

pub const INT_MAX: i128 = (1_i128 << 53) - 1;
pub const LIMIT: i128 = 1_i128 << 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval(Option<(i128, i128)>);

impl Interval {
    pub const EMPTY: Self = Self(None);
    pub const FULL: Self = Self(Some((-INT_MAX, INT_MAX)));
    pub const I32: Self = Self(Some((-(1_i128 << 31), (1_i128 << 31) - 1)));
    pub const LEN: Self = Self(Some((0, (1_i128 << 31) - 1)));
    pub const IDX: Self = Self(Some((0, (1_i128 << 31) - 2)));

    pub fn new(lo: i128, hi: i128) -> Self {
        if lo > hi {
            Self::EMPTY
        } else {
            Self(Some((lo.clamp(-LIMIT, LIMIT), hi.clamp(-LIMIT, LIMIT))))
        }
    }

    pub fn point(value: i128) -> Self {
        Self::new(value, value)
    }

    pub fn bounds(self) -> Option<(i128, i128)> {
        self.0
    }

    pub fn contains(self, value: i128) -> bool {
        self.0.is_some_and(|(lo, hi)| lo <= value && value <= hi)
    }

    pub fn is_subset(self, other: Self) -> bool {
        match (self.0, other.0) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some((lo, hi)), Some((a, b))) => a <= lo && hi <= b,
        }
    }

    pub fn hull(self, other: Self) -> Self {
        match (self.0, other.0) {
            (None, _) => other,
            (_, None) => self,
            (Some((lo, hi)), Some((a, b))) => Self::new(lo.min(a), hi.max(b)),
        }
    }

    pub fn intersect(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Some((lo, hi)), Some((a, b))) => Self::new(lo.max(a), hi.min(b)),
            _ => Self::EMPTY,
        }
    }

    pub fn negated(self) -> Self {
        self.0.map_or(Self::EMPTY, |(lo, hi)| Self::new(-hi, -lo))
    }

    pub fn absolute(self) -> Self {
        self.0.map_or(Self::EMPTY, |(lo, hi)| {
            let lower = if lo <= 0 && hi >= 0 {
                0
            } else {
                lo.abs().min(hi.abs())
            };
            Self::new(lower, lo.abs().max(hi.abs()))
        })
    }

    pub fn sign(self) -> Self {
        self.0
            .map_or(Self::EMPTY, |(lo, hi)| Self::new(lo.signum(), hi.signum()))
    }

    pub fn minimum(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Some((lo, hi)), Some((a, b))) => Self::new(lo.min(a), hi.min(b)),
            _ => Self::EMPTY,
        }
    }

    pub fn maximum(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Some((lo, hi)), Some((a, b))) => Self::new(lo.max(a), hi.max(b)),
            _ => Self::EMPTY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntOp {
    Add,
    Sub,
    Mul,
    WholeDiv,
    Rem,
    Pow,
}

impl IntOp {
    /// The exact-result interval R, clamped at ±2^100 as specified. WholeDiv and
    /// Rem still need their separate zero test; an interval never licenses /0.
    pub fn exact(self, a: Interval, b: Interval) -> Interval {
        let (Some((a1, a2)), Some((b1, b2))) = (a.0, b.0) else {
            return Interval::EMPTY;
        };
        match self {
            Self::Add => Interval::new(a1.saturating_add(b1), a2.saturating_add(b2)),
            Self::Sub => Interval::new(a1.saturating_sub(b2), a2.saturating_sub(b1)),
            Self::Mul => {
                let products = [
                    a1.saturating_mul(b1),
                    a1.saturating_mul(b2),
                    a2.saturating_mul(b1),
                    a2.saturating_mul(b2),
                ];
                Interval::new(
                    *products.iter().min().unwrap(),
                    *products.iter().max().unwrap(),
                )
            }
            Self::WholeDiv if a1 >= 0 && b1 > 0 => Interval::new(a1 / b2, a2 / b1),
            Self::WholeDiv => {
                let magnitude = a1.abs().max(a2.abs());
                Interval::new(-magnitude, magnitude)
            }
            Self::Rem => {
                let k = b1.abs().max(b2.abs()) - 1;
                if k < 0 {
                    return Interval::point(0);
                }
                let limit = k.min(a1.abs().max(a2.abs()));
                if a1 >= 0 {
                    Interval::new(0, limit)
                } else if a2 <= 0 {
                    Interval::new(-limit, 0)
                } else {
                    Interval::new(-limit, limit)
                }
            }
            Self::Pow => Interval::FULL,
        }
    }

    /// The ordinary scalar mark. The flow pass can promote Checked to Index
    /// only after proving all three conditions at the access's evaluation points.
    pub fn mark(self, a: Interval, b: Interval, in_index: bool) -> OpMark {
        let result = self.exact(a, b);
        let reachable = a != Interval::EMPTY && b != Interval::EMPTY;
        let proof = if !reachable {
            Proof::Checked
        } else {
            match self {
                Self::Add | Self::Sub | Self::Mul if result.is_subset(Interval::I32) => Proof::In32,
                Self::Add | Self::Sub | Self::Mul if result.is_subset(Interval::FULL) => {
                    Proof::In53
                }
                Self::WholeDiv if [a, b, result].iter().all(|i| i.is_subset(Interval::I32)) => {
                    Proof::In32
                }
                Self::WholeDiv | Self::Rem => Proof::NoCheck,
                _ => Proof::Checked,
            }
        };
        OpMark {
            proof,
            zero_test: matches!(self, Self::WholeDiv | Self::Rem) && b.contains(0),
            non_negative: match self {
                Self::Mul => {
                    a.0.is_some_and(|(lo, _)| lo >= 0) && b.0.is_some_and(|(lo, _)| lo >= 0)
                }
                Self::Rem => a.0.is_some_and(|(lo, _)| lo >= 0),
                _ => false,
            },
            in_index: in_index && matches!(self, Self::Add | Self::Mul),
        }
    }

    /// Readers see only values that pass the plain form's range check. The
    /// final Index decision must also preserve its deferred-bounds trap path.
    pub fn value(self, a: Interval, b: Interval) -> Interval {
        let result = self.exact(a, b);
        if matches!(self, Self::Add | Self::Sub | Self::Mul | Self::Pow) {
            result.intersect(Interval::FULL)
        } else {
            result
        }
    }
}
