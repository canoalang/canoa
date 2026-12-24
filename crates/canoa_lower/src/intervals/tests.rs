use canoa_base::Target;
use canoa_ir::*;
use expect_test::{Expect, expect, expect_file};

use super::range::*;
use crate::lower::generics::walk_block;
use crate::source_tests::from_source_options;
use crate::{caps, legalize, plain_options};

fn lowered(source: &str, interval_proof: bool) -> FileIr {
    let options = LowerOptions {
        ownership: true,
        interval_proof,
        ..plain_options()
    };
    let source = format!("{source}\nexport fn main() {{}}\n");
    let ir = from_source_options(&source, &[], &options);
    validate(&ir);
    for target in Target::ALL {
        validate(&legalize(&ir, caps(target)));
    }
    ir
}

/// The marks of the operations on `int`, the conversions and the counters of each written function and lambda.
fn marks(source: &str) -> String {
    let mut ir = lowered(source, true);
    let types = ir.types.clone();
    let mut text = String::new();
    for item in &mut ir.items {
        let ItemKind::Fn(func) = &mut item.kind else {
            continue;
        };
        let mut found = Vec::new();
        walk_block(&mut func.body, &mut |value| {
            let (name, mark, fit) = match &value.kind {
                ExprKind::Binary { op, mark, lhs, .. }
                    if types[lhs.ty] == Type::Int && types[value.ty] == Type::Int =>
                {
                    (format!("{op:?}"), mark, false)
                }
                ExprKind::Call(call)
                    if matches!(call.callee, Callee::Intrinsic(Intrinsic::IntDiv)) =>
                {
                    ("Div".into(), &call.mark, false)
                }
                ExprKind::Call(call)
                    if matches!(call.callee, Callee::Intrinsic(Intrinsic::FixedConstruct)) =>
                {
                    let fit = if call.fit_test { " fit" } else { "" };
                    found.push(format!("convert{fit}"));
                    return;
                }
                _ => return,
            };
            assert!(!fit);
            let zero = if mark.zero_test { " zero" } else { "" };
            let natural = if mark.non_negative { " natural" } else { "" };
            found.push(format!("{name} {:?}{zero}{natural}", mark.proof));
        });
        let counters = (func.locals.iter())
            .filter_map(|(_, local)| local.counter)
            .map(|counter| format!("{counter:?}"));
        found.extend(counters);
        let name = match &func.name {
            Name::User(name) if &**name == "main" => continue,
            Name::User(name) => name.to_string(),
            Name::Made(MadeName::Lambda { .. }) => "lambda".into(),
            _ => continue,
        };
        text.push_str(&format!("{name}: {}\n", found.join(", ")));
    }
    text
}

fn check(source: &str, expected: Expect) {
    expected.assert_eq(&marks(source));
}

/// The three samples of the index rule and `matmul` (`toolchain/testing.md`, section 3.3).
#[test]
fn interval_proof_marks() {
    let source = include_str!("tests/index-rule.cn");
    check(
        source,
        expect![[r#"
            f: 
            sum: Add Index
            scaled: Add Checked, Mul Index natural
            put: Mul Checked natural
            matmul: Mul Index natural, Add Index, Mul Index natural, Add Index, Mul Index natural, Add Index, Counter64, Counter64, Counter64
        "#]],
    );
    for (name, interval_proof) in [("on", true), ("off", false)] {
        let ir = lowered(source, interval_proof);
        for target in Target::ALL {
            let legal = legalize(&ir, caps(target));
            let options = EmitOptions::default();
            let output = match target {
                Target::Ts => canoa_emit_ts::emit(&legal, &options),
                Target::Rust => canoa_emit_rust::emit(&legal, &options),
                Target::Swift => canoa_emit_swift::emit(&legal, &options),
                Target::Kotlin => canoa_emit_kotlin::emit(&legal, &options),
            };
            let text: String = output.files.into_iter().map(|file| file.text).collect();
            expect_file![format!("tests/index-rule-{name}.{}", target.word())].assert_eq(&text);
        }
    }
}

#[test]
fn the_samples_of_the_chapter() {
    check(
        "fn fib(n: int): int {
           if (n < 2) { return n }
           return fib(n - 1) + fib(n - 2)
         }
         fn sumBytes(xs: u8[]): int {
           let s = 0
           for (const x of xs) { s += int(x) }
           return s
         }
         fn bsearch(xs: int[], key: int): int {
           let lo = 0
           let hi = xs.length
           while (lo < hi) {
             const mid = lo + (hi - lo).div(2)
             if (xs[mid] < key) { lo = mid + 1 } else { hi = mid }
           }
           return lo
         }",
        expect![[r#"
            fib: Sub In53, Sub In53, Add Checked
            sumBytes: Add In53
            bsearch: Sub In32, Div In32, Add In53, Add In32
        "#]],
    );
}

#[test]
fn the_operators_give_their_intervals() {
    let of = |lo, hi| Interval::new(lo, hi);
    let max = FULL.hi;
    assert_eq!(of(1, 2).plus(of(-5, 7)), of(-4, 9));
    assert_eq!(of(-3, 2).times(of(-5, 7)), of(-21, 15));
    assert_eq!(of(-3, 2).negated(), of(-2, 3));
    assert_eq!(of(7, 20).quotient(of(2, 3)), of(2, 10));
    assert_eq!(of(-7, 20).quotient(of(2, 3)), of(-20, 20));
    assert_eq!(of(7, 20).quotient(of(0, 3)), of(-20, 20));
    assert_eq!(of(0, max).remainder(of(-10, 4)), of(0, 9));
    assert_eq!(of(-max, 0).remainder(of(10, 10)), of(-9, 0));
    assert_eq!(of(-3, max).remainder(of(10, 10)), of(-9, 9));
    assert_eq!(of(2, 5).remainder(of(1, 100)), of(0, 5));
    assert_eq!(of(2, 5).remainder(of(0, 0)), of(0, 0));
    assert_eq!(of(-7, -2).magnitude(), of(2, 7));
    assert_eq!(of(-7, 3).magnitude(), of(0, 7));
    assert_eq!(of(-7, 3).sign(), of(-1, 1));
    assert_eq!(of(-7, 3).least(of(-1, 1)), of(-7, 1));
    assert_eq!(of(-7, 3).greatest(of(-1, 1)), of(-1, 3));
    // A bound far outside the range stays there.
    let far = FULL.times(FULL).times(FULL);
    assert_eq!(far, of(-(1 << 100), 1 << 100));
    assert_eq!(far.plus(far), far);
    assert_eq!(far.times(far), far);
    assert_eq!(of(0, 4).meet(of(5, 9)), None);
    assert_eq!(of(0, 4).widened(of(-1, 3)), of(-max, 4));
}

#[test]
fn accumulators_meet_their_limits() {
    check(
        "fn inside(xs: int[]): int {
           let s = 0
           for (const x of xs) { s += 4194303 }
           return s
         }
         fn outside(xs: int[]): int {
           let s = 0
           for (const x of xs) { s += 4194304 }
           return s
         }
         fn down(xs: int[]): int {
           let s = 0
           for (const x of xs) { s -= 3; if (x > 0) { s-- } }
           return s
         }
         fn nested(n: int): int {
           let s = 0
           for (const i of 0..<1000) {
             for (const j of 0..<1000) { s += i * j }
           }
           return s
         }
         fn reversed(): int {
           let s = 0
           for (const i of (0..<10).reversed()) { s += i }
           for (const i of (0..=10).step(3)) { s -= i }
           return s
         }",
        expect![[r#"
            inside: Add In53
            outside: Add Checked
            down: Sub In53, Sub In53
            nested: Mul In32 natural, Add Checked, Counter32, Counter32
            reversed: Add In32, Sub In32
        "#]],
    );
}

#[test]
fn loops_without_a_bound_widen() {
    check(
        "fn count(n: int): int {
           let i = 0
           let k = 10
           while (i < n) { i += 1; k = k * 2 }
           return i + k
         }
         fn halves(n: int): int {
           let m = n
           let steps = 0
           while (m > 1) { m = m.div(2); steps++ }
           return steps
         }
         fn chars(s: string): int {
           let n = 0
           for (const c of s.chars()) { n += 1 }
           return n
         }",
        expect![[r#"
            count: Add In53, Mul Checked natural, Add Checked
            halves: Div NoCheck, Add Checked
            chars: Add In53
        "#]],
    );
}

/// CD-numtext-38: a dividend beyond 32 bits that comes from a product, also through a local.
#[test]
fn a_remainder_knows_a_wide_product() {
    check(
        "fn wide(h: int, x: int): int {
           const sum = h * 31 + x
           return sum % 1009 + (h * x) % 7
         }
         fn small(h: int, i: int): int {
           const digit = i % 10
           const product = h * 31
           if (product >= 0 && product < 100) { return product % 7 }
           return (h + i) % 7 + digit * 31 % 7
         }",
        expect![[r#"
            wide: Mul Checked, Add Checked, Rem In53, Mul Checked, Rem In53, Add In32
            small: Rem NoCheck, Mul Checked, Rem NoCheck natural, Add Checked, Rem NoCheck, Mul In32, Rem NoCheck, Add In32
        "#]],
    );
}

#[test]
fn division_and_conversion_keep_only_needed_tests() {
    check(
        "fn ops(a: int, b: int): int {
           const x = a % 10
           const y = a.div(b)
           const z = int.MIN.div(-1)
           const w = a % b
           if (b > 0) { return a.div(b) + a % b + y }
           return x + z + w
         }
         fn fits(i: int): u8 {
           if (i < 0) { return u8(0) }
           const small = u8(i % 256)
           const big = u8(i % 257)
           return small + big
         }",
        expect![[r#"
            ops: Rem NoCheck, Div NoCheck zero, Div NoCheck, Rem NoCheck zero, Div NoCheck, Rem NoCheck, Add Checked, Add Checked, Add Checked, Add Checked
            fits: convert, Rem NoCheck natural, convert, Rem NoCheck natural, convert fit
        "#]],
    );
}

#[test]
fn values_that_other_code_changes_stay_checked() {
    check(
        "fn bump(&n: int) { n += 1 }
         fn change(k: int): int {
           let n = 0
           bump(&n)
           n = n + 1
           let m = 0
           const add = () => { m += 1 }
           add()
           return n + m + k
         }
         fn capture(xs: int[], k: int): int[] {
           const c = 5
           let l = 7
           l = 8
           const f = (x: int) => x + c + l
           return xs.map((x, i) => i + 1).map(f)
         }
         async fn wait(n: int): int {
           if (n < 0 || n > 100) { return 0 }
           await other()
           return n + 1
         }
         async fn other() {}",
        expect![[r#"
            bump: Add Checked
            change: Add Checked, Add Checked, Add Checked
            capture: Add In53, Add In53
            wait: Add In32
            other: 
            lambda: Add Checked
            lambda: Add Checked, Add Checked
        "#]],
    );
}

#[test]
fn counters_fit_in_32_bits_where_their_bounds_do() {
    check(
        "fn small(xs: int[]): int {
           let s = 0
           for (const i of 0..<xs.length) { s += xs[i] }
           for (const i of (0..<xs.length).reversed()) { s += xs[i] }
           return s
         }
         fn wide(n: int): int {
           let s = 0
           for (const i of 0..<n) { s += 1 }
           return s
         }",
        expect![[r#"
            small: Add Checked, Add Checked, Counter32
            wide: Add Checked, Counter64
        "#]],
    );
}

/// A deep nest of loops stays within the budget of visits.
#[test]
fn deep_nests_stay_linear() {
    let depth = 120;
    let mut source = String::from("fn deep(n: int): int {\n  let s = 0\n");
    for level in 0..depth {
        source.push_str(&format!("for (const i{level} of 0..<n) {{\n"));
    }
    source.push_str("s += 1\n");
    source.push_str(&"}\n".repeat(depth));
    source.push_str("  return s\n}");
    // An analysis that is not linear in the depth does not end here. The compiler runs on threads of
    // `STACK_SIZE`; the 2 MiB of a test thread is too small for 120 levels in a debug build.
    let text = std::thread::Builder::new()
        .stack_size(canoa_base::STACK_SIZE)
        .spawn(move || marks(&source))
        .expect("a thread starts")
        .join()
        .expect("the marks");
    assert!(text.starts_with("deep: Add Checked"), "{text}");
}
