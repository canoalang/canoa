use canoa_ir::Proof;
use interval_proof_lab::domain::{INT_MAX, IntOp, Interval as I, LIMIT};

#[test]
fn length_and_checked_index_have_different_upper_bounds() {
    assert_eq!(I::LEN.bounds(), Some((0, (1 << 31) - 1)));
    assert_eq!(I::IDX.bounds(), Some((0, (1 << 31) - 2)));
    assert_eq!(
        IntOp::Add.mark(I::IDX, I::point(1), false).proof,
        Proof::In32
    );
    assert_eq!(
        IntOp::Add.mark(I::LEN, I::point(1), false).proof,
        Proof::In53
    );
}

#[test]
fn clamp_saturates_before_i128_can_wrap() {
    assert_eq!(
        IntOp::Mul.exact(I::point(LIMIT), I::point(LIMIT)),
        I::point(LIMIT)
    );
    assert_eq!(
        IntOp::Mul.exact(I::point(-LIMIT), I::point(LIMIT)),
        I::point(-LIMIT)
    );
    assert_eq!(IntOp::Add.value(I::point(INT_MAX), I::point(1)), I::EMPTY);
    assert_eq!(I::EMPTY.hull(I::LEN), I::LEN);
    assert_eq!(I::LEN.intersect(I::new(-5, -1)), I::EMPTY);
}

#[test]
fn division_minimum_over_minus_one_cannot_use_int32() {
    let mark = IntOp::WholeDiv.mark(I::point(-(1 << 31)), I::point(-1), false);
    assert_eq!(mark.proof, Proof::NoCheck);
    assert!(!mark.zero_test);
    assert!(IntOp::WholeDiv.mark(I::FULL, I::FULL, false).zero_test);
    let zero = IntOp::Rem.mark(I::point(7), I::point(0), false);
    assert!(zero.zero_test);
}

#[test]
fn unreachable_operations_are_checked() {
    for op in [
        IntOp::Add,
        IntOp::Sub,
        IntOp::Mul,
        IntOp::WholeDiv,
        IntOp::Rem,
        IntOp::Pow,
    ] {
        assert_eq!(op.mark(I::EMPTY, I::point(1), true).proof, Proof::Checked);
    }
}

#[test]
fn scalar_marks_preserve_possible_overflow() {
    for op in [IntOp::Add, IntOp::Sub, IntOp::Mul] {
        assert_eq!(op.mark(I::FULL, I::FULL, false).proof, Proof::Checked);
    }
    assert_eq!(
        IntOp::Add.mark(I::point(2), I::point(3), false).proof,
        Proof::In32
    );
    assert_eq!(
        IntOp::Pow.mark(I::point(2), I::point(3), false).proof,
        Proof::Checked
    );
    assert!(!IntOp::Sub.mark(I::point(2), I::point(3), true).in_index);
    assert!(IntOp::Mul.mark(I::point(0), I::point(3), true).non_negative);
    assert!(
        !IntOp::Rem
            .mark(I::new(-2, 2), I::point(3), false)
            .non_negative
    );
}

#[test]
fn small_interval_arithmetic_contains_every_concrete_result() {
    for a in -6..=6 {
        for b in a..=6 {
            for c in -6..=6 {
                for d in c..=6 {
                    let left = I::new(a, b);
                    let right = I::new(c, d);
                    for x in a..=b {
                        for y in c..=d {
                            for (op, value) in [
                                (IntOp::Add, x + y),
                                (IntOp::Sub, x - y),
                                (IntOp::Mul, x * y),
                            ] {
                                assert!(op.exact(left, right).contains(value));
                            }
                            if y != 0 {
                                assert!(IntOp::WholeDiv.exact(left, right).contains(x / y));
                                assert!(IntOp::Rem.exact(left, right).contains(x % y));
                            }
                        }
                    }
                }
            }
        }
    }
}
