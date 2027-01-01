# MTG Engine Evaluation

Open [Actions → MTG Engine Evaluation](https://github.com/bryanjiang15/MTGUniverse-JustRight/actions/workflows/engine-evaluation.yml).
Select **Run workflow**, use main, select a mode and candidate, then confirm the run.
Choose **both** for a same-machine comparison. The workflow also starts a quick run
when its own YAML changes on main. It does not run on ordinary source pushes.

| Mode | Work |
|---|---|
| quick | Locked native builds, a seed 1 search match, its replay and scripted fixtures |
| standard | Quick plus WASM, native and browser audits, policy swaps, three 20-game repeats per arena configuration and checkpoint tests |
| full | Standard with 1,000 games per cell, plus a 10,000-game sustained target per engine |

The standard [public Linux runner](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
is listed at 16 GB. The check requires 14 GiB after OS reservations and cgroup
limits. With at least 19 GB reported free on /mnt the job adds 8 GiB of swap on
the ephemeral VM. Swap can prevent build failure but is slower than RAM. It does
not count toward the physical memory gate. Builds run one at a time with one
Cargo job. A successful quick run proves native feasibility only. Check the WASM
stage before assuming browser builds fit. No paid larger runner is selected.

Open the run summary for elapsed time and sampled peak RSS. Download
**engine-evaluation-…** under Artifacts within 14 days and open report.html
or report.md. host.txt records the VM measurements. Logs, raw JSON and gzip
archives are per run. Treat audits as private match reconstructions. Only
synthetic matches belong in this public workflow. If a build fails the next
candidate can still run. Setup failure or a hard timeout can prevent a report.
Failures, missed arena targets and trace differences require review.
Full mode allows 1,800 seconds per cell and 5,400 for sustained play, a deliberate
extension of the local smoke budgets. The whole job stops at 350 minutes.
Run candidates separately for diagnosis if necessary, then recheck comparability.

For local use follow [Testing](TESTING.md) through dependency installation and
scripts/setup.sh. With the virtual environment active, run
`python3 scripts/evaluate.py standard both` in a checkout with a fresh
out/evaluation directory. The local driver does not add swap or impose the
hosted memory gate. Keep the original results folder for the pinned baseline.
The report is diagnostic. The [selection gates](milestone-0.md) still apply.
