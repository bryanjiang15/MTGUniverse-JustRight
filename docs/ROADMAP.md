# Project roadmap

M0 and M0.5 are closed. [Phase is the sole engine](decisions/engine-selection.md).
The next planned milestone is the [browser decision demonstration](implementation-plan.md#delivery-sequence).
See [the handoff](HANDOFF.md) for remaining Phase risks.

## Historical Milestone 0 batches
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
