//! The least fixpoint of the facts of the build unit, one component of the call graph at a time
//! (`language/values-and-ownership.md`, section 7.4).
use canoa_base::{FileId, FxHashMap, IdVec, Span};

use super::{Facts, FnFacts, ParamFacts, StateSet, Stored, Witness};
use crate::{Atom, DefId, FnKey, FnLocalFacts, Gate, GateId, LocalFacts, ParamLocal};

/// A set of top-level bindings, as bits over the bindings that some body names.
#[derive(Clone, Default, PartialEq)]
struct Bits(Vec<u64>);

impl Bits {
    fn set(&mut self, bit: u32) {
        let word = bit as usize / 64;
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1 << (bit % 64);
    }
    fn join(&mut self, other: &Bits) {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        for (word, more) in self.0.iter_mut().zip(&other.0) {
            *word |= more;
        }
    }
    fn names(&self, names: &[DefId]) -> StateSet {
        let mut found: Vec<DefId> = Vec::new();
        for (word, bits) in self.0.iter().enumerate() {
            let mut bits = *bits;
            while bits != 0 {
                found.push(names[word * 64 + bits.trailing_zeros() as usize]);
                bits &= bits - 1;
            }
        }
        found.sort_unstable();
        StateSet::Some(found.into())
    }
}

/// The numbers of the bindings in the sets.
#[derive(Default)]
struct Names {
    index: FxHashMap<DefId, u32>,
    all: Vec<DefId>,
}

impl Names {
    fn bit(&mut self, def: DefId) -> u32 {
        *self.index.entry(def).or_insert_with(|| {
            self.all.push(def);
            self.all.len() as u32 - 1
        })
    }
    fn bits(&mut self, defs: impl IntoIterator<Item = DefId>) -> Bits {
        let mut out = Bits::default();
        for def in defs {
            out.set(self.bit(def));
        }
        out
    }
}

/// What a component adds to its callers.
#[derive(Clone, Default)]
struct Effects {
    reads: Bits,
    writes: Bits,
    const_reads: Bits,
    spawns: bool,
    unknown: bool,
}

impl Effects {
    fn join(&mut self, other: &Effects) {
        self.reads.join(&other.reads);
        self.writes.join(&other.writes);
        self.const_reads.join(&other.const_reads);
        self.spawns |= other.spawns;
        self.unknown |= other.unknown;
    }
}

/// The value of each gate of one body. A gate names only gates before it, so one pass gives every value.
fn values(body: &FnLocalFacts, atom: impl Fn(Atom) -> bool) -> IdVec<GateId, bool> {
    let mut values: IdVec<GateId, bool> = IdVec::new();
    for (_, gate) in body.gates.iter() {
        values.push(match gate {
            Gate::False => false,
            Gate::True => true,
            Gate::Atom(found) => atom(*found),
            Gate::All(parts) => parts.iter().all(|part| values[*part]),
            Gate::Any(parts) => parts.iter().any(|part| values[*part]),
        });
    }
    values
}

/// The bodies of the call graph by component, callees first; the members of a component in source order.
pub(super) fn components(bodies: &[&FnLocalFacts]) -> Vec<Vec<usize>> {
    let index: FxHashMap<FnKey, usize> = bodies
        .iter()
        .enumerate()
        .map(|(at, body)| (body.key, at))
        .collect();
    let calls: Vec<Vec<usize>> = bodies
        .iter()
        .map(|body| {
            body.calls
                .iter()
                .filter_map(|(callee, _)| index.get(callee).copied())
                .collect()
        })
        .collect();
    let mut out = Vec::new();
    let mut order = vec![0usize; bodies.len()];
    let mut low = vec![0usize; bodies.len()];
    let mut open = vec![false; bodies.len()];
    let (mut next, mut stack) = (0, Vec::new());
    for root in 0..bodies.len() {
        if order[root] != 0 {
            continue;
        }
        let mut path = vec![(root, 0)];
        while let Some((at, edge)) = path.pop() {
            if edge == 0 {
                next += 1;
                order[at] = next;
                low[at] = next;
                open[at] = true;
                stack.push(at);
            } else {
                low[at] = low[at].min(low[calls[at][edge - 1]]);
            }
            let mut edge = edge;
            let mut child = None;
            while let Some(&callee) = calls[at].get(edge) {
                edge += 1;
                if order[callee] == 0 {
                    child = Some(callee);
                    break;
                }
                if open[callee] {
                    low[at] = low[at].min(order[callee]);
                }
            }
            if let Some(callee) = child {
                path.push((at, edge));
                path.push((callee, 0));
                continue;
            }
            if low[at] == order[at] {
                let start = stack
                    .iter()
                    .rposition(|&found| found == at)
                    .expect("an open body");
                let mut component: Vec<usize> = stack.drain(start..).collect();
                for &closed in &component {
                    open[closed] = false;
                }
                component.sort_unstable();
                out.push(component);
            }
        }
    }
    out
}

/// Whether a component is one body that does not call itself (MOD7).
pub(super) fn recursive(component: &[usize], bodies: &[&FnLocalFacts]) -> bool {
    component.len() > 1
        || bodies[component[0]]
            .calls
            .iter()
            .any(|(callee, _)| *callee == bodies[component[0]].key)
}

pub(super) fn solve(files: &[(FileId, &LocalFacts)], facts: &mut Facts) {
    let bodies: Vec<&FnLocalFacts> = files.iter().flat_map(|(_, local)| &local.fns).collect();
    let known: FxHashMap<FnKey, usize> = bodies
        .iter()
        .enumerate()
        .map(|(at, body)| (body.key, at))
        .collect();
    let mut names = Names::default();
    let mut effects = vec![Effects::default(); bodies.len()];
    for component in components(&bodies) {
        let recursive = recursive(&component, &bodies);
        let solved = atoms(&component, &bodies, recursive, facts);
        let mut total = Effects::default();
        for (&at, gates) in component.iter().zip(&solved) {
            let body = bodies[at];
            if body.conservative {
                continue;
            }
            total
                .reads
                .join(&names.bits(body.reads.iter().map(|read| read.0)));
            total
                .writes
                .join(&names.bits(body.writes.iter().map(|write| write.0)));
            let lazy = body.const_reads.iter().copied();
            total
                .const_reads
                .join(&names.bits(lazy.filter(|def| !facts.constants.contains(def))));
            total.spawns |= body.spawns;
            // A call of an only-called parameter is in the facts of each caller, with the function it passes.
            total.unknown |= gates[body.unknown]
                || body.params.iter().any(|param| {
                    matches!(param, ParamLocal::Function { kept, called: true } if gates[*kept])
                });
            for (callee, _) in &body.calls {
                match known.get(callee) {
                    Some(found) if component.binary_search(found).is_ok() => {}
                    Some(&found) if !bodies[found].conservative => total.join(&effects[found]),
                    _ => total.unknown = true,
                }
            }
        }
        for (&at, gates) in component.iter().zip(&solved) {
            let body = bodies[at];
            effects[at] = total.clone();
            if body.conservative || body.constant {
                continue;
            }
            let params = body
                .params
                .iter()
                .map(|param| match *param {
                    ParamLocal::Data { every, some } => ParamFacts {
                        stored: if gates[every] && !body.public {
                            Stored::EveryPath
                        } else if gates[some] {
                            Stored::SomePaths
                        } else {
                            Stored::NoPath
                        },
                        only_called: false,
                    },
                    ParamLocal::Function { kept, .. } => ParamFacts {
                        stored: Stored::NoPath,
                        only_called: !gates[kept] && !body.public,
                    },
                    ParamLocal::Mut => ParamFacts {
                        stored: Stored::NoPath,
                        only_called: false,
                    },
                })
                .collect();
            let copies = body
                .copies
                .iter()
                .enumerate()
                .filter(|(_, gate)| body.public || gates[**gate])
                .fold(0, |bits, (index, _)| bits | 1 << index.min(63));
            facts.fns.insert(
                body.key,
                FnFacts {
                    params,
                    reads: total.reads.names(&names.all),
                    writes: total.writes.names(&names.all),
                    const_reads: total.const_reads.names(&names.all),
                    unknown: total.unknown,
                    spawns: total.spawns,
                    recursive,
                    copies,
                },
            );
        }
    }
    let bodies: Vec<_> = files
        .iter()
        .flat_map(|(file, local)| local.fns.iter().map(|body| (*file, body)))
        .collect();
    chains(&bodies, &known, facts);
}

/// The shortest chain of calls from each function that W1 may name to a node that writes the variable by its
/// name, or else to one that reads it (section 10.1).
fn chains(bodies: &[(FileId, &FnLocalFacts)], known: &FxHashMap<FnKey, usize>, facts: &mut Facts) {
    let mut pairs: Vec<_> = (bodies.iter())
        .flat_map(|(_, body)| body.w1_pairs.iter().copied())
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (from, state) in pairs {
        let has = |set: &StateSet| matches!(set, StateSet::Some(defs) if defs.contains(&state));
        let Some(start) = facts.fns.get(&from) else {
            continue;
        };
        let written = has(&start.writes);
        let names = |body: &FnLocalFacts| {
            let list = if written { &body.writes } else { &body.reads };
            list.iter()
                .find(|(def, _)| *def == state)
                .map(|(_, span)| *span)
        };
        let mut before: FxHashMap<usize, Option<(usize, Span)>> = FxHashMap::default();
        let mut work = std::collections::VecDeque::new();
        if let Some(&at) = known.get(&from) {
            before.insert(at, None);
            work.push_back(at);
        }
        while let Some(at) = work.pop_front() {
            let (file, body) = bodies[at];
            if let Some(span) = names(body) {
                let mut chain = vec![Witness {
                    file,
                    span,
                    callee: None,
                }];
                let mut at = at;
                while let Some((caller, span)) = before[&at] {
                    let callee = Some(bodies[at].1.key);
                    chain.push(Witness {
                        file: bodies[caller].0,
                        span,
                        callee,
                    });
                    at = caller;
                }
                chain.reverse();
                facts.chains.insert((from, state), chain);
                break;
            }
            for &(callee, span) in &body.calls {
                let Some(&next) = known.get(&callee) else {
                    continue;
                };
                let reaches = (facts.fns.get(&callee))
                    .is_some_and(|found| has(if written { &found.writes } else { &found.reads }));
                if reaches && !before.contains_key(&next) {
                    before.insert(next, Some((at, span)));
                    work.push_back(next);
                }
            }
        }
    }
}

/// The value of an atom of a body that is solved, or whose declaration fixes it.
fn solved(facts: &Facts, atom: Atom) -> bool {
    let params = |def| facts.fns.get(&FnKey::Def(def)).map(|found| &found.params);
    match atom {
        Atom::Owned(def, index) => params(def)
            .and_then(|params| params.get(index as usize))
            .is_some_and(|param| param.stored == Stored::EveryPath),
        Atom::Kept(def, index) => params(def)
            .and_then(|params| params.get(index as usize))
            .is_none_or(|param| !param.only_called),
        // The effects of every callee join the ones of the component.
        Atom::Unknown(_) => false,
        Atom::NeedsCopy(def, index) => facts
            .fns
            .get(&FnKey::Def(def))
            .is_none_or(|found| found.copies & 1 << index.min(63) != 0),
    }
}

/// The atoms that the conditions of one body give, each with its gate.
fn conditions(body: &FnLocalFacts) -> Vec<(Atom, GateId)> {
    let FnKey::Def(def) = body.key else {
        return Vec::new();
    };
    let params = body.params.iter().enumerate().filter_map(|(index, param)| {
        let index = index as u32;
        match *param {
            ParamLocal::Data { every, .. } => Some((Atom::Owned(def, index), every)),
            ParamLocal::Function { kept, .. } => Some((Atom::Kept(def, index), kept)),
            ParamLocal::Mut => None,
        }
    });
    let copies = body.copies.iter().enumerate();
    params
        .chain(copies.map(|(index, gate)| (Atom::NeedsCopy(def, index as u32), *gate)))
        .collect()
}

/// The gates of the members of a component, with the least solution of its atoms.
fn atoms(
    component: &[usize],
    bodies: &[&FnLocalFacts],
    recursive: bool,
    facts: &Facts,
) -> Vec<IdVec<GateId, bool>> {
    if !recursive {
        return vec![values(bodies[component[0]], |atom| solved(facts, atom))];
    }
    // The gates of every member get one numbering.
    let mut first = Vec::new();
    let mut count = 0;
    for &at in component {
        first.push(count);
        count += bodies[at].gates.len();
    }
    let mut inside: FxHashMap<Atom, Vec<usize>> = FxHashMap::default();
    let mut gives: FxHashMap<usize, Vec<Atom>> = FxHashMap::default();
    let mut fixed: FxHashMap<Atom, bool> = FxHashMap::default();
    for (&at, first) in component.iter().zip(&first) {
        let body = bodies[at];
        for (atom, gate) in conditions(body) {
            if body.public || body.conservative {
                fixed.insert(atom, !matches!(atom, Atom::Owned(..)));
            } else {
                inside.insert(atom, Vec::new());
                gives.entry(first + gate.0 as usize).or_default().push(atom);
            }
        }
    }
    let mut users = vec![Vec::new(); count];
    let mut pending = vec![usize::MAX; count];
    let mut held = vec![false; count];
    let mut work = Vec::new();
    for (&at, first) in component.iter().zip(&first) {
        for (id, gate) in bodies[at].gates.iter() {
            let id = first + id.0 as usize;
            let on = match gate {
                Gate::False => false,
                Gate::True => true,
                Gate::Atom(atom) => match inside.get_mut(atom) {
                    Some(readers) => {
                        readers.push(id);
                        false
                    }
                    None => fixed
                        .get(atom)
                        .copied()
                        .unwrap_or_else(|| solved(facts, *atom)),
                },
                Gate::All(parts) | Gate::Any(parts) => {
                    for part in parts {
                        users[first + part.0 as usize].push(id);
                    }
                    let all = matches!(gate, Gate::All(_));
                    pending[id] = if all { parts.len() } else { 1 };
                    all && parts.is_empty()
                }
            };
            if on {
                held[id] = true;
                work.push(id);
            }
        }
    }
    while let Some(id) = work.pop() {
        for atom in gives.remove(&id).into_iter().flatten() {
            for reader in inside.remove(&atom).into_iter().flatten() {
                held[reader] = true;
                work.push(reader);
            }
        }
        for user in std::mem::take(&mut users[id]) {
            if held[user] {
                continue;
            }
            pending[user] -= 1;
            if pending[user] == 0 {
                held[user] = true;
                work.push(user);
            }
        }
    }
    component
        .iter()
        .zip(&first)
        .map(|(&at, first)| {
            let mut values = IdVec::new();
            for &value in &held[*first..first + bodies[at].gates.len()] {
                values.push(value);
            }
            values
        })
        .collect()
}
