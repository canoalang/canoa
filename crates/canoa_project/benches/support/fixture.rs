//! TEST4's deterministic rich project (testing 12.6, seed 1).
use std::sync::Arc;

pub struct Fixture {
    pub modules: Vec<(String, Arc<str>)>,
    pub edited: Arc<str>,
}

struct SplitMix64(u64);
impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^ (value >> 31)
    }
}

pub fn generate(subset: bool) -> Fixture {
    let mut random = SplitMix64(1);
    let mut modules: Vec<(String, Arc<str>)> = Vec::new();
    for module in 0..500 {
        let groups = if module == 0 { 10 } else { 1 };
        let mut lines = Vec::new();
        if module > 0 {
            let prior = random.next() as usize % module;
            lines.push(format!(
                "import {{ m{prior:03}_f0 as base }} from \"./m{prior:03}\""
            ));
        }
        for group in 0..groups {
            let suffix = format!("M{module:03}G{group}");
            lines.extend([
                format!("export type Item{suffix} = {{"),
                "  value: int".into(),
                "}".into(),
                format!("export type Info{suffix} = {{"),
                "  tag: string".into(),
                "}".into(),
                format!("export enum Event{suffix} {{"),
                "  Value(value: int),".into(),
                "  Empty".into(),
                "}".into(),
                format!("export enum Mode{suffix} {{"),
                "  Fast,".into(),
                "  Slow".into(),
                "}".into(),
                format!(
                    "{} state{group}: int = {}",
                    if subset { "const" } else { "let" },
                    random.next() % 97
                ),
            ]);
        }
        for function in 0..groups * 10 {
            let group = function / 10;
            let suffix = format!("M{module:03}G{group}");
            let delta = random.next() % 97 + 1;
            lines.push(format!(
                "export fn m{module:03}_f{function}(values: int[], value: int): string {{"
            ));
            if module == 0 && function < 50 {
                lines.extend(["  let total =".into(), format!("    state{group} + value")]);
            } else {
                lines.push(format!("  let total = state{group} + value"));
            }
            lines.extend([
                format!("  const item: Item{suffix} = {{ value: value }}"),
                format!("  const info: Info{suffix} = {{ tag: \"tag{delta}\" }}"),
                format!("  const event: Event{suffix} = value > 0 ? .Value(value) : .Empty"),
                format!("  const mode: Mode{suffix} = value > 0 ? .Fast : .Slow"),
                "  for (const element of values) { total += element }".into(),
                "  const selected = match (event) {".into(),
                "    .Value(number) => number,".into(), "    .Empty => 0".into(), "  }".into(),
                if subset { format!("  const increment = {delta}") } else { format!("  const step = (x: int) => x + {delta}") },
                if subset { "  const mapped = selected + increment".into() } else { "  const mapped = step(selected)".into() },
                format!("  const previous = {}(values, value)", if module == 0 { "m000_f0" } else { "base" }),
                "  const active = mode == .Fast".into(),
                "  const label = `${info.tag}:${item.value}:${mapped}:${active}:${previous}:${total}`".into(),
                "  return label".into(), "}".into(),
            ]);
        }
        assert_eq!(lines.len(), if module == 0 { 2000 } else { 196 });
        if (1..=196).contains(&module) {
            lines.push("// pad".into());
        }
        modules.push((
            format!("src/m{module:03}.cn"),
            Arc::from(lines.join("\n") + "\n"),
        ));
    }
    assert_eq!(
        modules
            .iter()
            .map(|(_, text)| text.lines().count())
            .sum::<usize>(),
        100000
    );
    let edited: Arc<str> = Arc::from(modules[0].1.replacen(
        "state0 + value",
        "state0 + value + 1",
        1,
    ));
    Fixture { modules, edited }
}
