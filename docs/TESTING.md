# M0 reproduction

Use a clean Linux checkout with Git, rustup, a C linker, Python 3.12, and Chromium on PATH.
Recorded versions are Rust 1.101.0, Chromium 156.0.8078.79 and the locked manifests in each crate.
The scripts use a disposable vendor directory. No model, artwork, server or credentials required after setup.
Do not commit generated executables. Work from the root.

```bash
rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.101.0
cargo install wasm-bindgen-cli --version 0.2.121 --locked
python3 -m venv out/env
source out/env/bin/activate
python3 -m pip install -r scripts/requirements.txt
scripts/setup.sh
python3 fixtures/oracle.py | diff - results/reference.jsonl
cargo test --manifest-path common/Cargo.toml --locked
python3 scripts/test_infra.py
scripts/build.sh sa native
cargo test --release --locked --manifest-path sa/Cargo.toml --lib -- --nocapture
scripts/build.sh sa web
extensions/run.sh sa
extensions/run.sh sa patched
scripts/build.sh phase native
scripts/build.sh phase web
extensions/run.sh phase
```

The tested bindgen binary was the Linux x86_64 musl release tarball (archive SHA-256
`3039f38f65fe237b640cf06a140c919ca8d717ec5012146d145d3f27bb4d6b28`).
Phase's workspace uses an unstable Cargo manifest feature. The build wrapper sets
RUSTC_BOOTSTRAP=1 for Phase only. To diagnose memory kills, try
`scripts/phase-low.sh --bin phase-probe` and
`scripts/phase-low.sh --lib --target wasm32-unknown-unknown --target-dir phase/target/web`.
These override only phase-engine to opt 0 and 256 units. Never compare that speed to opt 2.

## Run per built candidate

```bash
engine=sa  # repeat with phase
printf 'fixtures 1 0\nmicro 1 0\naudit 2 1\n' | "$engine/target/release/$engine-probe"
python3 scripts/probe.py "$engine" native
python3 scripts/probe.py "$engine" web
python3 scripts/swap.py "$engine" > "results/$engine-swap.jsonl"
python3 scripts/web_swap.py "$engine" > "results/$engine-web-swap.jsonl"
python3 scripts/arena.py "$engine" --count 20 --repeats 1 --dest out/pilot
python3 scripts/arena.py "$engine"
python3 scripts/arena.py "$engine" --sustained --count 10000 --limit 600 --repeats 1
python3 scripts/summarize.py "$engine"
python3 scripts/check.py "$engine"
```

Use --dest out/retest on drivers and checker to avoid replacing archives. See BENCHMARKS.md
for measured reductions. The checker returns nonzero on observed issues, including lack of an override on seed 1 or a verified supplemental seed. Use swap.py to look for an override separately, scanning seeds 1–50.
A clean check alone cannot establish general correctness. Inspect skipped interactions manually.

The line protocol is mode, seed and search seat bitmask (0 simple, 1 red search, 2 UW search).
Audit reconstructs the start, reapplies recorded indices and checks acting views, labels and result.
Each gzip replay filename ends in the index into [0,1,2,0]. These contain **private** observations
for both seats. Do not serve the files to players. Browser probes serve allowlisted assets over loopback HTTP and run Rust in a module worker via Playwright. They cancel by terminating that worker and
compare a fresh game. The timeout and stale submission checks inject rejection flags or a
wrong ID before mutation. They do not measure a real remote planner racing the clock.
The driver times out on 30 seconds without a worker response. Per-game stop is 2048 prompts.

Read [the independent cases](ORACLE.md), [SA prompt boundaries](../sa/README.md)
and [the extension experiment](../extensions/README.md). Optional live metadata refresh
`python3 fixtures/oracle.py --online` uses Scryfall. No upstream benchmark is an input.

### Actual short arena rerun

The full targets above remain outstanding. The archived matched subsets used

```bash
python3 scripts/arena.py sa --count 20
python3 scripts/arena.py sa --count 200 --limit 180 --sustained --repeats 1
python3 scripts/summarize.py sa > results/sa-summary.md
```

For the original failure, build the two SA artifacts at e51710d. Use the latest scripts with those binaries. The seed 198 correction
first appears in 96e2263. To regenerate the paired comparison, keep the original
results directory intact and use the fixed binaries with these commands.

```bash
echo 'audit 198 1' | sa/target/release/sa-probe | gzip -n > results/sa-198-after.json.gz
python3 scripts/arena.py sa --count 200 --limit 180 --sustained --repeats 1 --dest results/retest
python3 scripts/retest.py
```

The paired checker compares decisions, outcomes and digests, ignoring elapsed time.
To reproduce the Phase diagnostic after a failing native low-memory build, run
`scripts/phase-metadata.sh` if Cargo left engine metadata in target/release/build.
It checks the adapter against the emitted types without linking or running a game.


## M0.5

Use [MTG Rules Fidelity Evaluation](https://github.com/bryanjiang15/Universe-Within/actions/workflows/rules.yml). Quick runs native, Standard adds M0 browser and new native timings, Full adds retention. Focus accepts one ID or category. On Linux after M0 setup use the workflow build steps including the pinned Oracle download and successful build markers in out/evaluation. Run python scripts/cases.py, python scripts/pool.py then python scripts/fidelity.py quick both combat02. Inspect the compressed traces alongside [the specification](../fidelity/protocol.md). A green process does not certify predicates. Review the ordered choices and prohibited outcomes manually.

For an unfocused Full run, unpack the rules artifact into one directory. Run
`python3 scripts/review_fidelity.py DIRECTORY` from the repository root. This
recomputes parity from the paired traces and checks coverage of both control
starts and all random seeds. An unavailable or partial trace earns no parity
credit. A p95 requires three complete 12-sample repeats. Inspect errors in
the compressed rows if a timing is missing. Run `python3 scripts/test_infra.py`
with the workflow requirements installed to exercise the sampler regression.

Run `gh workflow run rules.yml -f mode=full -f engine=both` twice on the
same revision to test reuse. Read cache.tsv for engine, match type, requested
key and restored key. Quick uses native and both other modes use web.
A fallback can supply native libraries on a cold web build. Inspect both
build logs for the Compiling lines and elapsed times. Changes to the local
adapter and common sources can cause relinking even on exact cache hits.
The workflow still verifies the Oracle snapshot and reruns every scenario.
