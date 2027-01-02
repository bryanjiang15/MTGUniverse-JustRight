# Engine research roadmap

[Milestone 0.5](milestone-0.5.md) is active. Two Full runs reproduced the [qualification blockers](decisions/rules-fidelity-comparison.md). Selection and Milestones 1–6 await owner review.

## Milestone 0 batches
Proceed in dependency order. Acceptance means reproducible evidence, including failures.
Engine qualification is a separate gate in [the protocol](milestone-0.md).

| ID | Depends | Acceptance |
|---|---|---|
| 00 | — | Pin source, hardware, two versioned lists, card text, reference outcomes and stop limits. |
| 01 | 00 | Check an independent rules oracle and expose a shared, bounded player API with rejection tests. |
| 02P / 02S | 01 | Build each native adapter, exercise the actual engine, record prompt and extension limitations. |
| 03 | 01 | Run isolated headless Chromium and native drivers with replay, swap and branch checks. |
| 04 | 01 | Persist versioned profiles, enforce inventory, test ordered restart and collect timing, memory and trace statistics. |
| 05 | 02–04 | Archive measured results, failed cases, projections and recommendation or pending gates with exact rerun steps. |

Milestones 1–6 remain on hold. See [delivery sequence](implementation-plan.md#delivery-sequence).

## Current checkpoint

00, 01 and 02S have execution evidence. 02P passed all 23 native checks. Batches 06 and 07 fixed the harness and verified native cache reuse. 03 and 04 have Standard evidence for both engines. 05 records a [pending decision](decisions/engine-selection.md).
Batch 08 passed native and browser Standard checks. Full workloads remain outstanding. Require
both adapters to pass all mandatory cases before comparing optimized speed.
See [the handoff](HANDOFF.md) for the exact continuation prompt.
