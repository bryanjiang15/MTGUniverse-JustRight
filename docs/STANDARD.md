# M0 Standard evaluation

[Run 53086206956](https://github.com/bryanjiang15/MTGUniverse-JustRight/actions/runs/53086206956)
passed on c07f6ba. [Report with ranges](../results/github-53086206956/report.md)
and [raw traces](../results/github-53086206956/) cover both engines on one hosted
runner. Reproduce with the [Standard workflow](WORKFLOW.md), selecting both.

| Measure | Phase | SA-engine |
|---|---:|---:|
| Arena completions | 420/420 | 420/420 |
| Native logged search games/h | 10,024 | 22,738 |
| Native logged search decision p95 | 5.352 ms | 2.074 ms |
| Median sampled process-tree peak | 186.26 MiB | 60.41 MiB |
| Browser search games/h | 4,595 | 12,522 |
| Worker WASM initialization | 379 ms | 72 ms |
| Maximum observed audit WASM linear memory | 14.25 MiB | 7.69 MiB |
| Native clone at sampled prompt | 3.48 µs | 5.42 µs |

Native logged figures use 100 registered profiles, two workers, red bounded search,
UW simple policy and durable traces. The median of three 20-game repeats gives
SA 2.27 times the throughput. Arena totals span seven configurations reusing
seeds 1–20. Neither had a timeout, failure or comparable trace mismatch. The
browser rate uses ten timed games per repeat without durable logging. These
figures include adapter costs. The engines can shuffle differently and expose
different prompts. RSS sums processes and may double-count shared pages.
Linear memory excludes the browser itself. Short runs cannot establish long-term
stability, AI strength or complete rules coverage.

[Initial run 53079979876](https://github.com/bryanjiang15/MTGUniverse-JustRight/actions/runs/53079979876)
built both WASM modules but [Phase startup timed out](../results/github-53079979876/phase-web.jsonl)
three times. Its empty swap record then broke the checker. The rerun streamed
allowlisted assets over loopback HTTP instead of Playwright interception for both
engines and handled missing swap records. The 30-second timeout was unchanged.
Both builds also benefited from cached dependencies, so startup causality has
not been isolated. No rules or policy changes. Selection remains pending.
