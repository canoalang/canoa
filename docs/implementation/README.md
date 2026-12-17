# Canoa 0.1 implementation plan

Start with [the 66 task cards](TASKS.md) or request one assignment with [dispatch.py](dispatch.py). The [JSON plan](tasks.json) contains the same tasks, their dependency graph, verification commands and shared instructions. The graph describes work to be done. Source-controlled acceptance markers and progress notes preserve local evidence; the coordinator state records integrated tasks separately, and milestone gates remain independent.

**First useful result** — A new developer can initialize a project and build the generated source unchanged. The first language feature to deliver is a shared record that can be copied and updated safely on TypeScript, Rust, Swift and Kotlin. **Application proof** — Orla CRM builds from Canoa into a Nuclo frontend and Rust backend with no custom generation script.

## First four assignments

Run these in separate working directories. One coordinator owns the integration branch and assignment state.

| ID | Assign to | Return to the coordinator |
| --- | --- | --- |
| M1-01 | Conformance engineer | Reproducible baseline per host, missing evidence and actual failures |
| M1-02 | CLI engineer | Untouched starter regression for both file extensions and a spec-compatible fix or proposed transition |
| M1-03 | Diagnostics engineer | Per-code backlog linking absent tests and pages to the feature that can emit each error |
| CRM-01 | Application engineer | CRM behavior fixtures, compiler failures and an inventory of every transformation in the adapter |

Once M1-01 is integrated, run the L6, L7 and L8 labs independently. The runner and benchmark owners can prepare their changes in separate branches but must coordinate edits to the conformance crate. M2-06 starts after the three lab findings and reachable diagnostic work are integrated. The first agents need no additional product decisions to begin reproducing and documenting behavior.

## Workstreams

| Tasks | Count | Outcome and handoff |
| --- | ---: | --- |
| [M1](TASKS.md#m1) | 6 | Baseline, starter, diagnostic inventory, open decisions and CI evidence |
| [M2](TASKS.md#m2) | 18 | Four-target values, ownership, collection behavior, differential testing and performance |
| [M3](TASKS.md#m3) | 6 | Fixed-width math, text, bytes, syntax, test runner and source maps |
| [M4](TASKS.md#m4) | 7 | Packages, public APIs, project creation, LSP, local distribution and four host examples |
| [M5](TASKS.md#m5) | 11 | Platform guards, tasks, typed interop, JSON, HTTP, Vite and measured web/API contract |
| [CRM](TASKS.md#crm) | 5 | Separate application acceptance track in the sibling canoa-crm repository |
| [M6](TASKS.md#m6) | 7 | Android, Swift, Kotlin, editor integration, packaging and release evidence |
| [M7](TASKS.md#m7) | 1 | Optional TypeScript engine support in the editor if L4 succeeds |
| [Backlog](TASKS.md#backlog) | 5 | Design proposals for future capabilities, outside the 0.1 release criteria |

M3 and M4 can progress together after the M2 audit. Changes touching the same compiler layers integrate one at a time. CRM-03 and CRM-04 can proceed independently once the shared contract and their respective compiler capabilities are available. CRM is an additional product test. The formal 0.1 gate remains M6. M7 and the proposal backlog do not block it.

## Dispatch an assignment

Use Python 3 from the Canoa repository root. The helper prints text and never launches agents or runs the listed build commands. A model without Python can read the shared rules and named verification profiles in TASKS.md together with its card.

```sh
python3 docs/implementation/dispatch.py check
python3 docs/implementation/dispatch.py batch
python3 docs/implementation/dispatch.py prompt M1-01
```

Give the complete prompt output to one agent with access to the relevant repository and the Canoa specification. For CRM work, provide both repositories. For L6, also provide the original E9 examples in the parent survey. The role names in the first table are suggestions.

- **ready** lists all unassigned tasks whose prerequisites are integrated and whose work areas are free. Two ready tasks can still conflict with each other.
- **batch** chooses a mutually compatible subset in document order using the declared locks. Check actual files before assignment. A lock is a scheduling convention, with no filesystem enforcement.
- **prompt ID** prints the task, acceptance criteria, commands and inherited rules. A preview with missing dependencies, occupied locks or completed status is for planning only.
- **check** validates the graph, profile references, completion history and active assignments. It does not inspect the truth of evidence strings.

Keep state in a separate, coordinator-owned JSON file outside the repository. Start with the following empty state.

```json
{
  "done": {},
  "active": {}
}
```

For example, during the first batch the file can look like this.

```json
{
  "done": {},
  "active": {
    "M1-01": "Conformance engineer",
    "M1-02": "CLI engineer",
    "M1-03": "Diagnostics engineer",
    "CRM-01": "Application engineer"
  }
}
```

After review, move an ID from active to done with a nonempty evidence string containing the integrated revision and report location. Remove a blocked assignment from active when the worker releases its files. Keep its blocker and reproduction in the handoff log. Leave it out of done. Use the same state file for every coordinator command.

```sh
python3 docs/implementation/dispatch.py check --state /tmp/canoa-state.json
python3 docs/implementation/dispatch.py ready --state /tmp/canoa-state.json
python3 docs/implementation/dispatch.py batch --state /tmp/canoa-state.json
python3 docs/implementation/dispatch.py prompt M2-06 --state /tmp/canoa-state.json
```

If a completed task regresses, remove its completion and those of every dependent task that relied on it. Revalidate the state. When the coordinator lacks independent branches, run one writer at a time and use other agents for read-only review and fixture design.

## How to split a compiler feature

Use M2-06 as the example. The feature owner first writes a tiny two-module program that imports Deal, copies it, edits one field and observes both values. Include a nested record to expose shallow copies. Write the expected output by hand. Agree on type identity, field order, copy points, diagnostics and span ownership before dividing code.

| Owner | Write area | Contract returned |
| --- | --- | --- |
| Feature lead | Case folder, tests/check, error pages | Valid program, expected output, trap or rejection cases and an integration checklist |
| Frontend agent | canoa_syntax and canoa_check | Resolved field and type identities, checked HIR and import invalidation tests |
| IR agent | canoa_ir and canoa_lower | Validated plain IR, explicit evaluation order and conservative copy semantics |
| Target agents | One canoa_emit_* crate and its runtime each | Native source, compiler output and the same observed result on the assigned target |
| Independent reviewer | Read-only review of the combined diff | First failing input or evidence for each target, oracle mode, diagnostic and relevant budget |

Use as many workers as available. The same worker may cover multiple roles. The parent keeps the core lock. Child workers implement against the agreed contract on isolated branches, with one writer per file. Only the lead updates shared manifests, fixture goldens or gate lists. Integrate the frontend and IR contract before final emitter verification. One-target output alone cannot close a shared-language task.

For larger cards, split again by behavior. For example, M2-08 can deliver typed array construction, then indexing and mutation, then iteration and tuples. Each increment includes a passing fixture and its negative cases across applicable targets. Re-run earlier cases after each integration.

## Ground rules for verification

The planning baseline is compiler revision `4efe022` and CRM revision `bc8113f`. The CRM working tree also contained a local edit to `app/server.cn`. Preserve it. Inspect the actual checkouts before execution. Never copy the CRM data directory, secrets or generated caches into fixtures.

1. Read [the authority order](../../spec/README.md#3-the-rule-of-authority), [ROAD](../../spec/decisions/ROAD-scope-and-order.md) and [the milestone checklists](../../spec/toolchain/testing.md#15-the-gate-of-each-step). The plan proposes execution order. The repository defines semantics and release gates.
2. Use the tool versions and variants in the matching workflow and testing §§7 and 14. Record versions for Rust, TypeScript, Node, Bun, Swift, Kotlin and the JDK where applicable. Follow tests/README.md for the Kotlin library path. Use an isolated target directory per checkout. Capture standard output, error and exit status independently.
3. On the baseline, the runner accepts normal mode. New modes, commands and named milestone scripts are deliverables of their respective cards. Run them after implementation. Verify that the requested mode actually ran. A message saying a gate is unimplemented is a failure of evidence.
4. A feature assignment includes its own diagnostics, negative tests, useful error pages and relevant corpus rows from testing §10. Missing tooling means unverified. Do not add xfails, auto-bless results, relax budgets or count unsupported-feature messages as other codes. For equivalence, test outputs, traps and side effects, not just generated text.
5. Use the timing methodology and host required by testing §12. Keep raw runs and reference outputs. If a lab misses its threshold, follow the written fallback or record a decision request with the counterexample. No implicit specification changes.
6. Rebuild on the integrated revision and inspect the diff for unrelated changes. Re-run all required variants before sign-off. Store reports outside product sources and link them in the handoff.

### Known conflicts and milestones

- **Starter compatibility.** The canonical templates use features outside M1. M1-02 can reproduce the issue immediately. Keep any temporary deviation explicit. M4-03 must build the original full starter without hand edits.
- **Diagnostics.** At baseline 50 of 346 required codes had marked cases and pages. The strict audit also requires executable evidence. [Fixed test 8](../../tests/diagnostics/README.md) covers later language features. M1-03 assigns the backlog, each feature closes its own rows and M6-06 repeats the full audit. Run strict checks earlier whenever possible.
- **Random tests.** The M2 generator specification includes async forms due in M5. M2-15 documents this gap. M5-04 completes the generator and repeats the affected tests. M2 remains unverified for any missing obligation.
- **Audit versus sign-off.** Completing a baseline report or gap audit means the evidence was collected and classified. It never sets a gate green. Continue independent implementation while evidence is pending. A genuine failing feature must be fixed before its dependents rely on it. Keep a separate checklist per milestone and update tests/gates/met.txt only when every applicable condition is proven.
- **Release.** Rehearse with local packages. Keep actual publication, registry changes, licensing choices and public announcements outside these assignments. Record checks requiring publication as pending until authorized execution supplies evidence.

## Handoff format

```text
Task ID and title
Result — PASS / PARTIAL / BLOCKED
Repository, base revision, tested revision and reviewer
Behavior before and after, including a minimal reproducer
Files changed and contracts other workers rely on
Commands, exit codes, hosts, target variants and observed results
Acceptance items verified and artifact paths
Unverified items, blockers and exact next action
Follow-up IDs and any shared files to release
```

The coordinator reviews this evidence before changing the state. A later model should be able to reproduce a failure without the original conversation.

## Maintaining the plan

Edit tasks.json first. Task IDs are stable. Update the dependency and lock lists when a change adds shared files. Rebuild the readable list and verify it with the following commands.

```sh
python3 docs/implementation/dispatch.py check
python3 docs/implementation/dispatch.py render > docs/implementation/TASKS.md
python3 -m unittest discover -s docs/implementation -p 'test_dispatch.py'
```
