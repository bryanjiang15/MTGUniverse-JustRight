# MTG Engine Evaluation

Run mode **quick**. Selection pending.

| Stage | Result | Seconds | Sampled process tree peak MiB |
|---|---|---:|---:|
| phase-build | Pass | 2129.8 | 10240.0 |
| phase-smoke | FAIL | 1.5 | 101.9 |
| sa-build | Pass | 231.2 | 2057.8 |
| sa-smoke | Pass | 0.5 | 32.8 |

Peak RSS sums processes every 250 ms. Shared pages may count twice.
Quick mode tests native execution only. See the logs for failed or skipped stages.
