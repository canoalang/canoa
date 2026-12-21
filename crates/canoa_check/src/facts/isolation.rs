//! Isolation proofs are independent from parameter ownership speed forms.
use crate::{Atom, Facts, FnKey, FnLocalFacts, Gate, LocalFacts, ParamLocal};
use canoa_base::{FxHashMap, FxHashSet, Span};
#[derive(Clone, Debug)]
pub enum FreeCauseKind {
    Read(crate::DefId),
    Write(crate::DefId),
    Spawn,
    Unknown,
    FunctionParameter,
    Codecs,
    Error,
}
#[derive(Clone, Debug)]
pub struct FreeCause {
    pub span: Span,
    pub kind: FreeCauseKind,
}
#[derive(Clone, Debug)]
pub struct FreeWitness {
    pub chain: Vec<FnKey>,
    pub cause: FreeCause,
}

fn direct(body: &FnLocalFacts, facts: &Facts) -> Option<FreeCause> {
    if body.conservative {
        return Some(FreeCause {
            span: Span::default(),
            kind: FreeCauseKind::Error,
        });
    }
    let mut causes = Vec::new();
    for &(def, span) in &body.reads {
        causes.push(FreeCause {
            span,
            kind: FreeCauseKind::Read(def),
        });
    }
    for &(def, span) in &body.writes {
        causes.push(FreeCause {
            span,
            kind: FreeCauseKind::Write(def),
        });
    }
    for &def in &body.const_reads {
        if !facts.constants.contains(&def) {
            let span = body
                .calls
                .iter()
                .find(|(key, _)| *key == FnKey::Def(def))
                .map_or(Span::default(), |(_, span)| *span);
            causes.push(FreeCause {
                span,
                kind: FreeCauseKind::Read(def),
            });
        }
    }
    if body.spawns {
        causes.push(FreeCause {
            span: Span::default(),
            kind: FreeCauseKind::Spawn,
        });
    }
    if body
        .params
        .iter()
        .any(|parameter| matches!(parameter, ParamLocal::Function { .. }))
    {
        causes.push(FreeCause {
            span: Span::default(),
            kind: FreeCauseKind::FunctionParameter,
        });
    }
    if body.codecs {
        causes.push(FreeCause {
            span: Span::default(),
            kind: FreeCauseKind::Codecs,
        });
    }
    if unknown(body) {
        causes.push(FreeCause {
            span: Span::default(),
            kind: FreeCauseKind::Unknown,
        });
    }
    causes
        .into_iter()
        .min_by_key(|cause| (cause.span.start, cause.span.end))
}

/// A body that by itself may read or write a top-level `let`, spawn, or do something unknown.
fn has_effect(body: &FnLocalFacts, bodies: &FxHashMap<FnKey, &FnLocalFacts>) -> bool {
    body.conservative
        || !body.reads.is_empty()
        || !body.writes.is_empty()
        || body.spawns
        || unknown(body)
        || body
            .calls
            .iter()
            .any(|(callee, _)| !bodies.contains_key(callee))
}

/// Conservatively true ownership/callback atoms keep a false gate a proof.
fn unknown(body: &FnLocalFacts) -> bool {
    let mut gates = Vec::new();
    for (_, gate) in body.gates.iter() {
        gates.push(match gate {
            Gate::False | Gate::Atom(Atom::Unknown(_)) => false,
            Gate::True | Gate::Atom(_) => true,
            Gate::All(parts) => parts.iter().all(|part| gates[part.0 as usize]),
            Gate::Any(parts) => parts.iter().any(|part| gates[part.0 as usize]),
        });
    }
    gates.get(body.unknown.0 as usize).copied().unwrap_or(true)
}

pub(super) fn infer(files: &[(canoa_base::FileId, &LocalFacts)], facts: &mut Facts) {
    let bodies: FxHashMap<_, _> = files
        .iter()
        .flat_map(|(_, local)| local.fns.iter())
        .map(|body| (body.key, body))
        .collect();
    let mut callers: FxHashMap<FnKey, Vec<FnKey>> = FxHashMap::default();
    let mut work = std::collections::VecDeque::new();
    for (&key, body) in &bodies {
        facts.free.insert(key);
        facts.free_calls.insert(key, body.calls.clone());
        let mut cause = direct(body, facts);
        let mut possible = Vec::new();
        for (_, gate) in body.gates.iter() {
            possible.push(match gate {
                Gate::False => false,
                Gate::True | Gate::Atom(_) => true,
                Gate::All(parts) => parts.iter().all(|part| possible[part.0 as usize]),
                Gate::Any(parts) => parts.iter().any(|part| possible[part.0 as usize]),
            });
        }
        let mut dependencies: FxHashSet<_> = body.calls.iter().map(|(callee, _)| *callee).collect();
        let mut gates = vec![body.unknown];
        let mut seen = FxHashSet::default();
        while let Some(id) = gates.pop() {
            if !seen.insert(id) || !possible[id.0 as usize] {
                continue;
            }
            match &body.gates[id] {
                Gate::Atom(Atom::Unknown(callee)) => {
                    dependencies.insert(*callee);
                }
                Gate::All(parts) | Gate::Any(parts) => gates.extend(parts),
                _ => {}
            }
        }
        for callee in dependencies {
            callers.entry(callee).or_default().push(key);
            if !bodies.contains_key(&callee) {
                let span = body
                    .calls
                    .iter()
                    .find(|(key, _)| *key == callee)
                    .map_or(Span::default(), |(_, span)| *span);
                if cause.as_ref().is_none_or(|old| span.start < old.span.start) {
                    cause = Some(FreeCause {
                        span,
                        kind: FreeCauseKind::Unknown,
                    });
                }
            }
        }
        if let Some(cause) = cause {
            facts.free_causes.insert(key, cause);
            work.push_back(key);
        }
    }
    let mut effects: Vec<_> = facts
        .free_causes
        .iter()
        .filter(|(key, _)| has_effect(bodies[key], &bodies))
        .map(|(&key, _)| key)
        .collect();
    while let Some(key) = effects.pop() {
        if facts.effects.insert(key) {
            effects.extend(callers.get(&key).into_iter().flatten());
        }
    }
    while let Some(key) = work.pop_front() {
        if !facts.free.remove(&key) {
            continue;
        }
        for &caller in callers.get(&key).into_iter().flatten() {
            work.push_back(caller);
        }
    }
}

impl Facts {
    /// First source-order causal path; cycles are visited only once.
    pub fn free_witness(&self, key: FnKey) -> Option<FreeWitness> {
        enum Event {
            Enter(FnKey),
            Leave,
            Cause(FreeCause),
        }
        let mut events = vec![Event::Enter(key)];
        let mut seen = FxHashSet::default();
        let mut chain = Vec::new();
        while let Some(event) = events.pop() {
            match event {
                Event::Leave => {
                    chain.pop();
                }
                Event::Cause(cause) => return Some(FreeWitness { chain, cause }),
                Event::Enter(key) => {
                    if self.free.contains(&key) || !seen.insert(key) {
                        continue;
                    }
                    chain.push(key);
                    events.push(Event::Leave);
                    let mut next = Vec::new();
                    if let Some(cause) = self.free_causes.get(&key) {
                        next.push((cause.span, Event::Cause(cause.clone())));
                    }
                    for &(callee, span) in self.free_calls.get(&key).into_iter().flatten() {
                        next.push((span, Event::Enter(callee)));
                    }
                    next.sort_by_key(|(span, _)| (span.start, span.end));
                    events.extend(next.into_iter().rev().map(|(_, event)| event));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeclIndex, DefId, FactsMode, GateId, StateSet, Stored, solve_facts};
    use canoa_base::{FileId, IdVec};
    fn key(index: u32) -> FnKey {
        FnKey::Def(DefId {
            file: FileId(20),
            decl: DeclIndex(index),
        })
    }
    fn body(index: u32) -> FnLocalFacts {
        let mut gates = IdVec::new();
        gates.push(Gate::False);
        FnLocalFacts {
            key: key(index),
            gates,
            params: vec![ParamLocal::Data {
                every: GateId(0),
                some: GateId(0),
            }],
            reads: Vec::new(),
            writes: Vec::new(),
            const_reads: Vec::new(),
            calls: Vec::new(),
            type_flows: Vec::new(),
            w1_pairs: Vec::new(),
            unknown: GateId(0),
            spawns: false,
            codecs: false,
            copies: Vec::new(),
            public: true,
            constant: false,
            conservative: false,
        }
    }
    #[test]
    fn pure_cycles_are_free_but_source_order_state_causes_propagate() {
        let mut first = body(0);
        let mut second = body(1);
        first.calls.push((key(1), Span::new(10, 11)));
        second.calls.push((key(0), Span::new(12, 13)));
        let mut local = LocalFacts {
            fns: vec![first, second],
        };
        for mode in [FactsMode::Inferred, FactsMode::Conservative] {
            let facts = solve_facts(&[(FileId(20), &local)], mode);
            assert!(facts.free.contains(&key(0)) && facts.free.contains(&key(1)));
            let inferred = mode == FactsMode::Inferred;
            let found = facts.get(key(0));
            assert_eq!(found.params[0].stored == Stored::NoPath, inferred);
            assert_eq!(!matches!(found.reads, StateSet::All), inferred);
        }
        let state = DefId {
            file: FileId(20),
            decl: DeclIndex(9),
        };
        local.fns[1].writes.push((state, Span::new(40, 41)));
        let facts = solve_facts(&[(FileId(20), &local)], FactsMode::Inferred);
        assert!(facts.free.is_empty());
        let witness = facts.free_witness(key(0)).unwrap();
        assert_eq!(witness.chain, vec![key(0), key(1)]);
        assert!(matches!(witness.cause.kind,FreeCauseKind::Write(found) if found == state));
    }
    #[test]
    fn gates_defaults_constants_and_error_fallback_keep_the_proof_safe() {
        let mut caller = body(0);
        let missing = key(99);
        let missing_gate = caller.gates.push(Gate::Atom(Atom::Unknown(missing)));
        caller.unknown = caller.gates.push(Gate::All(vec![GateId(0), missing_gate]));
        let mut local = LocalFacts { fns: vec![caller] };
        assert!(
            solve_facts(&[(FileId(20), &local)], FactsMode::Inferred)
                .free
                .contains(&key(0))
        );
        local.fns[0].unknown = missing_gate;
        assert!(
            !solve_facts(&[(FileId(20), &local)], FactsMode::Inferred)
                .free
                .contains(&key(0))
        );
        let mut caller = body(0);
        let mut default = body(1);
        default.key = FnKey::Default(
            DefId {
                file: FileId(20),
                decl: DeclIndex(1),
            },
            0,
        );
        caller.calls.push((default.key, Span::new(10, 11)));
        default.reads.push((
            DefId {
                file: FileId(20),
                decl: DeclIndex(9),
            },
            Span::new(20, 21),
        ));
        local.fns = vec![caller, default];
        let facts = solve_facts(&[(FileId(20), &local)], FactsMode::Inferred);
        assert!(!facts.free.contains(&key(0)));
        assert_eq!(
            facts.free_witness(key(0)).unwrap().chain[1],
            local.fns[1].key
        );
        local.fns[1].reads.clear();
        local.fns[1].conservative = true;
        assert!(
            !solve_facts(&[(FileId(20), &local)], FactsMode::Inferred)
                .free
                .contains(&key(0))
        );
        let mut literal = body(2);
        literal.constant = true;
        let FnKey::Def(constant) = literal.key else {
            unreachable!()
        };
        let mut caller = body(0);
        caller.const_reads.push(constant);
        caller.calls.push((literal.key, Span::new(10, 11)));
        local.fns = vec![caller, literal];
        assert!(
            solve_facts(&[(FileId(20), &local)], FactsMode::Inferred)
                .free
                .contains(&key(0))
        );
        local.fns[1].constant = false;
        assert!(
            !solve_facts(&[(FileId(20), &local)], FactsMode::Inferred)
                .free
                .contains(&key(0))
        );
    }
}
