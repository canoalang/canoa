# L3: the Rust server

Question (ROAD, lab L3; STD4, TGT3, ERR3, C-6): is `http.serve` of the runtime part `http` within 1.2 of a
hand-written hyper handler that does the same work, on one current-thread runtime? Does a trap answer 500 with
the next request working?

Status: the lab runs with one command. Three runs on a **shared desktop** are in `results/`; in the last one each kind
is within 1.2. They are not the measure of the gate (see "What this does not show").

## What is in this folder

| Path | What it is |
| --- | --- |
| `src/bin/handler.rs` | The reference: a hand-written hyper 1 handler on `new_current_thread`, one `tokio::spawn` for each connection. It does the work of `examples/api` for `GET /`, `GET /api/todos` and `GET /api/summary`: it builds the page, the list and the summary from a list of todos on each request, with its own JSON and HTML escaping, no `serde`. |
| `src/load.rs`, `src/bin/lab.rs` | The load tool and the driver: the check, the timed runs, the trap check. |
| `trap/` | A small Canoa project (`http.serve`, Rust target) whose handler traps on `GET /trap`. `examples/api` has no request that traps, so the trap check runs here. |
| `run.sh` | Builds everything in release mode and runs the trap check and the comparison. |
| `results/run-1.txt` to `results/run-3.txt` | The complete output of the three runs, with every pair of runs. |

The Canoa side is `examples/api`, as the compiler prints it (the frozen compiler of this session, `canoa build --release` from its `build.rs`). The lab does not copy the handler of `api`:
it builds and starts that program. The load test of M5 uses this handler in the same way.

## Run it

From the repository root, with the compiler in `CANOA_BINARY` (Rust 1.98 or later, offline works when the crates are cached):

```sh
CANOA_BINARY=target/debug/canoa labs/rust-server/run.sh                 # 11 pairs of 5 s for each kind, 32 connections
CANOA_BINARY=... labs/rust-server/run.sh --seconds 1 --pairs 3          # a short try
CPUS_SERVER=2 CPUS_CLIENT=4-7 CANOA_BINARY=... labs/rust-server/run.sh  # pin the servers and the load tool with taskset
```

It builds `examples/api` (`cargo build --release`), `trap/` and the lab, runs `cargo test --release` of the lab
(one test of the load tool), then `lab trap` and `lab compare`. A full run takes about 6 minutes.

## Method

- **Kinds of request.** Three, each alone: `page` (`GET /`, 218 bytes of HTML), `list` (`GET /api/todos`, 106 bytes of JSON) and
  `summary` (`GET /api/summary`, 66 bytes of JSON). All three only read the two todos of the start state, so no run changes the work of the next.
  A request that changes the list (`POST`, `DELETE`) is not a kind of this lab: the list would grow during a run.
- **Check first.** One request of each kind goes to both servers. The status (200) and the body must be equal byte for byte, or the
  driver stops with "the answers differ". The three pairs are equal (218, 106 and 66 bytes).
- **Time.** For each kind: 11 pairs of runs, in each pair first the handler and then `api`; the first pair is dropped; a run is 5 s on
  32 keep-alive connections that are open before the clock starts. The throughput of a run is the number of answers with status 200
  divided by the seconds of the run. A request with another status or with no answer fails the run. The ratio is
  `median(handler) / median(api)` over the ten kept pairs. This is the time ratio of TEST4 for a server: above 1, `api` is slower than the handler; the gate is at most 1.2.
- **Both servers** are release builds with `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, on a current-thread runtime
  (`api` through the runtime part `http`: `build_local`, one `spawn_local` for each connection and for each request), with the same
  tokio and hyper.

Versions of both servers and of the load tool (`Cargo.lock`): tokio 1.54.2, hyper 1.13.1, hyper-util 0.1.22, http-body-util 0.1.5;
rustc and cargo 1.100.1; Linux 7.3.0-15-generic x86_64, 20 cores, 60 GB.

### The load tool

There is none installed on the machine (wrk, oha, bombardier, hey and k6 are absent), so the lab has its own (`src/load.rs`): a closed loop,
one task on a multi-thread tokio runtime for each connection, which writes a prepared `GET`, reads the answer, and writes the next one.
It has no version other than the commit of this folder. Its limits:

- It reads only a body with `Content-Length` (hyper writes both servers that way); chunked answers are an error.
- It checks the status line and counts; it does not compare the body in the timed runs (the check before does).
- A closed loop with 32 connections measures the throughput at that load, not the latency; no latency is recorded.
- It runs on the same machine as the servers and takes CPU from them. With 20 cores and one-thread servers that is fine on a quiet machine; on this desktop it was not quiet.
- No warm-up other than the dropped first pair. No peak memory (ROAD: no bound for a server).

## Result

Runs 1 and 2 on 2026-12-20, the machine busy with other work: the load average was 14 to 26 on 20 cores, and the two runs used no pinning
(the cores that `CPUS_SERVER` would pin were busy). The throughput is in requests per second.

Run 1 (`results/run-1.txt`):

| kind | handler median | `api` median | handler min-max | `api` min-max | ratio |
| --- | ---: | ---: | --- | --- | ---: |
| page | 83,673 | 78,026 | 37,795-167,442 | 45,966-130,820 | 1.072 |
| list | 68,457 | 63,648 | 34,152-104,248 | 42,468-112,824 | 1.076 |
| summary | 80,176 | 65,572 | 28,887-94,978 | 29,676-106,491 | **1.223** |

Run 2 (`results/run-2.txt`):

| kind | handler median | `api` median | handler min-max | `api` min-max | ratio |
| --- | ---: | ---: | --- | --- | ---: |
| page | 101,586 | 106,907 | 48,291-176,371 | 60,638-140,495 | 0.950 |
| list | 157,080 | 144,694 | 81,633-171,579 | 98,707-150,199 | 1.086 |
| summary | 93,379 | 79,344 | 25,941-146,495 | 14,936-144,523 | 1.177 |

Run 3 (`results/run-3.txt`), 2026-12-22, commit `3d12120`: the power profile `performance` with the governor at
`powersave` (`intel_pstate`), a load average of 8 at the start, and the pins `CPUS_SERVER=2 CPUS_CLIENT=4-9`:

| kind | handler median | `api` median | handler min-max | `api` min-max | ratio |
| --- | ---: | ---: | --- | --- | ---: |
| page | 175,946 | 147,094 | 140,113-183,651 | 134,780-161,489 | 1.196 |
| list | 158,676 | 149,540 | 42,633-176,854 | 65,645-163,189 | 1.061 |
| summary | 180,846 | 157,862 | 144,856-186,141 | 144,547-159,082 | 1.146 |

Run 4 (`results/run-4.txt`), 2026-12-26, commit `f5f036da`: the same profile, governor and pins, and no other work on the
machine (a load average of 1.4 at the start):

| kind | handler median | `api` median | handler min-max | `api` min-max | ratio |
| --- | ---: | ---: | --- | --- | ---: |
| page | 175,543 | 152,222 | 174,633-176,325 | 151,961-152,831 | 1.153 |
| list | 168,492 | 155,225 | 166,930-170,304 | 154,605-155,918 | 1.085 |
| summary | 177,003 | 151,437 | 176,155-178,363 | 150,567-152,025 | 1.169 |

**The trap.** `trap/` answers `GET /` with 200, `GET /trap` (an index past the end of an array) with 500 and the body `internal error`, and the next `GET /` with 200 again.
The line of the trap goes to the standard error of the server (not printed by the lab). This matches the contract of `http.serve`, step 5.

**Does the Canoa server answer the requests of the lab with the status and the body of the handler?** Yes for the three kinds.
One difference that the lab does not exercise: the handler writes `share` with the Rust `Display` of `f64`, the runtime with the text of NUM5; they agree for `0.5`, the value of the start state.

## Conclusion

On this machine the median ratio is between 0.95 and 1.22 for the three kinds in runs 1 and 2; five of six values are at most 1.2 and one (`summary`, run 1) is 1.223.
The two runs do not agree on which kind is slowest, and the spread of the ten runs of one server is a factor of 2 to 10 (for example `summary` of `api` in run 2: 14,936 to 144,523).
So the direction of the data is that `api` is about 5% to 20% slower than the hand-written handler for these kinds, with a miss of the 1.2 bound that this
machine cannot tell from noise. Runs 3 and 4, with pinned cores, are inside the bound for the three kinds; in run 4, on a quiet machine, the ten runs of
one server differ by at most 2%, and `api` is 8% to 15% slower. **The gate of L3 is not shown here as met or as missed.** The fallback of ROAD (the server moves to the template) is not indicated by these numbers.

## What this does not show

- The measure of the gate is on the fixed machine of the benchmarks (TEST4, `canoa-bench`). This machine is a shared desktop with a load of 14 to 26. Run the gate there.
- Both servers were alone in turn, but not alone on the machine; the load tool, the servers and other programs shared the cores.
- One run of `run.sh` is one sample of the medians. The two samples differ by up to 0.12 in the ratio of one kind.
- The comparison is for the three read-only kinds. A `POST` that changes the list, a request with a body, and a request with many headers are not measured.
- No other tokio or hyper version was tried. The lockfile of the lab and `examples/api/Cargo.lock` hold the same versions of tokio, hyper, hyper-util and http-body-util.
