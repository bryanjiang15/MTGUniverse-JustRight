# Milestone 0.5 • Rules fidelity, compatibility and engine maturity

> Historical evaluation plan. The [final owner decision](decisions/engine-selection.md) closed M0.5 and selected Phase only.

Owner review is required before selection or Milestone 1. Keep [M0](milestone-0.md) as the control at ece81ca. Use its exact engine and toolchain pins, first unmodified. Two players only. No paid services. Store synthetic private traces outside player inputs.

## Acceptance by dependency

| Batch | Depends on | Evidence required for closure |
|---|---|---|
| 01 | M0 | Lock rules and Oracle revisions, failure taxonomy, comparison boundaries, speed budgets and scoring before trials. Validate malformed input rejection. |
| 02 | 01 | Freeze and independently review at least 200 distinct cases with category minima below. Each specifies setup, information, choices, prohibitions, intermediate and final observations, rules, seed and rerun ID. |
| 03 | 02 | Review the combat, layer, trigger, cost, zone and advanced combinations including the unchanged X1 probes. Separate isolated patches. |
| 04 | 01–03 | Version ≥500 identities and twelve 60-card lists. Distinguish load from verified behavior. Fail closed on missing interaction evidence. Play approved lists with rotated starts and seeds. |
| 05 | 02–04 | Run matched scripts on both pins. Preserve raw and normalized evidence, minimize differences and add regressions. Keep unsupported and untested rows. |
| 06 | 05 | Check menu completeness and acceptance, sibling and live isolation, continuation replay, stale rejection, hidden permutations and retained knowledge including public bounce. Compare native and browser. |
| 07 | 05–06 | Date and cite maintenance, reviews, licensing, test practices, architecture and extension costs separately from measurements. |
| 08 | 05–07 | Same runner and optimized profiles, warmup and three repeats. Measure 10/25/50 boards, decision tails, simulation and retention through 1,000 games and 10,000 forks or record safe stops. Keep WASM separate. |
| 09 | 01–08 | Dispatch cached GitHub workflow, inspect artifacts including failures, reproduce and correct harness errors, archive raw data and publish comparisons, limitations and handoff. |

Commits track incremental work. A batch with missing evidence stays open even if independent downstream work proceeds.

## Frozen decision rule

Required for initial release are all M0 deck interactions, ordinary priority, combat, payments, hidden knowledge, external decision control, safe branches, stale rejection and replay on both targets. Other cards, keyword combinations and unusual loops gate expansion into the affected pool. An unresolved required failure disqualifies. Missing required evidence blocks qualification. Never train on disputed games. Engine agreement cannot adjudicate a case.

Category minima in order are stack 20, costs 15, combat 25, triggers 20, replacement 20, layers 25, zones 20, copy/control 15, state-based actions 15, hidden 10 and loops/unusual 15. Variations and repeated seeds add no credit. Count an expectation only after a separate rules review and an observed trace covering every assertion. Record partial observations separately.

Only rank fully evaluated, qualifying candidates. Each component is a fraction multiplied by its weight. Do not impute missing measurements or renormalize weights.

* **30 rules** — independently verified complete case passes divided by all frozen cases.
* **20 cards** — half verified identities / pool, half fully validated and match-tested lists / twelve.
* **20 AI** — fraction of the sixteen checks in the owner brief (external control through native/WASM equivalence) demonstrated across applicable prompts. A single counterexample fails a check.
* **15 maintenance** — one fifth each for two independent human maintainers active over 90 days, independent merged PR review observed in that window, automated rules CI, documented embedding API and a demonstrated reusable extension with no outstanding fork.
* **10 simulation** — equal parts logged throughput relative to the fastest qualifying candidate, reciprocal complex p95 relative to the lowest, and reciprocal retained RSS at 1,000 games relative to the lowest. Require matched repeated runs and M0 sustained budgets.
* **5 browser** — half parity across the frozen cross-target replay set, half browser throughput relative to the fastest qualifying candidate.

Use [M0 budgets](../fixtures/protocol.md). Diagnose discrepancies by checking setup, choices and normalization before assigning upstream blame. Preserve the first observation, rule justification, reduced input and patch cost. Separate measured findings, source inspection, estimates and judgment.
