//! The program generator of TEST7, point 5 (testing, section 8.3): one seed gives one module with the forms of
//! values and ownership. No program traps, and none has a point of G10.

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `low..=high`.
    fn range(&mut self, low: usize, high: usize) -> usize {
        low + (self.next() % (high - low + 1) as u64) as usize
    }

    /// True `percent` times of 100.
    fn chance(&mut self, percent: usize) -> bool {
        self.range(1, 100) <= percent
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.range(0, of.len() - 1)]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Text,
    Ints,
    Map,
    Set,
    Record(usize),
    Records(usize),
    Enum(usize),
}

#[derive(Clone)]
struct Var {
    name: String,
    ty: Ty,
    /// A `let`, an `&` parameter or module state.
    mutable: bool,
    changed: bool,
    /// An `&` parameter: a kept lambda cannot capture it.
    reference: bool,
    state: bool,
    /// The `&` loops that go over it now; nothing else reaches it there.
    locked: usize,
    /// An arm of a `match` on it is around the place, so its variant is known there.
    matched: bool,
}

#[derive(Clone)]
struct Lambda {
    name: String,
    gives: bool,
    /// It reads or changes a variable that an `&` loop could hold.
    called: bool,
    grows: bool,
}

struct Function {
    name: String,
    params: Vec<(Ty, bool)>,
    result: Option<Ty>,
    /// It reads or changes module state, itself or through a call.
    state: bool,
    /// It makes an array longer, itself or through a call.
    grows: bool,
    /// It goes over the elements of an array.
    over: bool,
    cost: usize,
}

/// The most statements that one call of a function may run.
const MOST: usize = 600;
/// The most elements that the loops of a module with a nested loop over elements may add to its arrays.
const ADDED: usize = 80;
const KEYS: [&str; 4] = ["ada", "bo", "é", "😀"];

struct Writer {
    rng: Rng,
    lines: Vec<String>,
    indent: usize,
    records: Vec<Vec<(String, Ty)>>,
    enums: Vec<Vec<Vec<Ty>>>,
    functions: Vec<Function>,
    vars: Vec<Var>,
    lambdas: Vec<Lambda>,
    names: usize,
    /// How often the current place runs in one call, and how many loops are around it.
    turns: usize,
    loops: usize,
    /// A loop over the elements of an array is around the place: an array does not grow there.
    over_elements: bool,
    cost: usize,
    state: bool,
    grows: bool,
    over: bool,
    /// The elements that the module adds in one call of each function.
    added: usize,
    /// A loop over elements is inside another one, so the work grows with a power of the length.
    nested: bool,
    /// The body of an `async fn`: it has no module state, no call and no output.
    task: bool,
    /// A body of a lambda: a short one, with no call of a lambda.
    lambda: bool,
}

/// The module of a seed. A text with a wrong length or with too much work is written again with the next numbers.
pub fn program(seed: u64) -> String {
    let mut rng = Rng(seed);
    loop {
        let mut writer = Writer::new(rng);
        writer.module();
        let short = !writer.nested || writer.added <= ADDED;
        if short && (50..=300).contains(&writer.lines.len()) {
            return writer.lines.join("\n") + "\n";
        }
        rng = writer.rng;
    }
}

impl Writer {
    fn new(rng: Rng) -> Writer {
        Writer {
            rng,
            lines: Vec::new(),
            indent: 0,
            records: Vec::new(),
            enums: Vec::new(),
            functions: Vec::new(),
            vars: Vec::new(),
            lambdas: Vec::new(),
            names: 0,
            turns: 1,
            loops: 0,
            over_elements: false,
            cost: 0,
            state: false,
            grows: false,
            over: false,
            added: 0,
            nested: false,
            task: false,
            lambda: false,
        }
    }

    fn line(&mut self, text: &str) {
        self.lines
            .push(format!("{}{text}", "  ".repeat(self.indent)));
    }

    fn open(&mut self, text: &str) {
        self.line(text);
        self.indent += 1;
    }

    fn close(&mut self, text: &str) {
        self.indent -= 1;
        self.line(text);
    }

    fn name(&mut self, start: &str) -> String {
        self.names += 1;
        format!("{start}{}", self.names)
    }

    fn spelled(&self, ty: Ty) -> String {
        match ty {
            Ty::Int => "int".into(),
            Ty::Text => "string".into(),
            Ty::Ints => "int[]".into(),
            Ty::Map => "Map<string, int>".into(),
            Ty::Set => "Set<int>".into(),
            Ty::Record(n) => format!("R{n}"),
            Ty::Records(n) => format!("R{n}[]"),
            Ty::Enum(n) => format!("E{n}"),
        }
    }

    fn any_type(&mut self) -> Ty {
        let record = self.rng.range(0, self.records.len() - 1);
        match self.rng.range(0, 10) {
            0 | 1 => Ty::Int,
            2 => Ty::Text,
            3 | 4 => Ty::Ints,
            5 => Ty::Map,
            6 => Ty::Set,
            7 | 8 => Ty::Record(record),
            9 => Ty::Records(record),
            _ => Ty::Enum(self.rng.range(0, self.enums.len() - 1)),
        }
    }

    // ---- The module ----

    fn module(&mut self) {
        for n in 0..self.rng.range(1, 4) {
            let mut fields = Vec::new();
            for field in 0..self.rng.range(1, 4) {
                let ty = match self.rng.range(0, 3) {
                    0 => Ty::Int,
                    1 => Ty::Text,
                    2 => Ty::Ints,
                    _ if n > 0 => Ty::Record(self.rng.range(0, n - 1)),
                    _ => Ty::Ints,
                };
                fields.push((format!("f{field}"), ty));
            }
            let text: Vec<_> = (fields.iter())
                .map(|(name, ty)| format!("{name}: {}", self.spelled(*ty)))
                .collect();
            self.line(&format!("type R{n} = {{ {} }}", text.join(", ")));
            self.records.push(fields);
        }
        for n in 0..self.rng.range(1, 2) {
            let mut variants = Vec::new();
            for _ in 0..self.rng.range(1, 3) {
                let mut payload = Vec::new();
                for _ in 0..self.rng.range(1, 2) {
                    let record = Ty::Record(self.rng.range(0, self.records.len() - 1));
                    payload.push(*self.rng.pick(&[Ty::Int, Ty::Text, Ty::Ints, record]));
                }
                variants.push(payload);
            }
            variants.push(Vec::new());
            let text: Vec<_> = (variants.iter().enumerate())
                .map(|(v, payload)| {
                    let fields: Vec<_> = (payload.iter().enumerate())
                        .map(|(f, ty)| format!("g{f}: {}", self.spelled(*ty)))
                        .collect();
                    match fields.is_empty() {
                        true => format!("V{v}"),
                        false => format!("V{v}({})", fields.join(", ")),
                    }
                })
                .collect();
            self.line(&format!("enum E{n} {{ {} }}", text.join(", ")));
            self.enums.push(variants);
        }
        for n in 0..self.enums.len() {
            self.maker(n);
        }
        let mut state = Vec::new();
        for n in 0..self.rng.range(0, 2) {
            let ty = match self.any_type() {
                Ty::Enum(_) => Ty::Ints,
                ty => ty,
            };
            let value = self.literal(ty, true);
            self.line(&format!("let s{n}: {} = {value}", self.spelled(ty)));
            state.push(Var {
                name: format!("s{n}"),
                ty,
                mutable: true,
                changed: true,
                reference: false,
                state: true,
                locked: 0,
                matched: false,
            });
        }
        for n in 0..self.rng.range(3, 8) {
            self.function(n, &state);
        }
        let tasks = self.rng.range(0, 2);
        for n in 0..tasks {
            self.task(n);
        }
        self.main(&state, tasks);
    }

    /// A value of an enum comes from a function, so no `match` knows its variant.
    fn maker(&mut self, n: usize) {
        self.line("");
        self.open(&format!("fn e{n}(k: int): E{n} {{"));
        let count = self.enums[n].len();
        for variant in 0..count {
            let values: Vec<_> = (self.enums[n][variant].clone().into_iter())
                .map(|ty| match ty {
                    Ty::Int => "k".into(),
                    ty => self.literal(ty, false),
                })
                .collect();
            let value = match values.is_empty() {
                true => format!(".V{variant}"),
                false => format!(".V{variant}({})", values.join(", ")),
            };
            match variant + 1 == count {
                true => self.line(&format!("return {value}")),
                false => self.line(&format!(
                    "if (k % {count} == {variant}) {{ return {value} }}"
                )),
            }
        }
        self.close("}");
    }

    fn start_body(&mut self, vars: Vec<Var>) {
        self.vars = vars;
        self.lambdas.clear();
        self.cost = 0;
        self.state = false;
        self.grows = false;
        self.over = false;
    }

    fn params(&mut self, by_reference: bool) -> (Vec<(Ty, bool)>, Vec<Var>, String) {
        let mut params = Vec::new();
        let mut vars = Vec::new();
        let mut text = Vec::new();
        for _ in 0..self.rng.range(0, 3) {
            let ty = self.any_type();
            let reference = by_reference && self.rng.chance(45);
            let name = self.name("p");
            let mark = if reference { "&" } else { "" };
            text.push(format!("{mark}{name}: {}", self.spelled(ty)));
            params.push((ty, reference));
            vars.push(Var {
                name,
                ty,
                mutable: reference,
                changed: false,
                reference,
                state: false,
                locked: 0,
                matched: false,
            });
        }
        (params, vars, text.join(", "))
    }

    fn function(&mut self, n: usize, state: &[Var]) {
        let (params, own, text) = self.params(true);
        let result = match self.rng.chance(70) {
            true => Some(self.any_type()),
            false => None,
        };
        let written = result.map_or(String::new(), |ty| format!(": {}", self.spelled(ty)));
        self.line("");
        self.open(&format!("fn f{n}({text}){written} {{"));
        self.start_body(state.iter().cloned().chain(own).collect());
        let outer = state.len();
        let count = self.rng.range(2, 5);
        self.statements(count);
        self.finish(outer);
        if let Some(ty) = result {
            let value = self.value(ty);
            self.line(&format!("return {value}"));
        }
        self.close("}");
        self.functions.push(Function {
            name: format!("f{n}"),
            params,
            result,
            state: self.state,
            grows: self.grows,
            over: self.over,
            cost: self.cost,
        });
    }

    fn task(&mut self, n: usize) {
        let (params, mut vars, text) = self.params(false);
        self.line("");
        self.open(&format!("async fn t{n}({text}): string[] {{"));
        self.line("let log: string[] = []");
        self.task = true;
        self.start_body(std::mem::take(&mut vars));
        let count = self.rng.range(2, 4);
        self.statements(count);
        self.finish(0);
        self.line("log.push(\"end\")");
        self.line("return log");
        self.task = false;
        self.close("}");
        self.functions.push(Function {
            name: format!("t{n}"),
            params,
            result: None,
            state: false,
            grows: false,
            over: self.over,
            cost: MOST + 1,
        });
    }

    fn main(&mut self, state: &[Var], tasks: usize) {
        self.line("");
        let mark = if tasks > 0 { "async " } else { "" };
        self.open(&format!("export {mark}fn main() {{"));
        self.start_body(state.to_vec());
        let types: Vec<_> = (0..self.records.len())
            .map(Ty::Record)
            .chain((0..self.enums.len()).map(Ty::Enum))
            .chain([Ty::Map, Ty::Set, Ty::Ints])
            .collect();
        for ty in types {
            self.binding(ty);
        }
        let plain = self.functions.len() - tasks;
        for n in 0..plain {
            let count = self.rng.range(0, 1);
            self.statements(count);
            self.call(n);
        }
        for n in plain..self.functions.len() {
            let args = self.arguments(n).expect("a task takes no place");
            let task = self.name("t");
            let kept = self.name("v");
            let name = self.functions[n].name.clone();
            self.line(&format!("const {task} = spawn {name}({args})"));
            self.line(&format!("const {kept} = await {task}"));
            self.line(&format!("print({kept})"));
        }
        let count = self.rng.range(1, 3);
        self.statements(count);
        self.finish(state.len());
        for var in state {
            self.line(&format!("print({})", var.name));
        }
        self.close("}");
    }

    // ---- Statements ----

    /// The end of a block: each `let` and `&` of it has a change, and each binding is in the output.
    fn finish(&mut self, outer: usize) {
        for at in outer..self.vars.len() {
            if self.vars[at].mutable && !self.vars[at].changed {
                let Var { name, ty, .. } = self.vars[at].clone();
                self.change(&name, ty);
                self.vars[at].changed = true;
            }
        }
        for at in outer..self.vars.len() {
            let name = self.vars[at].name.clone();
            self.show(&name);
        }
        for at in 0..self.lambdas.len() {
            if !self.lambdas[at].called {
                self.call_lambda(at);
            }
        }
    }

    fn show(&mut self, value: &str) {
        match self.task {
            true => self.line(&format!("log.push(`${{{value}}}`)")),
            false => self.line(&format!("print({value})")),
        }
    }

    fn statements(&mut self, count: usize) {
        for _ in 0..count {
            self.statement();
        }
    }

    fn statement(&mut self) {
        self.cost += self.turns;
        let deep = self.loops >= 2 || self.indent >= 4;
        match self.rng.range(0, 19) {
            0..=3 => {
                let ty = self.any_type();
                self.binding(ty);
            }
            4..=8 => self.change_one(),
            9 | 10 if !deep => self.branch(),
            11 | 12 if !deep => self.over(),
            13 if !deep => self.counted(),
            14 | 15 if !deep => self.matched(),
            16 if self.loops == 0 && !self.lambda => self.new_lambda(),
            17 if !self.lambdas.is_empty() && self.unlocked() => {
                let at = self.rng.range(0, self.lambdas.len() - 1);
                if !(self.over_elements && self.lambdas[at].grows) {
                    self.call_lambda(at);
                }
            }
            18 if !self.functions.is_empty() && !self.task => {
                let at = self.rng.range(0, self.functions.len() - 1);
                if self.allowed(at) {
                    self.call(at);
                }
            }
            _ => self.change_one(),
        }
    }

    fn unlocked(&self) -> bool {
        self.vars.iter().all(|var| var.locked == 0)
    }

    fn binding(&mut self, ty: Ty) {
        let mutable = self.rng.chance(60);
        let value = self.first(ty, mutable);
        let name = self.name("v");
        let word = if mutable { "let" } else { "const" };
        self.line(&format!("{word} {name}: {} = {value}", self.spelled(ty)));
        self.bind(name, ty, mutable);
    }

    /// The first value of a variable. A `let` says with a spread that it wants a copy (W3).
    fn first(&mut self, ty: Ty, mutable: bool) -> String {
        if !mutable {
            return self.value(ty);
        }
        match self.place(ty) {
            Some(place) if self.rng.chance(50) => match ty {
                Ty::Int => format!("({place} + 1) % 1000"),
                Ty::Text => format!("`${{{place}}}-`"),
                Ty::Record(_) => format!("{{ ...{place} }}"),
                Ty::Ints | Ty::Records(_) => format!("[...{place}]"),
                _ => self.literal(ty, false),
            },
            _ => self.literal(ty, false),
        }
    }

    fn bind(&mut self, name: String, ty: Ty, mutable: bool) {
        self.vars.push(Var {
            name,
            ty,
            mutable,
            changed: false,
            reference: false,
            state: false,
            locked: 0,
            matched: false,
        });
    }

    fn change_one(&mut self) {
        let places: Vec<usize> = (0..self.vars.len())
            .filter(|&at| self.vars[at].mutable && self.vars[at].locked == 0)
            .collect();
        if places.is_empty() {
            if !self.lambda {
                self.binding(Ty::Ints);
            }
            return;
        }
        let at = *self.rng.pick(&places);
        self.touch(at);
        self.vars[at].changed = true;
        let Var { name, ty, .. } = self.vars[at].clone();
        self.change(&name, ty);
    }

    fn touch(&mut self, at: usize) {
        self.state |= self.vars[at].state;
    }

    /// Changes a place: the whole value or a part of it.
    fn change(&mut self, place: &str, ty: Ty) {
        let grows = !self.over_elements;
        let text = match ty {
            Ty::Ints if grows && self.rng.chance(40) => {
                self.grows = true;
                self.added += self.turns;
                format!("{place}.push({})", self.value(Ty::Int))
            }
            Ty::Ints if self.rng.chance(75) => {
                let at = self.index(place);
                format!("{place}[{at}] = {}", self.value(Ty::Int))
            }
            Ty::Map if self.rng.chance(85) => {
                let key = *self.rng.pick(&KEYS);
                format!("{place}.set(\"{key}\", {})", self.value(Ty::Int))
            }
            Ty::Set if self.rng.chance(85) => format!("{place}.add({})", self.value(Ty::Int)),
            Ty::Record(n) if self.rng.chance(80) => {
                let (field, ty) = self.rng.pick(&self.records[n]).clone();
                return self.change(&format!("{place}.{field}"), ty);
            }
            Ty::Records(n) if grows && self.rng.chance(35) => {
                self.grows = true;
                self.added += self.turns;
                format!("{place}.push({})", self.value(Ty::Record(n)))
            }
            Ty::Records(n) if self.rng.chance(80) => {
                let at = self.index(place);
                return self.change(&format!("{place}[{at}]"), Ty::Record(n));
            }
            _ => {
                let value = match self.value(ty) {
                    same if same == place => self.literal(ty, false),
                    value => value,
                };
                // The output reads the value that ends here, so no change is lost.
                self.show(place);
                format!("{place} = {value}")
            }
        };
        self.line(&text);
    }

    fn index(&mut self, array: &str) -> String {
        let n = self.rng.range(0, 999);
        format!("{n} % {array}.length")
    }

    /// A block that `write` fills; its own names end with it.
    fn block(&mut self, write: impl FnOnce(&mut Self)) {
        let (vars, lambdas) = (self.vars.len(), self.lambdas.len());
        let hidden = self.lambdas.clone();
        self.indent += 1;
        write(self);
        let called: Vec<_> = self.lambdas.iter().map(|l| l.called).collect();
        // The end of the block calls the lambdas of the block only.
        for (lambda, _) in self.lambdas.iter_mut().zip(&hidden) {
            lambda.called = true;
        }
        self.finish(vars);
        self.vars.truncate(vars);
        self.lambdas.truncate(lambdas);
        for (lambda, called) in self.lambdas.iter_mut().zip(called) {
            lambda.called = called;
        }
        self.indent -= 1;
    }

    fn branch(&mut self) {
        let Some(test) = self.test() else {
            return self.binding(Ty::Ints);
        };
        self.line(&format!("if ({test}) {{"));
        let count = self.rng.range(1, 2);
        self.block(|w| w.statements(count));
        if self.rng.chance(50) {
            self.line("} else {");
            let count = self.rng.range(1, 2);
            self.block(|w| w.statements(count));
        }
        self.line("}");
    }

    fn over(&mut self) {
        let arrays: Vec<usize> = (0..self.vars.len())
            .filter(|&at| matches!(self.vars[at].ty, Ty::Ints | Ty::Records(_)))
            .filter(|&at| self.vars[at].locked == 0)
            .collect();
        if arrays.is_empty() {
            return self.binding(Ty::Ints);
        }
        let at = *self.rng.pick(&arrays);
        self.touch(at);
        let var = self.vars[at].clone();
        let ty = match var.ty {
            Ty::Records(n) => Ty::Record(n),
            _ => Ty::Int,
        };
        let name = self.name("x");
        let by_reference = var.mutable && !var.state && self.rng.chance(50);
        let mark = if by_reference { "&" } else { "const " };
        self.line(&format!("for ({mark}{name} of {}) {{", var.name));
        if by_reference {
            self.vars[at].locked += 1;
            self.vars[at].changed = true;
        }
        self.over = true;
        self.nested |= self.over_elements;
        let before = std::mem::replace(&mut self.over_elements, true);
        self.looped(8, |w| {
            w.bind(name, ty, by_reference);
            if let Some(var) = w.vars.last_mut() {
                var.reference = by_reference;
            }
            let count = w.rng.range(1, 2);
            w.statements(count);
        });
        self.over_elements = before;
        self.vars[at].locked -= usize::from(by_reference);
        self.line("}");
    }

    fn counted(&mut self) {
        let turns = match self.loops {
            0 => self.rng.range(2, 20),
            _ => self.rng.range(2, 5),
        };
        let name = self.name("i");
        self.line(&format!("let {name} = 0"));
        self.line(&format!("while ({name} < {turns}) {{"));
        self.looped(turns, |w| {
            let count = w.rng.range(1, 3);
            let vars = w.vars.len();
            // The counter is a number to read and no place to change.
            w.bind(name.clone(), Ty::Int, false);
            w.statements(count);
            w.vars.remove(vars);
            w.line(&format!("{name}++"));
        });
        self.line("}");
    }

    fn looped(&mut self, turns: usize, write: impl FnOnce(&mut Self)) {
        let before = self.turns;
        self.turns *= turns;
        self.loops += 1;
        self.block(write);
        self.loops -= 1;
        self.turns = before;
    }

    fn matched(&mut self) {
        let found: Vec<usize> = (0..self.vars.len())
            .filter(|&at| matches!(self.vars[at].ty, Ty::Enum(_)) && self.vars[at].locked == 0)
            .filter(|&at| !self.vars[at].matched)
            .collect();
        if found.is_empty() {
            let n = self.rng.range(0, self.enums.len() - 1);
            return self.binding(Ty::Enum(n));
        }
        let at = *self.rng.pick(&found);
        self.touch(at);
        let var = self.vars[at].clone();
        let Ty::Enum(n) = var.ty else { unreachable!() };
        self.open(&format!("match ({}) {{", var.name));
        self.vars[at].matched = true;
        for (variant, payload) in self.enums[n].clone().into_iter().enumerate() {
            let names: Vec<_> = payload.iter().map(|_| self.name("m")).collect();
            let pattern = match names.is_empty() {
                true => format!(".V{variant}"),
                false => format!(".V{variant}({})", names.join(", ")),
            };
            self.line(&format!("{pattern} => {{"));
            self.block(|w| {
                for (name, ty) in names.into_iter().zip(payload) {
                    w.bind(name, ty, false);
                }
                let count = w.rng.range(1, 2);
                w.statements(count);
            });
            self.line("}");
        }
        self.vars[at].matched = false;
        self.close("}");
    }

    // ---- Functions and lambdas ----

    fn allowed(&self, at: usize) -> bool {
        let function = &self.functions[at];
        let cost = function.cost.saturating_mul(self.turns);
        (!self.lambda && !self.task && self.cost + cost <= MOST)
            && (!function.state || self.unlocked())
            && !(self.over_elements && function.grows)
    }

    /// The arguments of a call: each `&` one is a place of its own variable.
    fn arguments(&mut self, at: usize) -> Option<String> {
        let params = self.functions[at].params.clone();
        let touches = self.functions[at].state;
        let mut taken: Vec<usize> = Vec::new();
        let mut args = Vec::new();
        for (ty, reference) in &params {
            if !reference {
                args.push(String::new());
                continue;
            }
            let places: Vec<usize> = (0..self.vars.len())
                .filter(|&at| self.vars[at].ty == *ty && self.vars[at].mutable)
                .filter(|&at| self.vars[at].locked == 0 && !taken.contains(&at))
                .filter(|&at| !(touches && self.vars[at].state))
                .collect();
            if places.is_empty() {
                return None;
            }
            let at = *self.rng.pick(&places);
            taken.push(at);
            self.touch(at);
            self.vars[at].changed = true;
            args.push(format!("&{}", self.vars[at].name));
        }
        // No other argument reads a variable that the call changes.
        for &at in &taken {
            self.vars[at].locked += 1;
        }
        for (arg, (ty, reference)) in args.iter_mut().zip(params) {
            if !reference {
                *arg = self.value(ty);
            }
        }
        for at in taken {
            self.vars[at].locked -= 1;
        }
        Some(args.join(", "))
    }

    fn call(&mut self, at: usize) {
        // `main` calls every function, so it makes the places that the call needs.
        let needs: Vec<_> = (self.functions[at].params.iter())
            .filter(|(_, reference)| *reference)
            .map(|(ty, _)| *ty)
            .collect();
        for ty in needs {
            let value = self.first(ty, true);
            let name = self.name("v");
            self.line(&format!("let {name}: {} = {value}", self.spelled(ty)));
            self.bind(name, ty, true);
        }
        let args = self.arguments(at).expect("a place for each argument");
        let function = &self.functions[at];
        self.state |= function.state;
        self.grows |= function.grows;
        self.nested |= self.over_elements && function.over;
        self.cost += function.cost * self.turns;
        let call = format!("{}({args})", function.name);
        match function.result {
            Some(ty) => {
                let name = self.name("v");
                self.line(&format!("const {name} = {call}"));
                self.bind(name, ty, false);
            }
            None => self.line(&call),
        }
    }

    fn new_lambda(&mut self) {
        let kept = self.rng.chance(50);
        let name = self.name("l");
        let word = if kept { "let" } else { "const" };
        // A lambda with a name cannot capture an `&` parameter.
        let hidden: Vec<usize> = (0..self.vars.len())
            .filter(|&at| self.vars[at].reference)
            .collect();
        for &at in &hidden {
            self.vars[at].locked += 1;
        }
        let gives = self.rng.chance(60);
        // The calls of the lambda make an array longer, not its text.
        let before = std::mem::replace(&mut self.grows, false);
        self.lambda_value(&format!("{word} {name} = "), gives);
        if kept {
            self.lambda_value(&format!("{name} = "), gives);
        }
        for at in hidden {
            self.vars[at].locked -= 1;
        }
        self.lambdas.push(Lambda {
            name,
            gives,
            called: false,
            grows: std::mem::replace(&mut self.grows, before),
        });
    }

    fn lambda_value(&mut self, start: &str, gives: bool) {
        let param = self.name("x");
        let vars = self.vars.len();
        self.bind(param.clone(), Ty::Int, false);
        self.lambda = true;
        if gives && self.rng.chance(50) {
            let value = match self.value(Ty::Int) {
                value if value.contains(&param) => value,
                value => format!("({value} + {param}) % 1000"),
            };
            self.line(&format!("{start}({param}: int) => {value}"));
        } else {
            self.open(&format!("{start}({param}: int) => {{"));
            let first = self.lines.len();
            self.change_one();
            if !self.lines[first..].iter().any(|line| line.contains(&param)) {
                self.show(&param);
            }
            if gives {
                let value = self.value(Ty::Int);
                self.line(&format!("return {value}"));
            }
            self.close("}");
        }
        self.lambda = false;
        self.vars.truncate(vars);
    }

    fn call_lambda(&mut self, at: usize) {
        let value = self.value(Ty::Int);
        self.lambdas[at].called = true;
        self.cost += self.turns;
        let Lambda {
            name, gives, grows, ..
        } = self.lambdas[at].clone();
        self.grows |= grows;
        match gives {
            true => self.show(&format!("{name}({value})")),
            false => self.line(&format!("{name}({value})")),
        }
    }

    // ---- Values ----

    /// The places that hold a value of a type: a variable, or a field at most two steps into one.
    fn places(&self, ty: Ty) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for (at, var) in self.vars.iter().enumerate() {
            if var.locked == 0 && !(var.matched && var.ty == ty) {
                self.parts(at, &var.name, var.ty, ty, 2, &mut found);
            }
        }
        found
    }

    fn parts(
        &self,
        at: usize,
        place: &str,
        of: Ty,
        ty: Ty,
        steps: usize,
        found: &mut Vec<(usize, String)>,
    ) {
        if of == ty {
            found.push((at, place.into()));
        }
        if let Ty::Record(n) = of
            && steps > 0
        {
            for (field, of) in &self.records[n] {
                self.parts(at, &format!("{place}.{field}"), *of, ty, steps - 1, found);
            }
        }
    }

    fn place(&mut self, ty: Ty) -> Option<String> {
        let found = self.places(ty);
        if found.is_empty() {
            return None;
        }
        let (at, place) = self.rng.pick(&found).clone();
        self.touch(at);
        Some(place)
    }

    fn value(&mut self, ty: Ty) -> String {
        match ty {
            Ty::Int => self.int(),
            Ty::Text => self.text(),
            _ => {
                if self.rng.chance(60)
                    && let Some(place) = self.place(ty)
                {
                    return place;
                }
                if let Ty::Record(n) = ty
                    && self.rng.chance(30)
                    && let Some(array) = self.place(Ty::Records(n))
                {
                    let at = self.index(&array);
                    return format!("{array}[{at}]");
                }
                if ty == Ty::Ints
                    && !self.lambda
                    && self.rng.chance(40)
                    && let Some(text) = self.mapped()
                {
                    return text;
                }
                self.literal(ty, false)
            }
        }
    }

    /// A lambda that is only called: it can read an `&` parameter.
    fn mapped(&mut self) -> Option<String> {
        let record = self.rng.range(0, self.records.len() - 1);
        let (of, ty) = *self.rng.pick(&[
            (Ty::Ints, Ty::Int),
            (Ty::Records(record), Ty::Record(record)),
        ]);
        let array = self.place(of)?;
        let name = self.name("x");
        self.bind(name.clone(), ty, false);
        self.lambda = true;
        let value = self.int();
        self.lambda = false;
        self.vars.pop();
        let value = match ty {
            Ty::Int if !value.contains(&name) => format!("({value} + {name}) % 1000"),
            _ if !value.contains(&name) => return None,
            _ => value,
        };
        Some(format!("{array}.map(({name}) => {value})"))
    }

    /// `fixed`: the value of a top-level `let`, which reads no name.
    fn literal(&mut self, ty: Ty, fixed: bool) -> String {
        let part = |w: &mut Self, ty| match ty {
            Ty::Int if fixed => format!("{}", w.rng.range(0, 999)),
            Ty::Text if fixed => format!("\"{}\"", w.rng.pick(&KEYS)),
            _ if fixed => w.literal(ty, true),
            _ => w.value(ty),
        };
        let count = self.rng.range(1, 3);
        match ty {
            Ty::Int if fixed => part(self, ty),
            Ty::Int => {
                let (a, b) = (self.operand(), self.operand());
                format!("({a} - {b}) % 1000")
            }
            Ty::Text => format!("\"{}\"", self.rng.pick(&KEYS)),
            Ty::Ints | Ty::Records(_) => {
                let ty = match ty {
                    Ty::Records(n) => Ty::Record(n),
                    _ => Ty::Int,
                };
                let parts: Vec<_> = (0..count).map(|_| part(self, ty)).collect();
                format!("[{}]", parts.join(", "))
            }
            Ty::Map => {
                let entries: Vec<_> = (KEYS.iter().take(count))
                    .map(|key| format!("[\"{key}\", {}]", part(self, Ty::Int)))
                    .collect();
                format!("Map([{}])", entries.join(", "))
            }
            Ty::Set => {
                let parts: Vec<_> = (0..count).map(|_| part(self, Ty::Int)).collect();
                format!("Set([{}])", parts.join(", "))
            }
            Ty::Record(n) => {
                let fields: Vec<_> = (self.records[n].clone().into_iter())
                    .map(|(name, ty)| format!("{name}: {}", part(self, ty)))
                    .collect();
                format!("{{ {} }}", fields.join(", "))
            }
            Ty::Enum(n) => format!("e{n}({})", part(self, Ty::Int)),
        }
    }

    fn text(&mut self) -> String {
        if self.rng.chance(30)
            && let Some(place) = self.place(Ty::Text)
        {
            return place;
        }
        if self.rng.chance(40) {
            return format!("\"{}\"", self.rng.pick(&KEYS));
        }
        // One text at most in a text, so a loop makes it longer by a fixed part only.
        let before = match self.place(Ty::Text) {
            Some(place) if self.rng.chance(50) => format!("${{{place}}}-"),
            _ => "n".into(),
        };
        let number = self.operand();
        format!("`{before}${{{number}}}`")
    }

    /// One operand, in -999 to 999.
    fn operand(&mut self) -> String {
        let choice = self.rng.range(0, 9);
        let array = |w: &mut Self| w.place(Ty::Ints);
        let found = match choice {
            0..=3 => self.place(Ty::Int),
            4 | 5 => array(self).map(|place| {
                let at = self.index(&place);
                format!("{place}[{at}]")
            }),
            6 => array(self).map(|place| format!("{place}.length % 1000")),
            7 => self.place(Ty::Map).map(|place| {
                let key = *self.rng.pick(&KEYS);
                format!("({place}.get(\"{key}\") ?? {})", self.rng.range(0, 9))
            }),
            _ => None,
        };
        found.unwrap_or_else(|| self.rng.range(0, 999).to_string())
    }

    fn int(&mut self) -> String {
        if self.rng.chance(35) {
            return self.operand();
        }
        let mut text = self.operand();
        for _ in 0..self.rng.range(1, 3) {
            let sign = *self.rng.pick(&["+", "-", "*"]);
            text = format!("{text} {sign} {}", self.operand());
        }
        format!("({text}) % 1000")
    }

    /// A condition that no compiler decides: it reads a part of a value.
    fn test(&mut self) -> Option<String> {
        let sign = *self.rng.pick(&["<", "<=", ">", "==", "!="]);
        let record = Ty::Record(self.rng.range(0, self.records.len() - 1));
        let ty = *self.rng.pick(&[Ty::Ints, Ty::Text, record]);
        match self.rng.range(0, 3) {
            0 if let Some(set) = self.place(Ty::Set) => Some(format!("{set}.has({})", self.int())),
            1 if let Some(map) = self.place(Ty::Map) => {
                Some(format!("{map}.has(\"{}\")", self.rng.pick(&KEYS)))
            }
            2 if let (Some(a), Some(b)) = (self.place(ty), self.place(ty))
                && a != b =>
            {
                Some(format!("{a} == {b}"))
            }
            _ => {
                let place = self.place(Ty::Ints)?;
                let at = self.index(&place);
                Some(format!("{place}[{at}] {sign} {}", self.int()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_mix_gives_the_published_numbers() {
        let mut rng = Rng(1234567);
        assert_eq!(rng.next(), 6457827717110365317);
        assert_eq!(rng.next(), 3203168211198807973);
    }

    #[test]
    fn a_loop_over_elements_has_no_call_that_makes_an_array_longer() {
        // Each turn would add turns to the loops around it: the work grows with a power of the length.
        let mut writer = Writer::new(Rng(0));
        writer.functions.push(Function {
            name: "f0".into(),
            params: Vec::new(),
            result: None,
            state: false,
            grows: true,
            over: false,
            cost: 1,
        });
        assert!(writer.allowed(0));
        writer.over_elements = true;
        assert!(!writer.allowed(0));
    }

    #[test]
    fn a_program_with_nested_loops_over_long_arrays_is_written_again() {
        // This seed gave a module that prints 689 MB.
        assert!(!program(5004613).contains("for (const x8 of v7)"));
    }

    #[test]
    fn a_seed_gives_one_program_of_the_right_length() {
        for seed in (0..100).chain([u64::MAX]) {
            let text = program(seed);
            assert_eq!(text, program(seed));
            assert!((50..=300).contains(&text.lines().count()), "seed {seed}");
        }
    }
}
