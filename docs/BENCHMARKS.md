# Milestone 0 measurements

See [exact commands](TESTING.md), [frozen workloads](../fixtures/protocol.md),
[raw data](../results/) and [repeat statistics](../results/sa-summary.md).
Intel Xeon Platinum 8573C VM, three logical CPUs visible, two CPU quota, 8 GiB,
no swap. Rust 1.101.0 release, opt 2, 32 codegen units, one Cargo job per build.
CLI 0.2.121, Chromium 156 headless, Linux x86_64. No paid calls.

## Build evidence and effort

* SA release logs reported 31m18s on the queued native build and 38m54s for
  wasm32, including contention and lock waits. Incremental no-change Cargo checks
  reported 0.13s native and 0.55s web excluding bindgen. The [native tests](../results/sa-tests.txt)
  took 16s. Initial pilots ran against incomplete manifests during development
  (missing common or web-time imports), corrected in the locked builds. A first
  WASM job was stopped waiting for Cargo and moved to its own target directory.
* The two Phase native opt 2 attempts and one wasm32 build failed in phase-engine
  with SIGKILL. The cgroup counted three OOM kills. A fourth kill followed the opt 0,
  256-unit native retry (14m55s wall including pauses, 5m34s user CPU).
  The compiler emitted metadata and started object generation before termination.
  [Diagnostic log](../results/phase-build.txt). The adapter passed a separate
  metadata-only type check. No executable was produced. WASM ran 99m58s including
  contention. RUSTC_BOOTSTRAP resolved the unstable manifest. Dependencies
  including the parser compiled. This is an environment limit, not a tested rules failure.
* Effort proxy at e51710d, excluding locks and shared drivers: 398 lines of shared
  Rust, 328 SA and 351 Phase adapter/loader lines plus SA build.rs. Another 900
  and 833 lines respectively for rules trials. First policy integration needs the
  full adapter, subsequent policy swaps change one bit and no upstream files.
  No reliable separate human hands-on or per-card time recorded. See the
  [extension](../extensions/README.md) for marginal rule work. The isolated SA
  compile and six patched probes took 2m26s, unoptimized, outside the baseline.

## How to read the numbers

[Native](../results/sa-native.jsonl) and [web](../results/sa-web.jsonl) each have
three fresh runs. Cold micro includes the initial request and loop work, while
init_ns is just construction. WASM cold_ms starts after worker module import,
including fetch and initialization, excluding browser launch. Warm micro at seed 1
prompt 6 measures 100 clones including drop, 100 menus, and 100 applies of the
same accepted land on fresh copies excluding copy time. Nine samples per metric.
Linear memory is allocated WASM pages, not browser RSS.

Each run warms via audits then times seeds 1–10 per mask. The request timer covers
native IPC or Rust-to-JS output inside the worker. Percentiles pool decision samples
within each repeat, including observation, options, policy, acceptance and engine
work. No separate complexity buckets, so the forced/routine/complex targets cannot
be certified. Both targets completed 60/60 timed games, zero errors, caps, timeouts
or exclusions. Each target's search batches tried 13,347 candidates with 12,912
reply actions and 42 no-sample fallbacks. Across three repeats, seed 1 yielded
four matching 245-decision traces per run, including swaps and restoration.
All 14 grouped fixtures matched across platforms and repeated executions.
Cancellation had zero late responses and three matching restarted games.

**Do not rank platforms from the micro runs.** They overlapped builds and the
pilot, with very different contention. The medians of 3,606 native vs 6,949 web
simple games/hour and 938 vs 2,446 search games/hour only describe those runs.
The [pilot](../results/sa-pilot.jsonl.gz) finished 134/134 attempted games,
including a 14/20 prefix when the time limit stopped dispatch. It motivated
the short matched cells below. No cross-engine throughput ratio is available.

## Native registry experiment

The separate arena run paused compilation. One Rust process per worker shares
immutable definitions within that process only. The coordinator loads two
versioned snapshots per seed and commits results in seed order via SQLite WAL,
synchronous FULL. All modes save status and trace digest. Durable mode also stores
accepted actions. Raw gzip JSONL has a recovery record then one row per cell per
repeat. Per-game arrays are seed, status, result, SHA-256 of accepted trace, decision
count, worker round-trip ms, logged payload bytes. Checkpoints are disposable.
The registry pairs adjacent IDs round-robin. Only 40 of 1,000 profiles are scheduled
in a 20-game cell. Version and inventory costs are real, but individual learning
and personalized play are not measured. Recovery deliberately rolls back an
uncommitted write and restarts the worker, rather than simulating power loss.
Restart ms covers reopening and validating the registry, excluding process startup.
CPU is process seconds divided by elapsed seconds. RSS samples sum the coordinator
and workers every 100 ms plus endpoints, so shared pages can double-count and
brief peaks can be missed. DB growth includes SQLite pages and excludes initial
profiles, WAL transients, and the richer private audit files.

### Recorded baseline at e51710d

21 cells finished **420/420**, no exclusions, timeouts or digest mismatches across
comparable cells. All four checkpointed games replayed after each restart. Attempts
to use unowned cards and duplicate result IDs were rejected. Reopening the checkpoint
and checking 100 snapshots took 2.78 ms median. This does not measure full application
startup. Snapshot versions change only in the isolation test.

| Simple baseline | 2 profiles | 100 profiles | 1,000 profiles |
|---|---:|---:|---:|
| One worker games/h | 15,676 | 20,623 | 16,409 |
| Peak sampled MiB, median | 32.86 | 32.74 | 33.07 |

With 100 profiles on one worker, search cut the median to 5,387 games/h.
Adding durable traces yielded 4,866 games/h. Two workers achieved 6,908 games/h
with search and logging, a 1.42× speedup. Simple play reached 21,926 games/h on
two workers (1.06×). High variability and the CPU quota preclude locating a
general saturation point. Four and eight workers were outside the host quota.
Zero measured file growth in short unlogged cells reflects available SQLite page
space, not free storage.

[Longer run](../results/sa-sustained.jsonl.gz) with 100 profiles, two workers,
red search and durable logs completed **199/200** in 110.60 s, no timeouts or
exclusions. Seed 198 stopped on turn 18 at prompt 392 after three Divinations.
SA offered an optional loop shortcut, absent from the first adapter menu.
[Pre-fix replay](../results/sa-198-before.json.gz). Across all attempts,
89,927 decisions, 813/s, p50 533 µs, p95 7,745 µs, 1.55 CPU cores, peak
50.94 MiB and +4.02 MiB endpoint change. This was a short prefix and one run.
Only the 20-game cells were repeated three times. The prescribed 1,000 per
cell and 10,000 sustained were not reached. At the measured logged one-worker
rate a 1,000-game cell would require about 740 s versus the 60 s limit.
The first 200 revealed an actual failure and are retained for paired retesting.

### Paired correction and 100,000-game projection

At 96e2263 the adapter explicitly declines the loop shortcut with zero repeats.
The [same 200 seeds](../results/retest/sa-sustained.jsonl.gz) completed **200/200**
in 93.921 s, zero failures, timeouts or exclusions. All 199 earlier completions
kept the same digest, decision count and outcome. The first 392 actions on the
failed seed matched the old prefix. The corrected 516-decision trace replayed in
[native Rust](../results/sa-198-after.json.gz) and [Chromium](../results/sa-198-web.json.gz).
Browser fixture output remained identical. The retest took one sample, so the
rate difference cannot be attributed to the change. The earlier three-repeat
measurements remain the baseline. See [test output](../results/sa-fix-tests.txt).

* Measured 90,051 decisions at 959/s, p50 419 µs and p95 6,108 µs, 1.47 CPU
  cores, sampled RSS 47.36 → 51.37 MiB. Search tested 94,593 candidates and
  91,256 replies, with 214 no-sample fallbacks. DB growth was 1,687,552 bytes,
  including 1,524,329 bytes of action traces.
* **Estimate** for the same two workers, 100 profiles and durable search policy:
  100,000 / 7,666.04 games/h ≈ **13.04 h**. SQLite growth of 1,687,552 / 200 ×
  100,000 ≈ **805 MiB** plus registry and temporary WAL space. If memory
  stabilizes after warmup, budget at least the measured 51.37 MiB process
  footprint, plus OS and filesystem cache. A deliberately conservative linear
  continuation of the 4.01 MiB endpoint increase every 200 games gives about
  2.0 GiB. Neither model is validated. Excludes full private audits and learning.
  Time and storage project inside the declared targets. Sustained memory, larger
  databases, held-out seeds and simultaneous training remain unverified.


## M0.5 native position measurements

[Raw runs](../results/fidelity/53190857612/) at 8a6f8a3, same Ubuntu runner and M0 release profiles. Mountain, Shock in hand and 9/24/49 opposing Bears. Three repeats of 30 after a warmup each. Pooled decision times include options, view and bounded proposal. Nearest-rank p99 here is the maximum.

| Permanents | Phase clone median µs | SA clone median µs | Phase decision p50/p95/p99 ms | SA decision p50/p95/p99 ms |
|---|---:|---:|---|---|
|10|8.56|9.10|9.37/9.88/10.96|2.07/2.13/2.22|
|25|9.27|9.79|22.71/24.22/26.94|4.24/4.31/4.37|
|50|9.82|11.40|51.52/52.74/64.26|9.22/9.37/9.88|

Phase clone savings did not offset other decision work here. No depth crossover established. First repeat at 1,000 fresh M0 game states reached 1,880,564 versus 155,432 KiB RSS. At 10,000 retained clones of the 10-permanent position, 1,873,616 versus 275,104 KiB. Allocator reuse after dropping games confounds branch attribution. Safety checks at 3 GiB process RSS or under 4 GiB available. No CPU or isolated complex browser figures. Trigger storms, large stacks, layer recalculation and pending decisions remain unbenchmarked.

## Full run 53227157355

[Raw data](../results/fidelity/53227157355/) from one runner at 30d060b.
Each board uses 3 × 30 samples. The seven other workloads use 3 × 12.
The table shows nearest-rank decision p95 in milliseconds after warmup.
Browser measurements use a dedicated Chromium worker. The workloads start
at different prompts across engines, so these numbers describe observed
costs and do not establish equivalent search work.

| Position | Phase native | SA native | Phase browser | SA browser |
|---|---:|---:|---:|---:|
| 10 permanents | 7.12 | 1.43 | — | — |
| 25 permanents | 17.44 | 2.99 | — | — |
| 50 permanents | 40.65 | 6.43 | — | — |
| Trigger order | 0.010 | empty menu | 0.020 | empty menu |
| Layers | 3.07 | 1.72 | 5.03 | 2.61 |
| Payments | 14.80 | 2.85 | 25.35 | 4.09 |
| Blocks | 3.61 | 0.14 | 5.67 | 0.14 |
| Pending choice | 2.53 | empty menu | 4.20 | empty menu |
| Hidden world | 4.87 | 0.86 | 6.46 | 1.16 |
| Stack | 0.022 | 0.026 | 0.020 | 0.045 |

SA produced no menu for the trigger and choice benchmarks in all three
repeats on both targets. Those failures have no latency estimate. Very
short timings can include forced choices and clock quantization.

First-repeat RSS reached 1,883,336 KiB for Phase and 155,316 KiB for SA
at 1,000 fresh games. After releasing them, retaining 10,000 forks gave
1,876,328 and 274,988 KiB respectively. These are process totals with
allocator reuse. The trial did not play 1,000 games to completion.
