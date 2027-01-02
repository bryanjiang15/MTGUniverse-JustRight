# Final M0.5 decision — Phase

The owner selected [Phase at 07a94ce](https://github.com/phase-rs/phase/tree/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb)
for native simulation and browser play. M0.5 is closed. Maintaining two
adapters, test suites and build paths costs too much for this project.
SA-engine is retired, including as a fallback and simulation baseline.

Phase passed all six extension checks. After the [browser stack correction](../phase-browser-memory.md),
194 of 200 browser traces matched native execution. Phase matched the
numbered expectations in 191 native scenarios. These measures answer
different questions. The owner accepted the remaining uncertainty when
selecting the engine. Release and training still require verified behavior
for the interactions they use. The twelve expansion decks remain unapproved.

The [comparison](rules-fidelity-comparison.md) and the M0 record below
preserve the earlier findings, including SA's throughput and memory
advantages. Historical dual-engine tooling is available at
[the last comparison revision](https://github.com/bryanjiang15/Universe-Within/tree/b582b12).

## Historical M0 assessment

**Do not adopt an engine yet.** SA-engine is the first candidate to retest. It has a working
external player, original card path and native/browser trace evidence. Phase could still
be the better fit. Both native builds now run. Both passed the [Standard evaluation](../STANDARD.md). SA led on throughput and memory. Full workloads remain outstanding.
No Milestone 1 work is authorized.

## Evidence by gate

| Gate | [Phase 07a94ce](https://github.com/phase-rs/phase/tree/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb) | [SA-engine 367e63b](https://github.com/smallchao/SA-engine/tree/367e63b561c61f12df84745c693f7209cba7f8ff) |
|---|---|---|
| Scope | [Adapter](../../phase/README.md) and scripted positions written. Native release built on GitHub after four local compiler memory kills. [Hosted results](../WORKFLOW.md#native-cache-verification-and-fixture-corrections). | [Adapter](https://github.com/bryanjiang15/Universe-Within/blob/b582b12/sa/README.md) loads all 22 deck names, starts seeded games with two 60-card lists, plays through engine-issued results. Successful games alone cannot certify every card. |
| Rules | 23/23 native checks passed twice after project-side corrections. | 14 grouped native and browser fixtures matched. Mulligan redraw and bottoming, colored costs, target restrictions, opposing response, consecutive passes, combat, damage, private draw, lethal and deck-out. 4,096 offers applied to copies along three simple trajectories. |
| Custom player | Source path through legal_actions and apply, explicit view and sampled worlds. No dependency on phase-ai. | External policies replace the bot. Seed 2 decision 7 changes from Raging Goblin to Lava Spike under red search, then back on restoration. [Native override](../../results/sa-swap.jsonl) with [matching browser evidence](../../results/sa-web-swap.jsonl) is a behavioral check, not a strength claim. Seed 1 has no override. |
| Hidden state | Native hidden fixture passed. Inspect staged menus, IDs and both libraries. | Swapping the opposing hand and both draw orders broke invariance in the upstream sampler. Sorting the unknown pools before sampling and resetting search RNG passed the fixture. The common policy receives no true state. This result is scoped to the tested open lists. |
| Fork, cancellation and replay | Native and browser replay and worker restart passed on the tested seed. | Broker accept/decline on separate forks and repeated scripted traces. Rejection checks and independent sibling checks at a non-forced menu. Browser worker restart tested separately from the ID and timeout guards. |
| Planning | Sweeper and all tax variants passed after playing the setup land. | Scripted engine branches match the five-world tax totals 4:5, 5:5 and 4:3. Holding protection preserves two attackers against Verdict. Explicit source selection tested keeping UU after Revitalize, then countering Shock. No claim the shallow search finds these plans. |
| Card additions | AtomicCard input → parsed face → export bytes → database. Test-support for setup. | Scout payments, attack, block, 3/2 revision and restoration. Arc damage and bounce in response. Broker optional discard/draw, privacy and empty hand. Cloudweave failed before play. Scripts compile via CardDb. |
| New mechanic | Source handles deathtouch separately from marked damage. Untested. | **Two failures outside the frozen lists.** Wither or infect plus deathtouch left a 3/3 alive. [Isolated rule patch](https://github.com/bryanjiang15/Universe-Within/blob/b582b12/extensions/nonmarked.patch) passed both and four controls. [Baseline](../../results/combat.txt) and [patched](../../results/combat-patched.txt) probes. No patched engine in timings. |
| Speed and scale | 10,024 logged search games/h on two workers in Standard. | [Measured repeats](../BENCHMARKS.md) include profile count, logging, worker count and recovery. Registry size is independent of concurrency. |
| Rights | MIT OR Apache-2.0 code. Upstream NOTICE references MTGJSON. This probe uses limited Scryfall fields. | MIT code and independently authored scripts per upstream NOTICE. Preserve the license and verify provenance separately. |

Neither license establishes redistribution rights to all card text, branding or art.
No images shipped. Review data terms and Wizards policies before distributing any product.

## SA performance and scope

Median over three matched 20-game repeats with 100 profiles, one worker: 20,623
simple games/h, 5,387 with red search, 4,866 with search and durable logging.
Two workers with search and logs reached 6,908 games/h and 49.24 MiB sampled
peak RSS (median). All 420 measured short-cell games completed with no comparable
trace discrepancies. Registry reopen and validation took 2.78 ms median. Each
restart reproduced four games. The [benchmarks](../BENCHMARKS.md) report the
longer-run failure and paired correction separately. Seed 198 exposed a missing
loop shortcut answer. Explicitly declining it raised completion from 199/200 to
200/200 with all other traces unchanged. The corrected run measured 7,666 games/h,
51.37 MiB peak and 6.108 ms p95. At that rate, 100,000 games would take roughly
13 hours and 805 MiB of database growth. The sample cannot establish
long-run stability. Recheck CPU, storage growth and timing on the intended host.

## Integration and maintenance

Both probes are project adapters with pinned path dependencies. No changes to the vendor trees
are required by the trial source. The common policy sees a scoped decision number, seat, view,
ranked menu and simulation callback. One configuration bit per seat changes the policy.
A branch tries at most four candidates against a common sample, passes priority where possible
and tests at most one immediate greedy opposing action. Score is a short-horizon heuristic with
a tactical prior. There is no full minimax or exhaustive response solver. Staged targeting
can consume that horizon. Cross-engine shuffles, prompt counts and ranking details can differ.
The engine must remain behind a process boundary for untrusted policies.

SA priority choices include automatic payments and explicit mana activation. Attack, block,
bottom, discard and allocation menus are bounded as documented in the adapter. Search falls
back on unsupported sampling prompts, including opening choices. Audit logs tag fallback,
tested lines and accepted options. They do not expose each internal auto-payment tie break.
Restore complete enumeration, payment provenance and a knowledge model for revealed or
returned cards before claiming general safety. Do not train on these private transcripts.

Adding an ordinary SA card uses one script plus a fixture and inclusion in the build inputs.
Each Cinder card uses the same loader. Phase needs a face record and validation through the
parser. Both probes embed data, so a fresh binary and WASM build are needed for file changes.
The revision test changes data in process without changing AI or graphics. The first new
combat rule requires maintaining a fork until upstream accepts a fix. The second case reuses
the same rule. Retest [both controls per keyword](../../extensions/README.md), the complete
fixture suite and deck replays at every pin change. Require an allowlist and differential
tests before admitting machine-generated scripts. Parser acceptance alone is inadequate.

## Implications for the delivery sequence

* **1–2.** Keep the worker authoritative. Reissue scoped options after every action, preserve
  the full pending prompt and verify native/browser parity. Complete nontrivial payment and
  blocker choices before human play. Neither adapter is a production UI.
* **3–4.** Build response search over seat-consistent samples with fixed budgets. Keep the
  scripted reservations as controls, bind proposals to a revision and reject stale, timed-out
  or cancelled results. A future planner should see only filtered observations and summaries.
* **5–6.** Persist separate seat-visible training records, replay IDs and private ground truth.
  Version retrieval indexes, evaluator and lesson snapshots separately. Fit a cheap local
  evaluator, then test distillation against held-out decisions and opponent replies before
  replacing teacher inference. No inference, learning quality or policy equivalence measured.
* **Population.** The registry demonstrates ownership and isolated histories. A legal deck
  builder still needs pool validation beyond two fixed lists. Rotate seat assignments and
  opponents, freeze round snapshots, then run paired tournaments before drawing conclusions
  about adaptation or metagames. No autonomous learning or deck construction occurred.

## Reopen the decision

Run the [exact build and fixture commands](../TESTING.md) on a larger-memory worker.
With Standard passing, extend
the same card, privacy, invalid-action, swap, tactical, web and arena gates. Repeat both
optimized builds on that host. Resolve any mandatory failure before ranking speed and ongoing
maintenance. If both qualify, prefer the lower ongoing integration and patch cost subject to
the [frozen budgets](../../fixtures/protocol.md). If neither qualifies, isolate the minimal
failing interaction before considering a rewrite.
