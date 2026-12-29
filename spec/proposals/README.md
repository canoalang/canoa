# Proposals

Design notes for work after 0.1. Each one answers a card of the backlog in [TASKS.md](../../docs/implementation/TASKS.md).

**A proposal changes no decision.** It authorizes no implementation, no public name and no change of the scope of 0.1. The decisions in [decisions/](../decisions/README.md) hold until the owner adopts a proposal. An adopted part becomes a change of a decision, with its own ID, and the proposal stays here as a record.

| Proposal | Status | In one line |
| --- | --- | --- |
| [B-01](B-01-value-and-interop.md) | proposal, not scheduled | Imported foreign types in signatures, immutable records and interfaces, in the order of ROAD: build the first two, and build the third in two steps behind evidence of need. |
| [B-02](B-02-concurrency-and-std.md) | proposal, not scheduled | Cancellation as a request that a task sees at its next `await`, then race, timeouts and channels; workers after them. The `std` modules in three groups, with regular expressions last. |
| [B-03](B-03-api-contracts-and-nuclo.md) | proposal, not scheduled | A typed endpoint is a library helper that already runs on 0.1. Two small language changes help Nuclo. The binary codec stays an experiment. |
| [B-04](B-04-playground-and-wasm.md) | proposal, not scheduled | Go for a playground that runs in the browser alone. Defer a Wasm output target. |
| [B-05](B-05-packages-and-performance-tools.md) | proposal, not scheduled | Defer a registry, a solver and a lockfile of our own: npm already carries a Canoa package. Go for a report of measured allocations, separate from the list of copies. |
| [B-06](B-06-server-functions.md) | proposal, with a first implementation (section 14) | A `server fn` lives on a backend that `canoa.json` names, and every caller calls it as an ordinary async function. The language only moves the body and replaces the call; a library such as Remo makes the endpoint. It reverses one rejection of B-03. |

## How to read a sample

A comment before each Canoa block says what the block is. The comment is for a reviewer and for a script.

| Mark | Meaning |
| --- | --- |
| `sample: today` | A complete module of 0.1. It passes `canoa check` with no error. |
| `sample: today run` | The same, and the next `text` block is its standard output on four targets. With `ts` after it, on TypeScript only. |
| `sample: today package` | A module of 0.1 that imports another package. The project beside it is described in the text. |
| `sample: today file <name>` | A module that the next `today` sample imports. |
| `sample: today error <code>` | A module of 0.1 that gives exactly this error. |
| `sample: proposed` | Proposed syntax or names. Its fence is `canoa-proposed`, because the compiler of 0.1 rejects it. The spelling is a sketch for review. |

The samples of 0.1 were checked on 2026-12-22 with a local build of `canoa 0.1.0` on Linux x64, with the repository at `e4b21d7`. Their programs ran on Node.js, Rust, Swift and Kotlin (JVM).

## Rules for a proposal

1. The recommendation comes first.
2. A number is a measurement of the repository and names its source. Everything else is written as "to measure".
3. A new diagnostic has a name and no number. The table of [diagnostics.md](../language/diagnostics.md) gives the number when the feature is built.
4. A feature of the language or of `std` lands on the four targets, with its conformance cases, in one change (ROAD, rule 1; G8).
5. The prerequisites of a card hold for its implementation. At `e4b21d7` the prerequisite of B-01, B-02, B-04 and B-05 (M6-07) and the one of B-03 (CRM-05) are not recorded as integrated, so nothing here can start. B-06 needs B-03.
