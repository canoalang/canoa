# Reducer, immutable style

The input is the decimal size `n`, from 0 through 100,000. The same state, actions and digest as `reducer-in-place`, but each action returns a new state (`{ ...state, items: state.items.map(...) }`), so the work of one action is the length of the list. The references use the same style: spread and `map` in TypeScript, `into_iter().map().collect()` in Rust, `map` and a new struct in Swift, `copy` and `map` in Kotlin. The size is smaller than for `reducer-in-place` for that reason.

The state of 10,000 records is built at `n = 0` too; the harness subtracts it.

The time and memory budgets (testing §12.3) need a run on a qualified host.
