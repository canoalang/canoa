# State machine with a large payload

The input is the decimal size `n`, from 0 through 10,000,000. A document is `Empty`, `Editing(draft, dirty)` or `Saved(draft, revision)`; the draft holds a title and a list of lines. `Open` creates a draft of 1,000 empty lines. Then `n` events arrive: a `Save` at every 100th event and, for the others, a `Type` that replaces the line `i % 1000`. Each step replaces the document as a whole, and the draft moves from one state to the next, so its list of lines must never be copied. The digest names the state, the number of lines, their total length and the revision. The draft has a fixed size, so a copy at every step stays bounded. `step` starts with the take-over line that lab L6 chose for this machine (`const doc = input`, `values-and-ownership.md`, section 11.3), so it owns its document and the draft moves out of the payload.

The references move the draft too (TypeScript and Kotlin change the one array, Rust and Swift consume the old state).

The time and memory budgets (testing §12.3) need a run on a qualified host.
