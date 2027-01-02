# Historical M0.5 comparison

**Superseded by the [final Phase decision](engine-selection.md).** The recommendations below predate owner review.

**Recommendation — neither pin for release or autonomous training.** Investigate Phase 07a94ce first for correctness and maintain SA 367e63b as the simulation baseline. No weighted ranking applies under the [frozen decision rule](../milestone-0.5.md). No Milestone 1 work or final selection before owner review.

**Browser update** — [Phase crash fixed and native memory measured](../phase-browser-memory.md). The runs below predate the fix. Phase now matches 194 of 200 browser traces.

## Hosted retest

[Full 53227157355](https://github.com/bryanjiang15/Universe-Within/actions/runs/53227157355) at 30d060b reran both unmodified pins after correcting the CPU sampler in [53211000714](../../results/fidelity/53211000714/). The latter had passed a Process object as a PID and stopped before browser replay. [Raw results](../../results/fidelity/53227157355/) and [measurements](../BENCHMARKS.md#full-run-53227157355) include the failed X1 controls. Reproduce with [these commands](../TESTING.md#m05).

| Evidence | Phase | SA |
|---|---:|---:|
| Native numbered predicates | 191/200 | 195/200 |
| Inconclusive / unsupported | 6 / 3 | 5 / 0 |
| Loaded identities | 997/1,000 | 999/1,000 |
| X1 | 6/6 | 4/6 |
| Rotated M0 games completed and replayed | 24/24 | 24/24 |
| Seeded burn and pump checks | 48/48 | 48/48 |
| Complete native to Chromium trace matches | 193/200 | 200/200 |
| Recorded offers | 2,042 | 2,606 |

Both matched 187 scenarios, Phase alone four, SA alone eight and neither one. Neither audit reported a rejected offer, mutation or replay failure. The menace menu now offers no blocks or both blockers. Both passed public bounce, Peek, Lantern and Telepathy predicates. The audit cannot establish completeness of every menu, hidden permutation invariance, stale rejection or all negative assertions.

Parity compares states, errors, actions, actors, menus, rejected proposals and replay flags. A matching rules error still counts toward parity. Phase had three partial traces (replacement01, copy14, loops01), three unsupported imports and a Chromium memory trap on replacement17. SA had two empty benchmark menus on both targets. The [performance tables](../BENCHMARKS.md#full-run-53227157355) show why SA remains attractive for simulation. Its first 1,000 fresh games used about one twelfth of Phase’s process memory.

## Reproduction and decision

[Repeat 53227356868](../../results/fidelity/53227356868/) reproduced the comparison byte for byte, all parity classifications and all 24 control traces and outcomes per engine. [Cache verification](../WORKFLOW.md#m05-cache-verification) confirmed both exact hits. The two Full workflows failed because the unmodified SA X1 executable returns 1 on the two confirmed failures. Preserve this signal.

[Focused Phase 53228018679](../../results/fidelity/53228018679/) at 603a724 reproduced the Chromium out-of-bounds memory trap with no earlier scenario in the worker. Native passed. The focused job completed successfully because it records browser exceptions as data. Reproduce with `gh workflow run rules.yml -f mode=standard -f focus=replacement17`. Inspect phase-browser.jsonl.gz and phase-parity.json. Next, run successively longer prefixes of the Test of Faith and two Shocks sequence in fresh workers to isolate the first failing action. The underlying cause remains unknown.

For Phase, require this browser replay and legal prompt coverage before reconsideration. For SA, require the deathtouch correction on a separately tested revision, both empty prompts resolved and the complete control suite rerun. Both still need reviewed expansion behavior, complete action and knowledge checks and sustained performance evidence. The measurements support continued investigation only.

## Remaining native discrepancies

Every row below refers to the [frozen scripts](../../fidelity/) at seed 42. Counts include all errors. Observed outcomes establish where to investigate. Only the X1 pair has a separately isolated engine defect.

| Candidate and script | Observation and adjudication |
|---|---|
| Phase replacement01 | Both doublers fired and the battlefield reached 12 before the requested order step. The count is right. The missing ordering choice under CR 616.1 still needs a case where order changes the outcome. |
| Phase replacement19 | Hallow prevented Shock but A stayed at 20 instead of gaining two. Inspect the prevention event and life recipient under CR 615.5. |
| Phase layers03 | The land stayed in hand at ReplacementChoice under Blood Moon. Inspect the pending choice under CR 614.12 before inferring any payment. |
| Phase layers16 | Bears stayed 2 power after Maskwood Nexus. Check Zombie membership before the Reaper bonus in layers four and seven. |
| Phase copy14 | The binding checker saw both a player and an object for Blatant Thievery. Inspect the internal opponent marker before accepting or dropping a target. Control transfer remains untested. |
| Phase loops11–13 | The importer excluded the three multiface inputs. No conclusion about upstream play. |
| SA replacement18 | Bears survived with two counters through Leyline of Punishment. Vigor should award none for damage that cannot be prevented. Isolate prevention before blaming the card script. |
| SA layers14 | Bears showed 4 instead of 0 before the opposing Archetype left. Check the flying prohibition before applying Gravitational Shift. |
| SA combat02–03 | The isolated X1 reproducer confirms the CR 704.5h defect described below. Keep the correction separate from baseline timings. |
| Both loops01 | Neither produced the mandatory draw. Phase hit the 96-step advance bound. SA returned with an item on the stack. Keep this unresolved under CR 104.4b. |

## Expansion gate

Only 29 of the 135 distinct names in the twelve expansion lists appear in any frozen setup, including basic lands. Every list lacks setup coverage for at least six names. Loading a definition or seeing it on the battlefield cannot certify legal casting, resolution or interactions. Zero lists qualify for rotated expansion matches. The 24 games per engine use the two M0 control decks only. Start with the red list, which has the fewest absent names, and require independently reviewed positive and prohibited outcomes before admitting games.

## Original interim comparison (historical)

Selection pending owner review. [Predeclared criteria](../milestone-0.5.md) and [exact pins](../../fidelity/reference.json). Freeze commits 7def334, 5fd3f48, 0f5ee74. Pool fcb2496, instrumentation 8ad52ca, adapters 043f7d5. [First hosted evaluation at 8a6f8a3](https://github.com/bryanjiang15/Universe-Within/actions/runs/53190857612).

## Evidence boundaries

The two authors cross-checked 100 cases each before execution. Treat free-text exclusions and choices as manual checks. Automated matches cover the numbered predicates only. Choose generic payments preserving later scripted colors. The Oracle export comes from Scryfall. No independent per-printing Gatherer audit. No multiplayer. All twelve new lists remain quarantined until their interactions have behavioral evidence. The 1,000 identities include controls and scenarios plus a deterministic printing-era sample, with no format-legality claim for the decks.

## Maintenance and extension

[Public GitHub API sample](../../results/fidelity/) collected January 1, 2027 by [script](../../scripts/upstream.py). Commit window Oct 3 to Jan 1 UTC capped at 100. Phase's 100 commits reach only Dec 28, with 22 linked user accounts and a leading account on 22. SA's 40 commits all have one author name (Damian Wu, checked via commit.author.name) and no linked accounts. These are proxies, not verified human counts. Four of five sampled recent merged Phase PRs show another user approving. No comparable merged SA sample. Five Phase releases Dec 26–31 versus no SA releases returned. Both histories include Claude coauthor trailers. Coauthor counts include all trailers and cannot measure authorship or quality. Latest Phase head differs from tested pin.

[Phase CI](https://github.com/phase-rs/phase/tree/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/.github/workflows) includes integration, browser, AI, deployment and release infrastructure. Its separate parser, rules, AI and browser components explain some of its size. [SA CI](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/.github/workflows/ci.yml) exercises Rust, quickstart and Python. SA's script database simplifies routine additions but a broken shared rule can still require a fork. Phase imports structured faces and exposes a playability check. Neither path guarantees behavior. The M0 license and card-data cautions still apply.

## Judgment

Greater concentration raises continuity risk for SA. Phase's faster release pace also creates integration churn. Neither architecture establishes wider verified coverage or a lower cost for new mechanics. Neither qualifies for autonomous training. SA leads the [short M0 simulation](../STANDARD.md), with no demonstrated deep-search advantage for either. Retain the separate [X1 patch](../../extensions/README.md). Do not score unresolved discrepancies or infer root causes from disagreement. For milestones 1–2 require legal prompt and replay parity, 3–4 require knowledge-consistent search, 5–6 exclude disputed games from lessons and tournament data. Do not admit autonomous deck revisions until full behavior checks pass.


## Hosted findings

[Full 53190857612](https://github.com/bryanjiang15/Universe-Within/actions/runs/53190857612) and [Quick 53200211302](https://github.com/bryanjiang15/Universe-Within/actions/runs/53200211302) at 8887893 failed overall but produced byte-identical [comparison JSON](../../results/fidelity/53190857612/comparison.json). Full also saved [native traces, card matrix and M0 browser replays](../../results/fidelity/53190857612/). Only numbered fields are compared. The first X1 launch could not distinguish cached libraries. Selecting Cargo's active artifact resolved that error. The second launch exposed a Phase harness error at blockers. Passing actual priority corrected it in 86fd299 with no changed expectation or upstream patch.

| Observed | Phase | SA |
|---|---:|---:|
| Matching predicate sets / 200 | 174 | 184 |
| Inconclusive | 23 | 16 |
| Unsupported input | 3 | 0 |
| Loaded / 1,000 | 997 | 999 |
| X1 checks | 6/6 | 4/6 |

Of 200, 163 matched on both, 11 Phase only, 21 SA only and five neither. Three Phase multiface exclusions belong to this import path. Neither the ten-case difference nor database availability establishes broader verified card behavior. Of 32 asymmetric match statuses, two (6.25%) reproduce a confirmed SA engine defect. The remainder require investigation. No valid adapter versus engine percentage for all discrepancies yet. X1 launch issues are separate.

**ENGINE_RULES_BUG** — combat02 and combat03 isolate to [one attacker and one blocker](../../extensions/README.md). After infect or wither damage from a deathtouch source, the blocker with positive toughness dies under CR 704.5h regardless of marked damage. [SA](../../results/fidelity/53200211302/sa-x1.log) retained both. [Phase rerun](https://github.com/bryanjiang15/Universe-Within/actions/runs/53204626410) passed [all six](../../results/fidelity/53204626410/phase-x1.log). The historical isolated patch passed six, with ongoing fork and retest costs. No patched timings.

**PROJECT_ADAPTER_ERROR** — SA's bounded blocker generator offers single blocks against menace in combat20. Clone rejection disqualifies this menu for general search. Generate complete legal groups and check before exposure. Phase hidden05–07 miss required knowledge predicates for peek, revealed tops and Telepathy. Investigate observation extraction and resampling before assigning upstream blame. Missing knowledge can bias play even without a leak. Both matched public bounce hidden03. Inspect simultaneous trigger ordering prompts before treating absent life changes as engine bugs.

**Recommendation** — prioritize Phase for the next correctness investigation because of X1 and support distribution. Retain SA as the simulation baseline. A validated upstream fix, full legal menus, equal information and stronger verified expansion coverage could favor SA. Neither is selected. Missing work includes automated negative assertions, discrepancy reduction, randomized testing, verified complete decks and rotated matches, independent expanded WASM parity, deeper performance workloads, sustained trials and a broader upstream issue and API history review.
