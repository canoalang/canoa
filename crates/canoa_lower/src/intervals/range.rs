//! The domain of the interval analysis (section 3.3.1) and its operators (section 3.3.4).
use canoa_ir::BinOp;

/// The bounds are clamped here, far outside the range of `int`.
const FAR: i128 = 1 << 100;
const MAX: i128 = 9_007_199_254_740_991;

/// `lo <= hi`. The analysis ends a path where no value is left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Interval {
    pub(super) lo: i128,
    pub(super) hi: i128,
}

pub(super) const FULL: Interval = Interval { lo: -MAX, hi: MAX };
pub(super) const INT32: Interval = Interval {
    lo: -(1 << 31),
    hi: (1 << 31) - 1,
};
/// The length of an array, of `Bytes`, of a `Map` or of a `Set` (TYP5).
pub(super) const LENGTH: Interval = Interval {
    lo: 0,
    hi: INT32.hi,
};
/// An index that has passed a bounds check.
pub(super) const INDEX: Interval = Interval {
    lo: 0,
    hi: INT32.hi - 1,
};
/// The code of a `char`.
pub(super) const CODE: Interval = Interval {
    lo: 0,
    hi: 0x10_FFFF,
};

impl From<(i128, i128)> for Interval {
    fn from((lo, hi): (i128, i128)) -> Self {
        Self::new(lo, hi)
    }
}

impl Interval {
    pub(super) fn new(lo: i128, hi: i128) -> Self {
        Self {
            lo: lo.clamp(-FAR, FAR),
            hi: hi.clamp(-FAR, FAR),
        }
    }

    pub(super) fn point(value: i128) -> Self {
        Self::new(value, value)
    }

    pub(super) fn hull(self, other: Self) -> Self {
        Self::new(self.lo.min(other.lo), self.hi.max(other.hi))
    }

    pub(super) fn meet(self, other: Self) -> Option<Self> {
        let (lo, hi) = (self.lo.max(other.lo), self.hi.min(other.hi));
        (lo <= hi).then_some(Self { lo, hi })
    }

    pub(super) fn within(self, other: Self) -> bool {
        other.lo <= self.lo && self.hi <= other.hi
    }

    pub(super) fn holds(self, value: i128) -> bool {
        self.lo <= value && value <= self.hi
    }

    /// Moves each bound that `next` passes to the end of the range of `int`.
    pub(super) fn widened(self, next: Self) -> Self {
        Self {
            lo: if next.lo < self.lo { FULL.lo } else { self.lo },
            hi: if next.hi > self.hi { FULL.hi } else { self.hi },
        }
    }

    pub(super) fn negated(self) -> Self {
        Self::new(-self.hi, -self.lo)
    }

    pub(super) fn plus(self, other: Self) -> Self {
        Self::new(self.lo + other.lo, self.hi + other.hi)
    }

    pub(super) fn times(self, other: Self) -> Self {
        let products = [
            self.lo.saturating_mul(other.lo),
            self.lo.saturating_mul(other.hi),
            self.hi.saturating_mul(other.lo),
            self.hi.saturating_mul(other.hi),
        ];
        (products.into_iter().map(Self::point))
            .reduce(Self::hull)
            .expect("four products")
    }

    /// The greatest distance from 0.
    fn reach(self) -> i128 {
        self.lo.abs().max(self.hi.abs())
    }

    /// `a.div(b)`.
    pub(super) fn quotient(self, by: Self) -> Self {
        if self.lo >= 0 && by.lo > 0 {
            Self::new(self.lo / by.hi, self.hi / by.lo)
        } else {
            Self::new(-self.reach(), self.reach())
        }
    }

    /// `a % b`.
    pub(super) fn remainder(self, by: Self) -> Self {
        let most = (by.reach() - 1).min(self.reach()).max(0);
        Self::new(
            if self.lo >= 0 { 0 } else { -most },
            if self.hi <= 0 { 0 } else { most },
        )
    }

    /// `Math.abs(a)`.
    pub(super) fn magnitude(self) -> Self {
        let least = if self.holds(0) {
            0
        } else {
            self.lo.abs().min(self.hi.abs())
        };
        Self::new(least, self.reach())
    }

    pub(super) fn sign(self) -> Self {
        Self::new(self.lo.signum(), self.hi.signum())
    }

    pub(super) fn least(self, other: Self) -> Self {
        Self::new(self.lo.min(other.lo), self.hi.min(other.hi))
    }

    pub(super) fn greatest(self, other: Self) -> Self {
        Self::new(self.lo.max(other.lo), self.hi.max(other.hi))
    }
}

/// What `x` can hold where `x op e` is true.
pub(super) fn satisfying(op: BinOp, e: Interval) -> Interval {
    match op {
        BinOp::Lt => Interval::new(-FAR, e.hi - 1),
        BinOp::Le => Interval::new(-FAR, e.hi),
        BinOp::Gt => Interval::new(e.lo + 1, FAR),
        BinOp::Ge => Interval::new(e.lo, FAR),
        BinOp::Eq => e,
        _ => Interval::new(-FAR, FAR),
    }
}

/// The comparison that is true where `op` is false.
pub(super) fn negated(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Ge,
        BinOp::Le => BinOp::Gt,
        BinOp::Gt => BinOp::Le,
        BinOp::Ge => BinOp::Lt,
        BinOp::Eq => BinOp::Ne,
        BinOp::Ne => BinOp::Eq,
        other => other,
    }
}

/// `b op' a` for `a op b`.
pub(super) fn mirrored(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::Le => BinOp::Ge,
        BinOp::Gt => BinOp::Lt,
        BinOp::Ge => BinOp::Le,
        other => other,
    }
}
