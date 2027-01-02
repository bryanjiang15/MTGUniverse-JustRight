# Active M0.5 handoff

Read the [decision report](decisions/rules-fidelity-comparison.md) and
[cache evidence](WORKFLOW.md#m05-cache-verification). Preserve the original
and corrected runs. No engine selection or M1 before owner review.

* 04 remains blocked on independent behavior evidence. Begin with red.
* 05–06 require the remaining discrepancy reductions, negative checks,
  menu completeness, hidden permutations and continued [browser regression coverage](phase-browser-memory.md).
* 08 has retention data. Resolve the two SA empty menus and run sustained
  trials only for viable candidates. Keep all failures in the denominator.
* 09 has reproducible hosted results. Retest any fixes on both targets.
  SA X1 still fails twice at the frozen pin. Keep the fork separate.

# M0 handoff

**Decision pending. Stop before Milestone 1.** Read the [comparison](decisions/engine-selection.md),
[results](BENCHMARKS.md) and [commands](TESTING.md). Baseline main was af52a02.
[Hosted quick results](WORKFLOW.md#native-cache-verification-and-fixture-corrections) supersede the native build blocker. No model calls, no product deployment. Keep the unmodified SA baseline and the isolated patch distinct.

| Commit | Batch |
|---|---|
| 38ba60d | 00 freeze |
| c558617 | 01 common policy, oracle and replay |
| f636c20 | X1 isolated extension including 36de88b, 60e173b and 8acf36d |
| 2e78595 | 02S SA |
| 0916f78 | 02P Phase candidate code, pending runtime verification |
| c1879ba | 03 browser and native runners |
| e51710d | 04 population and checks |

| Additional commit | Evidence |
|---|---|
| 5550726 | Native pilot, script tests, extension controls |
| 0399510 | WASM replays |
| 303e149 | Baseline arena and seed 198 failure |
| 96e2263 | Loop prompt correction and Phase metadata diagnostic |
| 0b7da46 | Paired 200-game rerun and browser regression |

## Exact next-session prompt

> Continue MTGUniverse-JustRight on latest main, Milestone 0 only. Read AGENTS.md, docs/HANDOFF.md, docs/milestone-0.md, docs/decisions/engine-selection.md, docs/TESTING.md and docs/BENCHMARKS.md. The seven Phase checks were fixed in af246f0 and verified on cold and cached native runs at 6c104ac. Standard passed for both engines on run 53086206956. Review the comparison and address remaining gaps before Full. Both native engines built and replayed seed 1. Fix adapter errors and run the same frozen card, tactical, privacy, replay, policy swap, Chromium and population trials on both engines. Keep the SA deathtouch fix separate, verify it against upstream regressions and retest hidden information after public bounce and at suspended prompts. Use idle matched hardware, three repeats, 1,000 matches per cell and the 10,000-match sustained target. Preserve raw counts, failures, commands and traces. Update the decision, roadmap and handoff, commit each batch separately and push to main. Keep the decision pending if essential tests remain blocked. No paid calls. Do not start Milestone 1 before my review.
