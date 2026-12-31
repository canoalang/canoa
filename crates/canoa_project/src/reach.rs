//! What each program of a project with backends holds (proposal B-06, section 4.3). The programs share
//! the modules and no declaration for its own sake: a backend holds what its `main` and its server
//! functions reach, and the callers hold nothing that only a backend reaches.
//!
//! The graph has one node for each item at the top of a module. A word counts as a use of a
//! declaration unless the syntax says that it is another name, so a form that this file does not know
//! keeps a declaration and never loses one.
//!
//! A condition such as `#if (server)` makes a module another text in another program, so each program
//! has its own graph. The place in the source says which nodes of two graphs are one declaration.

use std::collections::{BTreeMap, HashMap, HashSet};

use canoa_base::Span;
use canoa_syntax::{NodeId, Parse, SyntaxKind as K};

use crate::inline::{Tree, binding};
use crate::place::children;

/// One module, after `prepare`.
pub(crate) struct Input<'a> {
    pub path: &'a str,
    pub text: &'a str,
    /// `None` for a module with an error: it stays whole, with everything that its words name.
    pub tree: Option<&'a Parse>,
    /// The start of `fn`, the body and the backend of each server function.
    pub functions: Vec<(u32, Span, usize)>,
    /// A module of the root package. Only its own exports can have a user outside of Canoa.
    pub own: bool,
}

/// A program: the callers, or a backend by its place in `canoa.json`.
pub(crate) type Program = Option<usize>;

pub(crate) struct Setup<'a> {
    /// The module that an import names: its place in `modules`.
    pub resolve: &'a dyn Fn(&str, &str) -> Option<usize>,
    /// The entry module of the callers and of each backend.
    pub main: Option<usize>,
    pub mains: Vec<Option<usize>>,
    /// The transport module of each backend.
    pub transports: Vec<Option<usize>>,
}

/// What leaves one module for a program.
#[derive(Default)]
pub(crate) struct Cut {
    pub spans: Vec<Span>,
    /// The start of `fn` of each server function that the program does not call.
    pub functions: HashSet<u32>,
    /// The start of `fn` of each server function of the program that only the transport calls.
    pub uncalled: HashSet<u32>,
    /// The names that code of another program uses.
    pub used: HashSet<Box<str>>,
}

/// A `let` that two programs use, each for itself.
pub(crate) struct Shared {
    pub module: usize,
    pub span: Span,
    pub name: String,
    /// A user in each of two programs.
    pub users: [(String, Program); 2],
}

struct Node<'a> {
    module: usize,
    kind: K,
    span: Span,
    names: Vec<&'a str>,
    public: bool,
    /// The node holds native text.
    native: bool,
    /// The names that the node uses, and those of its body when it is a server function.
    words: Vec<Word<'a>>,
    body_words: Vec<Word<'a>>,
    /// The same as nodes.
    refs: Vec<usize>,
    body: Vec<usize>,
    /// What a call of a server function in another program needs.
    call: Vec<usize>,
    home: Program,
}

/// A name, and the member of it that stands after a `.`.
type Word<'a> = (&'a str, Option<&'a str>);

struct Import<'a> {
    local: &'a str,
    /// `None` for `* as name`.
    name: Option<&'a str>,
    from: Option<usize>,
    decl: NodeId,
    spec: Span,
}

#[derive(Default)]
struct Module<'a> {
    nodes: HashMap<&'a str, Vec<usize>>,
    imports: Vec<Import<'a>>,
    /// `export { name } from "..."`.
    exports: Vec<Import<'a>>,
}

struct Graph<'a> {
    program: Program,
    setup: &'a Setup<'a>,
    inputs: Vec<Input<'a>>,
    nodes: Vec<Node<'a>>,
    modules: Vec<Module<'a>>,
}

/// A declaration in every program: its module, and where it starts.
type Key = (usize, u32);

impl<'a> Graph<'a> {
    fn new(program: Program, setup: &'a Setup<'a>, inputs: Vec<Input<'a>>) -> Self {
        let mut graph = Graph {
            program,
            setup,
            inputs,
            nodes: Vec::new(),
            modules: Vec::new(),
        };
        for index in 0..graph.inputs.len() {
            graph.read(index);
        }
        graph.link();
        graph
    }

    fn key(&self, node: usize) -> Key {
        (self.nodes[node].module, self.nodes[node].span.start)
    }

    fn read(&mut self, index: usize) {
        let input = &self.inputs[index];
        let mut module = Module::default();
        let Some(parse) = input.tree else {
            self.nodes.push(Node {
                words: (input.text.split(|c: char| !c.is_alphanumeric() && c != '_'))
                    .map(|word| (word, None))
                    .collect(),
                ..self.node(index, K::ErrorNode, Span::new(0, 0))
            });
            self.modules.push(module);
            return;
        };
        let tree = Tree {
            text: input.text,
            parse,
        };
        let mut items = Vec::new();
        let mut pending = vec![parse.tree.root()];
        while let Some(id) = pending.pop() {
            for child in children(parse, id) {
                match tree.kind(child) {
                    K::IfDirective | K::DirectiveBody => pending.push(child),
                    kind @ (K::ImportDecl | K::ExportFromDecl) => {
                        let list = if kind == K::ImportDecl {
                            &mut module.imports
                        } else {
                            &mut module.exports
                        };
                        list.extend(self.imports(&tree, input.path, child));
                    }
                    K::FnDecl
                    | K::TypeDecl
                    | K::EnumDecl
                    | K::ExternTypeDecl
                    | K::ConstDecl
                    | K::LetDecl
                    | K::ImplDecl
                    | K::RawBlock
                    | K::TestDecl => items.push(child),
                    _ => {}
                }
            }
        }
        items.sort_by_key(|&id| tree.span(id).start);
        let mut known: HashSet<&str> = (module.imports.iter()).map(|i| i.local).collect();
        let first = self.nodes.len();
        for &id in &items {
            let kind = tree.kind(id);
            let mut node = self.node(index, kind, tree.span(id));
            node.names = match kind {
                K::FnDecl => tree.after(id, K::FnKw).into_iter().collect(),
                K::EnumDecl => tree.after(id, K::EnumKw).into_iter().collect(),
                K::ImplDecl => tree.after(id, K::ImplKw).into_iter().collect(),
                K::TypeDecl | K::ExternTypeDecl => {
                    let mut words = tree.words(id).skip_while(|word| word.1 != "type");
                    words.nth(1).map(|word| word.1).into_iter().collect()
                }
                K::ConstDecl | K::LetDecl => {
                    let pattern = children(parse, id).into_iter().find(|&id| {
                        let kind = tree.kind(id);
                        matches!(kind, K::BindPattern | K::RecordPattern | K::TuplePattern)
                    });
                    let names = pattern.map(|id| {
                        let mut names: Vec<&str> =
                            tree.bindings(id).iter().map(|b| b.name).collect();
                        if tree.kind(id) == K::BindPattern {
                            names.extend(tree.words(id).next().map(|word| word.1));
                        }
                        names
                    });
                    names.unwrap_or_default()
                }
                _ => Vec::new(),
            };
            node.public = (tree.words(id))
                .take_while(|word| !matches!(word.0, K::LBrace | K::LParen | K::Eq))
                .any(|word| word.0 == K::PublicKw);
            node.native = tree.words(id).any(|word| word.0 == K::RawText);
            known.extend(&node.names);
            self.nodes.push(node);
        }
        for (i, &id) in items.iter().enumerate() {
            let server = {
                let input = &self.inputs[index];
                let span = self.nodes[first + i].span;
                (input.functions.iter())
                    .find(|(at, ..)| span.start <= *at && *at < span.end)
                    .copied()
            };
            let node = &mut self.nodes[first + i];
            for (word, at) in words(&tree, id, &known) {
                match server {
                    Some((_, body, _)) if body.start <= at && at < body.end => {
                        node.body_words.push(word);
                    }
                    _ => node.words.push(word),
                }
            }
            node.home = server.map(|(.., home)| home);
            if !matches!(node.kind, K::ImplDecl | K::TestDecl) {
                for &name in &node.names {
                    module.nodes.entry(name).or_default().push(first + i);
                }
            }
        }
        self.modules.push(module);
    }

    fn node(&self, module: usize, kind: K, span: Span) -> Node<'a> {
        Node {
            module,
            kind,
            span,
            names: Vec::new(),
            public: false,
            native: false,
            words: Vec::new(),
            body_words: Vec::new(),
            refs: Vec::new(),
            body: Vec::new(),
            call: Vec::new(),
            home: None,
        }
    }

    fn imports(&self, tree: &Tree<'a>, path: &str, decl: NodeId) -> Vec<Import<'a>> {
        let words: Vec<_> = tree.words(decl).collect();
        let from = (words.iter().rev())
            .find(|word| word.0 == K::StringLit)
            .and_then(|word| (self.setup.resolve)(path, word.1.trim_matches('"')));
        let specs: Vec<Import> = (children(tree.parse, decl).into_iter())
            .filter(|&id| tree.kind(id) == K::ImportSpec)
            .filter_map(|id| {
                Some(Import {
                    local: tree.words(id).last()?.1,
                    name: Some(tree.words(id).next()?.1),
                    from,
                    decl,
                    spec: tree.span(id),
                })
            })
            .collect();
        let star = words.iter().position(|word| word.0 == K::Star);
        let space = star.and_then(|at| words.get(at + 2)).map(|word| Import {
            local: word.1,
            name: None,
            from,
            decl,
            spec: tree.span(decl),
        });
        specs.into_iter().chain(space).collect()
    }

    /// The nodes that `name` stands for in a module.
    fn find(&self, module: usize, (name, member): Word) -> Vec<usize> {
        let mut found = (self.modules[module].nodes.get(name).cloned()).unwrap_or_default();
        for import in (self.modules[module].imports.iter()).filter(|i| i.local == name) {
            found.extend(self.target(import, member));
        }
        found
    }

    fn target(&self, import: &Import, member: Option<&str>) -> Vec<usize> {
        let Some(from) = import.from else {
            return Vec::new();
        };
        match import.name.or(member) {
            Some(name) => self.exported(from, name, 0),
            // A name space as a value: every declaration of the module.
            None => self.modules[from]
                .nodes
                .values()
                .flatten()
                .copied()
                .collect(),
        }
    }

    fn exported(&self, module: usize, name: &str, depth: usize) -> Vec<usize> {
        let mut found = (self.modules[module].nodes.get(name).cloned()).unwrap_or_default();
        // Two modules can re-export from each other.
        if depth < 32 {
            for export in (self.modules[module].exports.iter()).filter(|e| e.local == name) {
                if let Some(from) = export.from {
                    found.extend(self.exported(from, name, depth + 1));
                }
            }
        }
        found
    }

    fn link(&mut self) {
        // A block of native text belongs to the native declarations of its module, which can name
        // what it declares, and to every declaration in a module with no native one.
        let mut raw: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut native: HashSet<usize> = HashSet::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if node.kind == K::RawBlock {
                raw.entry(node.module).or_default().push(i);
            } else if node.native {
                native.insert(node.module);
            }
        }
        for i in 0..self.nodes.len() {
            let node = &self.nodes[i];
            let module = node.module;
            let all = |words: &[Word]| -> Vec<usize> {
                let mut found: Vec<usize> =
                    words.iter().flat_map(|&w| self.find(module, w)).collect();
                found.sort_unstable();
                found.dedup();
                found
            };
            let mut refs = if node.kind == K::ErrorNode {
                // Its imports are not known, so its words can name a declaration of any module.
                let words: HashSet<&str> = node.words.iter().map(|word| word.0).collect();
                let named = |&i: &usize| self.nodes[i].names.iter().any(|n| words.contains(n));
                (0..self.nodes.len()).filter(named).collect()
            } else {
                all(&node.words)
            };
            let mut body = all(&node.body_words);
            let mut call = Vec::new();
            if node.native || !native.contains(&module) {
                refs.extend(raw.get(&module).into_iter().flatten().filter(|&&r| r != i));
            }
            if let Some(home) = node.home
                && let Some(transport) = self.setup.transports.get(home).copied().flatten()
            {
                body.extend(self.exported(transport, "expose", 0));
                body.extend(self.exported(transport, "local", 0));
                call = self.exported(transport, "invoke", 0);
            }
            let node = &mut self.nodes[i];
            (node.refs, node.body, node.call) = (refs, body, call);
        }
        // A type goes with its `impl` blocks, which stand in its module.
        for i in 0..self.nodes.len() {
            if self.nodes[i].kind != K::ImplDecl {
                continue;
            }
            for name in self.nodes[i].names.clone() {
                let types = self.modules[self.nodes[i].module].nodes.get(name).cloned();
                for ty in types.unwrap_or_default() {
                    self.nodes[ty].refs.push(i);
                }
            }
        }
    }

    /// The nodes that a node needs in the program.
    fn edges(&self, node: usize) -> impl Iterator<Item = usize> {
        let node = &self.nodes[node];
        let rest = if node.home.is_none() {
            &[][..]
        } else if node.home == self.program {
            &node.body
        } else {
            &node.call
        };
        node.refs.iter().chain(rest).copied()
    }

    fn closure(&self, roots: impl IntoIterator<Item = usize>) -> Vec<bool> {
        let mut found = vec![false; self.nodes.len()];
        let mut pending: Vec<usize> = roots.into_iter().collect();
        while let Some(node) = pending.pop() {
            if !std::mem::replace(&mut found[node], true) {
                pending.extend(self.edges(node).filter(|&next| !found[next]));
            }
        }
        found
    }

    /// The function `main` of the program.
    fn main(&self) -> Vec<usize> {
        let module = match self.program {
            Some(backend) => self.setup.mains[backend],
            None => self.setup.main,
        };
        let nodes = module.and_then(|module| self.modules[module].nodes.get("main"));
        nodes.cloned().unwrap_or_default()
    }

    /// Native code can call these in any program, and a module with an error stays whole.
    fn always(&self) -> impl Iterator<Item = usize> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].public || self.nodes[i].kind == K::ErrorNode)
    }

    /// The server functions that live in the program.
    fn bodies(&self) -> impl Iterator<Item = usize> {
        let home = |&i: &usize| self.program.is_some() && self.nodes[i].home == self.program;
        (0..self.nodes.len()).filter(home)
    }

    /// What the program reaches from its `main`, its server functions and the native code.
    fn reached(&self) -> Vec<bool> {
        let main = self.main().into_iter();
        self.closure(main.chain(self.always()).chain(self.bodies()))
    }

    /// The callers can have a host in another language that calls an `export` which no Canoa code
    /// calls. So such a declaration stays, unless it is one of a dependency, or only tests call it
    /// and the callers have a `main`. `backends` is what the backends reach.
    fn callers(&self, backends: &HashSet<Key>) -> Vec<bool> {
        let main = self.main();
        let of_backend = |i: usize| backends.contains(&self.key(i));
        let tests = (0..self.nodes.len()).filter(|&i| self.nodes[i].kind == K::TestDecl);
        let tested = self.closure(tests);
        let hosted = (0..self.nodes.len()).filter(|&i| {
            let node = &self.nodes[i];
            self.inputs[node.module].own
                && node.kind != K::TestDecl
                && !of_backend(i)
                && (main.is_empty() || !tested[i])
        });
        let known: Vec<usize> = main.iter().copied().chain(self.always()).collect();
        let mut holds = self.closure(known.into_iter().chain(hosted));
        // The rest has no known user. It stays, with its warnings, unless it needs what is gone.
        let mut gone: Vec<bool> = (0..self.nodes.len())
            .map(|i| !holds[i] && of_backend(i))
            .collect();
        let mut users: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for i in 0..self.nodes.len() {
            self.edges(i).for_each(|next| users[next].push(i));
        }
        let mut more = true;
        while std::mem::take(&mut more) {
            for i in 0..self.nodes.len() {
                let needs_gone = || self.edges(i).any(|next| gone[next]);
                let only_gone = || !users[i].is_empty() && users[i].iter().all(|&user| gone[user]);
                if !holds[i] && !gone[i] && (needs_gone() || only_gone()) {
                    gone[i] = true;
                    more = true;
                }
            }
        }
        for (holds, gone) in holds.iter_mut().zip(gone) {
            *holds = !gone;
        }
        holds
    }
}

/// The graph of the callers, and then the one of each backend.
pub(crate) struct Programs<'a>(Vec<Graph<'a>>);

impl<'a> Programs<'a> {
    /// `inputs` has the modules of the callers, and then those of each backend.
    pub fn new(setup: &'a Setup<'a>, inputs: Vec<Vec<Input<'a>>>) -> Self {
        let programs = std::iter::once(None).chain((0..setup.mains.len()).map(Some));
        let graphs = programs.zip(inputs);
        Programs(
            graphs
                .map(|(p, inputs)| Graph::new(p, setup, inputs))
                .collect(),
        )
    }

    /// What the backends reach, and the callers do not by the same way.
    fn of_backends(&self) -> HashSet<Key> {
        let callers = &self.0[0];
        // One `main` can be the start of both.
        let start: HashSet<Key> = callers.main().iter().map(|&i| callers.key(i)).collect();
        let mut found = HashSet::new();
        for graph in &self.0[1..] {
            let main = (graph.main().into_iter()).filter(|&i| !start.contains(&graph.key(i)));
            let bodies = graph
                .bodies()
                .flat_map(|i| graph.nodes[i].body.iter().copied());
            let reached = graph.closure(main.chain(bodies));
            found.extend(
                (0..reached.len())
                    .filter(|&i| reached[i])
                    .map(|i| graph.key(i)),
            );
        }
        found
    }

    /// What a backend reaches, and what nothing in any program uses in a module whose native text the
    /// backend holds. Such a declaration can say what the native text needs, such as a crate.
    fn of_backend(&self, graph: &Graph) -> Vec<bool> {
        let mut used: HashSet<Key> = HashSet::new();
        for graph in &self.0 {
            used.extend(graph.main().into_iter().map(|i| graph.key(i)));
            for (i, node) in graph.nodes.iter().enumerate() {
                let refs = node.refs.iter().chain(&node.body);
                used.extend(refs.filter(|&&next| next != i).map(|&next| graph.key(next)));
            }
        }
        let mut holds = graph.reached();
        loop {
            let held = |i: &usize| holds[*i];
            let native = (0..graph.nodes.len())
                .filter(held)
                .filter(|&i| graph.nodes[i].native);
            let native: HashSet<usize> = native.map(|i| graph.nodes[i].module).collect();
            let more = (0..graph.nodes.len()).filter(|&i| {
                let node = &graph.nodes[i];
                !holds[i]
                    && node.home.is_none()
                    && node.kind != K::TestDecl
                    && native.contains(&node.module)
                    && !used.contains(&graph.key(i))
            });
            let more: Vec<usize> = more.collect();
            if more.is_empty() {
                return holds;
            }
            for (holds, new) in holds.iter_mut().zip(graph.closure(more)) {
                *holds |= new;
            }
        }
    }

    /// What leaves each module for a program.
    pub fn cuts(&self, program: Program) -> Vec<Cut> {
        let graph = &self.0[program.map_or(0, |backend| backend + 1)];
        let holds = match program {
            Some(_) => self.of_backend(graph),
            None => graph.callers(&self.of_backends()),
        };
        let mut called = vec![false; graph.nodes.len()];
        for i in (0..graph.nodes.len()).filter(|&i| holds[i]) {
            graph.edges(i).for_each(|next| called[next] = true);
        }
        let count = graph.modules.len();
        let mut cuts: Vec<Cut> = (0..count).map(|_| Cut::default()).collect();
        let mut kept: Vec<HashSet<&str>> = vec![HashSet::new(); count];
        let mut lost = kept.clone();
        let mut here: HashMap<Key, HashSet<&str>> = HashMap::new();
        for (i, node) in graph.nodes.iter().enumerate() {
            let words = node.words.iter().map(|word| word.0);
            let body = node.body_words.iter().map(|word| word.0);
            here.insert(graph.key(i), words.clone().chain(body.clone()).collect());
            let list = if holds[i] { &mut kept } else { &mut lost };
            list[node.module].extend(words);
            let list = if holds[i] && node.home == program {
                &mut kept
            } else {
                &mut lost
            };
            list[node.module].extend(body);
            let cut = &mut cuts[node.module];
            let inside = |at: &u32| node.span.start <= *at && *at < node.span.end;
            let functions = &graph.inputs[node.module].functions;
            let starts = functions.iter().map(|(at, ..)| *at).filter(inside);
            if !holds[i] {
                cut.spans.push(node.span);
                cut.functions.extend(starts);
            } else if !called[i] && !node.public {
                cut.uncalled.extend(starts);
            }
        }
        // The code under a condition of another program.
        for other in self.0.iter().filter(|other| other.program != program) {
            for (i, node) in other.nodes.iter().enumerate() {
                let here = here.get(&other.key(i));
                let words = node.words.iter().chain(&node.body_words).map(|word| word.0);
                lost[node.module]
                    .extend(words.filter(|word| here.is_none_or(|here| !here.contains(word))));
            }
        }
        for (index, module) in graph.modules.iter().enumerate() {
            let (kept, lost, cut) = (&kept[index], &lost[index], &mut cuts[index]);
            cut.used = lost.iter().map(|&name| name.into()).collect();
            let gone = |import: &Import| {
                let target = graph.target(import, None);
                import.name.is_some() && !target.is_empty() && target.iter().all(|&i| !holds[i])
            };
            let unused = |i: &&Import| gone(i) || lost.contains(i.local) && !kept.contains(i.local);
            let dead: Vec<&Import> = (module.imports.iter().filter(unused))
                .chain(module.exports.iter().filter(|export| gone(export)))
                .collect();
            let input = &graph.inputs[index];
            if let Some(parse) = input.tree {
                let tree = Tree {
                    text: input.text,
                    parse,
                };
                cut.spans.extend(import_spans(&tree, module, &dead));
            }
        }
        cuts
    }

    /// Each `let` at the top of a module that code of one program and other code of another program
    /// use. Code that both programs hold can use one: each program then has its own copy, as of any
    /// module.
    pub fn shared(&self) -> Vec<Shared> {
        // For each `let`: its name and its span, and each user with its programs.
        type Users<'n> = BTreeMap<Key, (&'n str, Vec<Program>)>;
        let mut lets: BTreeMap<Key, (&str, Span, Users)> = BTreeMap::new();
        for graph in &self.0 {
            let holds = match graph.program {
                None if graph.main().is_empty() => graph.callers(&self.of_backends()),
                Some(_) if graph.main().is_empty() => continue,
                _ => graph.reached(),
            };
            for (i, user) in graph.nodes.iter().enumerate() {
                if !holds[i] || user.kind == K::TestDecl {
                    continue;
                }
                let targets: HashSet<usize> = graph.edges(i).filter(|&next| next != i).collect();
                for next in targets {
                    let node = &graph.nodes[next];
                    if node.kind == K::LetDecl {
                        let name = node.names.first().copied().unwrap_or_default();
                        let entry = lets.entry(graph.key(next));
                        let (_, _, users) = entry.or_insert((name, node.span, BTreeMap::new()));
                        let name = user.names.first().copied();
                        let name = name.unwrap_or("another declaration");
                        let user = users.entry(graph.key(i)).or_insert((name, Vec::new()));
                        user.1.push(graph.program);
                    }
                }
            }
        }
        let mut shared = Vec::new();
        for ((module, _), (name, span, users)) in lets {
            let mut alone: Vec<(String, Program)> = Vec::new();
            for (user, programs) in users.into_values() {
                if let [program] = programs[..]
                    && alone.iter().all(|(_, other)| *other != program)
                {
                    alone.push((user.to_string(), program));
                }
            }
            alone.sort_by_key(|(_, program)| *program);
            let mut alone = alone.into_iter();
            if let (Some(first), Some(second)) = (alone.next(), alone.next()) {
                shared.push(Shared {
                    module,
                    span,
                    name: name.into(),
                    users: [first, second],
                });
            }
        }
        shared
    }
}

/// The spans of dead names in the imports of a module: each name with its comma, or the whole import.
fn import_spans(tree: &Tree, module: &Module, dead: &[&Import]) -> Vec<Span> {
    let mut decls: Vec<NodeId> = dead.iter().map(|import| import.decl).collect();
    decls.dedup();
    let mut spans = Vec::new();
    for decl in decls {
        let all = module.imports.iter().chain(&module.exports);
        let all: Vec<Span> = all.filter(|i| i.decl == decl).map(|i| i.spec).collect();
        let is_dead = |spec: &Span| dead.iter().any(|i| i.decl == decl && i.spec == *spec);
        if all.iter().all(is_dead) {
            spans.push(tree.span(decl));
            continue;
        }
        let words: Vec<_> = tree.words(decl).collect();
        for spec in all.iter().filter(|spec| is_dead(spec)) {
            let after = words.iter().find(|word| word.2.start >= spec.end);
            let end = after.filter(|word| word.0 == K::Comma);
            spans.push(Span::new(
                spec.start,
                end.map_or(spec.end, |word| word.2.end),
            ));
        }
    }
    spans
}

/// The words of an item that can stand for a name of `known`, with their places.
fn words<'a>(tree: &Tree<'a>, item: NodeId, known: &HashSet<&'a str>) -> Vec<(Word<'a>, u32)> {
    let bindings = tree.bindings(item);
    // Where a word is another name: a field, a variant, a parameter or the name of a declaration.
    let mut other: HashSet<u32> = HashSet::new();
    let mut own = |id: NodeId, path: &[NodeId]| {
        let mut words = tree.words(id);
        let first = words.next();
        let name = match tree.kind(id) {
            K::BindPattern => tree.words(id).find(|word| word.0 != K::Dot3),
            K::FieldPattern | K::FieldDecl | K::Variant | K::PayloadField | K::TypeParam => first,
            K::RecordField | K::Param if words.next().is_some_and(|word| word.0 == K::Colon) => {
                first
            }
            K::FnDecl => tree.words(id).skip_while(|word| word.0 != K::FnKw).nth(1),
            K::TypeDecl | K::EnumDecl | K::ExternTypeDecl if path.is_empty() => {
                let is_word = |word: &(K, &str, Span)| word.0 == K::EnumKw || word.1 == "type";
                tree.words(id).skip_while(|word| !is_word(word)).nth(1)
            }
            _ => None,
        };
        other.extend(name.map(|word| word.2.start));
    };
    own(item, &[]);
    tree.walk(&mut vec![item], &mut own);
    let all: Vec<_> = tree.words(item).collect();
    let mut found = Vec::new();
    for (i, &(kind, text, at)) in all.iter().enumerate() {
        match kind {
            K::RawText | K::AttributeText => {
                let raw = raw_words(text).filter(|word| known.contains(word));
                found.extend(raw.map(|word| ((word, None), at.start)));
            }
            K::StringLit | K::CharLit | K::TemplateText => {}
            _ => {
                let member = i > 0 && matches!(all[i - 1].0, K::Dot | K::QuestionDot);
                if member
                    || !known.contains(text)
                    || other.contains(&at.start)
                    || binding(&bindings, text, at).is_some()
                {
                    continue;
                }
                let dot = all.get(i + 1).is_some_and(|next| next.0 == K::Dot);
                let next = dot.then(|| all.get(i + 2)).flatten().map(|word| word.1);
                found.push(((text, next), at.start));
            }
        }
    }
    found
}

/// The words of native text that can name something of the module: no member, no path and no string
/// of one word.
fn raw_words(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = 0;
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(move |word| {
            let start = rest;
            let end = start + word.len();
            rest = end + text[end..].chars().next().map_or(0, char::len_utf8);
            let before = &text[..start];
            let member = before.ends_with('.') && !before.ends_with("..");
            let quote = before
                .chars()
                .next_back()
                .filter(|c| matches!(c, '"' | '\'' | '`'));
            let string = quote.is_some() && text[end..].chars().next() == quote;
            !word.is_empty() && !member && !before.ends_with("::") && !string
        })
}

#[cfg(test)]
mod tests {
    use canoa_syntax::parse;

    use super::*;

    #[test]
    fn native_text_names_few_things() {
        let text = "a.b ...c \"d\" e::f g(\"h i\") `j`";
        let words: Vec<_> = raw_words(text).collect();
        assert_eq!(words, ["a", "c", "e", "g", "h", "i"]);
    }

    /// The words that a program keeps of each module. A server function is `fn on0_name`: it lives on
    /// the backend 0. The callers start in the module 0, and the backend 0 in the module 1.
    fn kept(texts: &[&str], program: Program) -> (Vec<String>, Vec<(String, Program, Program)>) {
        let trees: Vec<Parse> = texts.iter().map(|text| parse(text)).collect();
        let input = || {
            let modules = (texts.iter().zip(&trees)).map(|(text, tree)| {
                assert!(!tree.has_errors(), "{:?}", tree.errors);
                let functions = text.match_indices("fn on").map(|(at, word)| {
                    let home = text[at + word.len()..].chars().next().unwrap();
                    let open = at + text[at..].find('{').unwrap();
                    let close = at + text[at..].find("\n}").unwrap() + 2;
                    let body = Span::new(open as u32, close as u32);
                    (at as u32, body, home.to_digit(10).unwrap() as usize)
                });
                Input {
                    path: "",
                    text,
                    tree: Some(tree),
                    functions: functions.collect(),
                    own: true,
                }
            });
            modules.collect()
        };
        let setup = Setup {
            resolve: &|_, spec| spec.strip_prefix("./")?.parse().ok(),
            main: Some(0),
            mains: vec![Some(1), Some(2)],
            transports: vec![None, None],
        };
        let graph = Programs::new(&setup, vec![input(), input(), input()]);
        let texts = texts.iter().zip(graph.cuts(program)).map(|(text, cut)| {
            let mut out = text.as_bytes().to_vec();
            for span in cut.spans {
                crate::place::blank(&mut out, span);
            }
            let out = String::from_utf8(out).unwrap();
            assert!(!parse(&out).has_errors(), "{out}");
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        });
        let shared = graph.shared().into_iter().map(|s| {
            let [(_, a), (_, b)] = s.users;
            (s.name, a, b)
        });
        (texts.collect(), shared.collect())
    }

    #[test]
    fn a_program_holds_what_it_reaches() {
        let page = "import { theme } from \"./3\"\nimport { on0_load } from \"./4\"\nexport async fn main() { theme(await on0_load()) }\n";
        let api = "import { limit } from \"./3\"\nexport fn main() { print(limit) }\n";
        let other = "export fn main() {}\n";
        let shared = "export const limit = 1\nexport const color = 2\nexport fn theme(x: Row) { print(color) }\nexport type Row = { limit: int }\n";
        let data = "import * as db from \"./5\"\nimport { Row } from \"./3\"\nexport async fn on0_load(): Row {\nreturn db.read()\n}\ntest \"rows\" { on0_load() }\n";
        let db = "const key = 1\nexport fn read(): int { return key }\nexport fn write() {}\nexport fn reset() { print(key) }\ntest \"reset\" { reset() }\n";
        let texts = [page, api, other, shared, data, db];
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");

        let (callers, _) = kept(&texts, None);
        assert_eq!(callers[0], words(page));
        assert_eq!(callers[1], "");
        // `limit` is a field of `Row` too, and that is another name.
        assert_eq!(
            callers[3],
            words(shared).replace("export const limit = 1 ", "")
        );
        // The body of `on0_load` leaves later, in `place`.
        assert!(!callers[4].contains("import * as db"), "{}", callers[4]);
        // `write` can have a user in another language. Only a test uses `reset`.
        assert_eq!(callers[5], "export fn write() {}");

        let (backend, _) = kept(&texts, Some(0));
        assert_eq!(backend[0], "");
        assert_eq!(backend[1], words(api));
        assert_eq!(
            backend[3],
            "export const limit = 1 export type Row = { limit: int }"
        );
        assert!(backend[4].contains("import * as db") && !backend[4].contains("test"));
        assert_eq!(
            backend[5],
            "const key = 1 export fn read(): int { return key }"
        );
        assert_eq!(kept(&texts, Some(1)).0.concat(), other.trim());
    }

    #[test]
    fn native_text_goes_with_its_declarations() {
        let page = "import { show } from \"./3\"\nimport { on0_load } from \"./4\"\nexport async fn main() { show()\nawait on0_load() }\n";
        let api = "export fn main() {}\n";
        let mixed = "ts`const a = 1;`\nexport fn show() {}\n";
        let native = "ts`const b = 1;`\nextern fn read(): int { ts`b` }\nexport async fn on0_load(): int {\nreturn read()\n}\n";
        let texts = [page, api, api, mixed, native];
        let (callers, _) = kept(&texts, None);
        assert!(callers[3].contains("const a"), "{}", callers[3]);
        assert!(!callers[4].contains("const b") && !callers[4].contains("extern"));
        let (backend, _) = kept(&texts, Some(0));
        assert_eq!(backend[3], "");
        assert!(backend[4].contains("const b") && backend[4].contains("extern"));
    }

    #[test]
    fn native_text_keeps_what_nothing_uses() {
        // A module can name in a function that nothing calls what its native text needs.
        let native = "rust`use hyper::Request;`\nexport extern fn read(): int { rust`1` }\nexport fn crates() { print(1) }\nexport fn draw() { print(2) }\nexport fn check() { print(3) }\ntest \"check\" { check() }\n";
        let page = "import { draw } from \"./3\"\nexport fn main() { draw() }\n";
        let api = "import { read } from \"./3\"\nexport fn main() { read() }\n";
        let backend = kept(&[page, api, page, native], Some(0)).0;
        for word in ["use hyper", "read", "crates"] {
            assert!(backend[3].contains(word), "{word} in {}", backend[3]);
        }
        // The page uses `draw`, and a test uses `check`.
        for word in ["draw", "check"] {
            assert!(!backend[3].contains(word), "{word} in {}", backend[3]);
        }
        let idle = "export fn main() {}\n";
        assert_eq!(kept(&[page, idle, page, native], Some(0)).0[3], "");
    }

    #[test]
    fn a_pattern_declares_its_names_and_no_other() {
        let api = "const { a, b } = pair\nconst pair = { a: 1, b: 2 }\nexport fn main() { print(a) }\nexport fn idle() { print(1) }\n";
        let page = "export fn main() {}\n";
        assert!(!kept(&[page, api, page], Some(0)).0[1].contains("idle"));
        let api = api.replace("print(a)", "print(1)");
        let backend = kept(&[page, &api, page], Some(0)).0;
        assert_eq!(backend[1], "export fn main() { print(1) }");
    }

    #[test]
    fn a_module_with_an_error_keeps_what_it_names() {
        let text = "export fn theme() { print(color) }\nconst color = 1\nexport const other = 2\n";
        let tree = parse(text);
        let input = |text, tree| Input {
            path: "",
            text,
            tree,
            functions: Vec::new(),
            own: true,
        };
        let setup = Setup {
            resolve: &|_, _| None,
            main: None,
            mains: vec![None],
            transports: vec![None],
        };
        let modules = || vec![input("theme(", None), input(text, Some(&tree))];
        let cuts = Programs::new(&setup, vec![modules(), modules()]).cuts(Some(0));
        let gone: Vec<&str> = (cuts[1].spans.iter())
            .map(|span| &text[span.start as usize..span.end as usize])
            .collect();
        assert_eq!(gone, ["export const other = 2"]);
    }

    #[test]
    fn a_public_declaration_stays_in_every_program() {
        let page = "public fn show(): int { return a }\nconst a = 1\nexport fn main() {}\n";
        let api = "export fn main() {}\n";
        for program in [None, Some(0)] {
            let words = page.split_whitespace().collect::<Vec<_>>().join(" ");
            let expected = match program {
                None => words,
                _ => words.replace(" export fn main() {}", ""),
            };
            assert_eq!(kept(&[page, api, api], program).0[0], expected);
        }
    }

    #[test]
    fn no_two_programs_use_one_let() {
        let api = "export fn main() {}\n";
        let shared = |page: &str| kept(&[page, api, api], None).1;
        // The page and a server function.
        assert_eq!(
            shared(
                "let n = 0\nexport async fn on0_add(): int {\nn += 1\nreturn n\n}\nexport async fn main() { print(n)\nawait on0_add() }\n"
            ),
            [("n".to_string(), None, Some(0))]
        );
        // Two backends.
        assert_eq!(
            shared(
                "let n = 0\nasync fn on0_add(): int {\nreturn n\n}\nasync fn on1_add(): int {\nreturn n\n}\nexport async fn main() { await on0_add()\nawait on1_add() }\n"
            ),
            [("n".to_string(), Some(0), Some(1))]
        );
        // A function that both programs hold has its own state in each. A local name is another one.
        for page in [
            "let n = 0\nfn next(): int { n += 1\nreturn n }\nasync fn on0_add(): int {\nreturn next()\n}\nexport async fn main() { print(next())\nawait on0_add() }\n",
            "let n = 0\nasync fn on0_add(): int {\nreturn n\n}\nexport async fn main() { const n = 1\nprint(n)\nawait on0_add() }\n",
        ] {
            assert_eq!(shared(page), [], "{page}");
        }
    }
}
