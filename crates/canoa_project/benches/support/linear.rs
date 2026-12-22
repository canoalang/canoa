//! The four hard inputs of the linear-time contract (`spec/toolchain/testing.md`, section 12.7; TEST4,
//! CD-testing-45) and their series. Pure text: the harness in `compiler.rs` owns the clocks.

/// One series of one input: the parameter of each size and the text of its one module.
pub struct Series {
    pub input: &'static str,
    pub series: &'static str,
    pub sizes: Vec<(usize, String)>,
}

/// Input 1: `n` reads of a `let` in a loop.
pub fn reads(n: usize) -> String {
    let mut text = String::from(
        "fn reads(): int {\n  let x = 1\n  let s = 0\n  let i = 0\n  while (i < 1) {\n",
    );
    text += &"    s += x\n".repeat(n);
    text +=
        "    i += 1\n  }\n  x = 2\n  return s + x\n}\n\nexport fn main() {\n  print(reads())\n}\n";
    text
}

/// Input 2: `k` levels of `if` and `while`, alternating, with one binding for the whole nest.
fn nest(index: usize, k: usize) -> String {
    let mut text = format!("fn nest{index}(c: bool): int {{\n  let n = 0\n");
    for level in 0..k {
        let head = if level % 2 == 0 {
            "if (c)"
        } else {
            "while (n < 1)"
        };
        text += &format!("{}{head} {{\n", "  ".repeat(level + 1));
    }
    text += &format!("{}n += 1\n", "  ".repeat(k + 1));
    for level in (0..k).rev() {
        text += &format!("{}}}\n", "  ".repeat(level + 1));
    }
    text + "  return n\n}\n"
}

/// Input 3: one call nested `d` times.
fn calls(index: usize, d: usize) -> String {
    format!(
        "fn call{index}(a: int): int {{\n  const r = {}a{}\n  return r\n}}\n",
        "id(".repeat(d),
        ")".repeat(d)
    )
}

/// Input 4: one chain of `n` operands.
fn chain(index: usize, n: usize) -> String {
    format!(
        "fn chain{index}(a: int): int {{\n  const r = {}\n  return r\n}}\n",
        vec!["a"; n].join(" + ")
    )
}

/// The name, the text before the functions, one function, the depth series and the depth 64 of an input.
type Input = (
    &'static str,
    &'static str,
    fn(usize, usize) -> String,
    [usize; 4],
    usize,
);

const ID: &str = "fn id(x: int): int {\n  return x\n}\n";

fn module(prefix: &str, functions: usize, one: impl Fn(usize) -> String) -> String {
    (0..functions).fold(prefix.to_string(), |text, index| text + "\n" + &one(index))
}

/// The series of the table of section 12.7: a depth series of 200 functions and a count series at the depth 64.
pub fn series() -> Vec<Series> {
    let mut all = vec![Series {
        input: "1: reads",
        series: "count",
        sizes: [1_000, 2_000, 4_000, 8_000, 16_000]
            .map(|n| (n, reads(n)))
            .into(),
    }];
    let inputs: [Input; 3] = [
        ("2: nesting", "", nest, [14, 30, 62, 126], 30),
        ("3: nested calls", ID, calls, [14, 30, 62, 126], 30),
        ("4: chain", "", chain, [29, 61, 125, 253], 61),
    ];
    for (input, prefix, one, depths, at_64) in inputs {
        all.push(Series {
            input,
            series: "depth",
            sizes: depths
                .map(|depth| (depth, module(prefix, 200, |i| one(i, depth))))
                .into(),
        });
        all.push(Series {
            input,
            series: "count",
            sizes: [250, 500, 1_000, 2_000]
                .map(|count| (count, module(prefix, count, |i| one(i, at_64))))
                .into(),
        });
    }
    all
}

/// The size of an input: its significant tokens, the tokens that are not trivia (grammar 1.1).
pub fn tokens(text: &str) -> usize {
    use canoa_syntax::SyntaxKind::*;
    let (tokens, _) = canoa_syntax::lex(text);
    (tokens.kinds.iter())
        .filter(|kind| {
            !matches!(
                kind,
                Whitespace | Newline | LineComment | BlockComment | DocComment
            )
        })
        .count()
}

/// The generators give the samples of section 12.7, token for token.
pub fn check_samples() -> Result<(), String> {
    let samples = [
        (
            reads(2),
            "fn reads(): int {\n  let x = 1\n  let s = 0\n  let i = 0\n  while (i < 1) {\n    s += x\n    s += x\n    i += 1\n  }\n  x = 2\n  return s + x\n}\n\nexport fn main() {\n  print(reads())\n}\n",
        ),
        (
            nest(0, 4),
            "fn nest0(c: bool): int {\n  let n = 0\n  if (c) {\n    while (n < 1) {\n      if (c) {\n        while (n < 1) {\n          n += 1\n        }\n      }\n    }\n  }\n  return n\n}\n",
        ),
        (
            module(ID, 1, |i| calls(i, 3)),
            "fn id(x: int): int {\n  return x\n}\n\nfn call0(a: int): int {\n  const r = id(id(id(a)))\n  return r\n}\n",
        ),
        (
            chain(0, 4),
            "fn chain0(a: int): int {\n  const r = a + a + a + a\n  return r\n}\n",
        ),
    ];
    for (generated, sample) in samples {
        let kinds = |text: &str| canoa_syntax::lex(text).0.kinds;
        if kinds(&generated) != kinds(sample) || tokens(&generated) != tokens(sample) {
            return Err(format!(
                "the generator does not give the sample of section 12.7:\n{generated}"
            ));
        }
    }
    Ok(())
}
