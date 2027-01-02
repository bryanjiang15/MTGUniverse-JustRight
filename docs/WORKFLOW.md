# MTG Engine Evaluation

Open [Actions → MTG Engine Evaluation](https://github.com/bryanjiang15/Universe-Within/actions/workflows/engine-evaluation.yml).
Select **Run workflow**, use main, select a mode, then confirm the run.
Phase is the only engine. The workflow also starts a quick run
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
synthetic matches belong in this public workflow. Setup failure or a hard timeout can prevent a report.
Failures, missed arena targets and trace differences require review.
Full mode allows 1,800 seconds per cell and 5,400 for sustained play, a deliberate
extension of the local smoke budgets. The whole job stops at 350 minutes.

For local use follow [Testing](TESTING.md) through dependency installation and
scripts/setup.sh. With the virtual environment active, run
`python3 scripts/evaluate.py standard phase` in a checkout with a fresh
out/evaluation directory. The local driver does not add swap or impose the
hosted memory gate. Keep the original results folder for the pinned baseline.
The report is diagnostic. See [Phase testing](TESTING.md) for the rules workflow.

## Phase-only verification

[Native quick](https://github.com/bryanjiang15/Universe-Within/actions/runs/53232175372)
and [standard rules](https://github.com/bryanjiang15/Universe-Within/actions/runs/53232175410)
passed at d0004c4. The migration reused cached Phase dependencies and saved
the native and web targets under the Phase-only setup and build hashes.
The rules and parity JSON matched run 53229865919 byte for byte.
Both workflows now restore only keys scoped to the current dependency hash.

## Historical comparison runs

The sections below predate Phase selection and describe archived tooling.

## First hosted run

[Quick run 53061011188](https://github.com/bryanjiang15/Universe-Within/actions/runs/53061011188)
at 00ba624 measured 15.33 GiB effective RAM and about 11 GiB configured swap.
The [report](../results/github-53061011188/report.md) recorded sampled native
build peaks of 10,240 MiB for Phase and 2,058 MiB for SA. Both completed and
replayed seed 1. These build peaks do not measure per-game memory. Actual peak
swap usage was not recorded. WASM capacity remains unverified.

The workflow correctly failed the run. [Phase](../results/github-53061011188/phase-smoke.log)
passed 16 of 23 cases. Cloudweave was accepted, three Arc and two Shock response
cases could not find an expected action, and the tax case reported a second land
available. Check scenario setup and staged actions before assigning upstream blame.
[SA](../results/github-53061011188/sa-smoke.log) passed 14 of 14 groups. The engines
group assertions differently. These fractions are not comparative scores.

## Native cache verification and fixture corrections

Both quick runs at 6c104ac passed. Fresh runners used the same pinned engine revisions.

| GitHub run | Phase build | SA build | Entire workflow | Phase | SA |
|---|---:|---:|---:|---:|---:|
| [Cold](https://github.com/bryanjiang15/Universe-Within/actions/runs/53066419621) | 2,612.8 s | 280.9 s | 49m25s | 23/23 | 14/14 |
| [Restored](https://github.com/bryanjiang15/Universe-Within/actions/runs/53072072240) | 38.3 s | 28.5 s | 2m16s | 23/23 | 14/14 |

[Cold report](../results/github-53066419621/report.md) and
[restored report](../results/github-53072072240/report.md). The
[restored compile list](../results/github-53072072240/builds.txt) contains only
common and the two probe crates. These are single observations. Setup and cache
transfer count toward workflow time. Both runs used the same source commit.

The workflow restores each engine's Cargo target separately. The key includes
repository name, physical checkout path, OS, architecture, Rust and Cargo versions,
manifests, lockfile, setup pins and build script. Both workflows share the v2
namespace. Bump it in both workflows if build flags change outside the hashed
files. Workflow-only reporting edits preserve the cache. Check Cargo fingerprint
logs and build durations to confirm reuse after a restore. Web and native scopes can reuse the other scope's native dependencies.
Only the pinned vendor sources receive stable checkout timestamps. Cargo checks
project edits normally. A changed dependency key, cache eviction or the first
WASM build still requires compilation. Completed builds can be saved even when
fixtures fail. Cache restoration never skips testing.

The [Phase trace](../results/github-53072072240/phase-smoke.log) verifies these changes.

* Arc and the two counterspells can bind their only legal target automatically.
  The harness checks the exact target on the stack and still handles explicit prompts.
* The tax scenario plays the third land via Phase to update both land counters.
  The original five-world expectations remain 4/5 vs 5/5, 5/5 vs 5/5 and 4/5 vs 3/5.
* The project checks keyword metadata against the reviewed Haste and Flying list
  before face import. Cloudweave is rejected by the adapter. Phase's permissive
  importer is unchanged. This check does not validate arbitrary rules prose.

These fixes preserve the frozen outcomes. No upstream code changed.
## M0.5 cache verification

[53211000714](https://github.com/bryanjiang15/Universe-Within/actions/runs/53211000714)
saved web targets despite a sampling exception. The first corrected Full
run 53227157355 restored both web keys and took 7m12s. The instrumented
[repeat 53227356868](https://github.com/bryanjiang15/Universe-Within/actions/runs/53227356868)
took 8m19s. Both had identical comparison.json and parity classifications.
[Cache records and four compiler logs](../results/fidelity/53227356868/)
confirm exact matches for both candidates. Cargo compiled common and
the local probe crates only. Phase native and WASM builds took 62 and 45
seconds, SA 41 and 33 seconds. The earlier 38m10s run used native fallback
and incomplete experiments, so these totals are descriptive only.

Keep the current checkout, compiler, lockfile and build-script scope.
Restore targets only. Rebuild local sources at checkout timestamps and
run the probes afresh. Do not hide the SA X1 exit code to make the job
green. A failed evaluation can still provide a valid build cache.
