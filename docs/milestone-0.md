# Milestone 0 engine evaluation

> Historical evaluation plan. The [final owner decision](decisions/engine-selection.md) closed M0.5 and selected Phase only.

[Implementation plan](implementation-plan.md) · [Tactical fixtures](strategic-planning.md) · [Evaluation protocol](learning-and-evaluation.md)

**Decision to make** — Which engine can support the first two decks and remain practical as we add new AI players, cards and a large persistent population? Keep the choice open through the trials. Finish with a written recommendation to the project owner.

## Common setup

Freeze the two deck lists, expected traces, rules revision, agent versions, seeds, stopping conditions and performance targets before comparing results. Record the reference hardware, available cores, memory budget, browser, build flags and dependency locks. Use release builds, measure cold starts separately, warm up each workload and repeat timed runs at least three times. Publish the spread and raw counts. Keep setup effort separate from repeated work.

These candidate revisions identify the APIs to investigate. Record any change of revision and rerun affected probes. Source inspection establishes where to start. Only executed trials count as measured evidence.

| Candidate | Player integration | Card extension |
| --- | --- | --- |
| [Phase 07a94ce](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/Cargo.toml) | Inspect the [AI entry points](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/phase-ai/src/lib.rs) and [browser action API](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/engine-wasm/src/lib.rs). Check that a custom player can bypass the bundled search. | Follow a new definition through [parser input](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/phase-parser/src/card_input.rs), database export and browser loading. |
| [SA-engine 367e63b](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/Cargo.toml) | Use the [decision loop](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/examples/quickstart.rs) and [seat views](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/src/view.rs). Check every prompt that the example answers automatically. | Exercise [CardDb::add_custom_card and get](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/src/db.rs). Check compilation, execution and loading in a fresh process. |

For each trial keep the patch, commands, tests and trace IDs. Report hands-on time, build time, files touched, project versus upstream changes and engine-specific workarounds. Classify the deepest required change as configuration/data, project adapter, upstream public API extension or maintained engine fork. Show the first implementation and the marginal effort for the next change separately. Report blocked or unmeasured work explicitly.

## Trial 1 — Swap in a new AI

1. Write one engine-independent player interface. Give it the acting seat's filtered observation, staged legal choices, decision ID, search budget and access to hypothetical worlds. Keep true hidden state and live mutation private.
2. Plug in a deterministic legal player, then swap in a bounded search player through configuration. Use the same two policies on both engines. Change one seat at a time. Demonstrate a position where the second policy changes the accepted action, then switch back and reproduce the first trace.
3. Exercise mulligans, payments, targets, priority, attacks, blocks and a choice during resolution. Log every decision silently handled by the engine or a fallback. Verify that the agent can control strategic choices. Fork during a pending choice and prove that neither branch mutates the other or the live match.
4. Use a scripted planner to request a reservation and respond later. Test timeout, cancellation and stale results. Replay with a different opponent hand and unknown draw order while fixing visible information and search randomness. Compare observations, available actions, tool results and choices. Run without paid calls.
5. Demonstrate the same player contract in native and browser probes. Report code needed to swap players, add a new plan and collect accepted-action logs. Identify anything tied to the built-in AI, renderer or private APIs.

## Trial 2 — Add cards

Use original test definitions with new IDs outside the release decks. Freeze costs, wording and expected traces before implementation. Add the same three cards to each candidate through its normal loading path.

| Test card | What to exercise | Required checks |
| --- | --- | --- |
| A two-mana 2/2 creature | Routine data entry | Cast with legal mana, reject underpayment, attack and block |
| An instant that deals two damage to target creature | Targets, responses and resolution | Deal damage once, then repeat with the target removed in response and verify no damage |
| A creature whose entry lets its controller discard a card and, if they do, draw a card | Trigger, optional choice and private information | Accept and decline, test an empty hand, branch at the choice and keep the drawn card private |

Repeat from a clean build, enumerate choices through the custom AI, play the cards in a test match and replay the interactions natively and in the browser. Change one definition under a new revision and restore the prior trace using the old definition. Verify unsupported effects fail visibly before match start.

Separately identify a missing capability for the next planned card pool. Attempt a small reusable extension on an isolated branch, with a second card exercising the same mechanic. If both engines support the chosen capability, report that and choose a real gap or mark this trial unmeasured. Distinguish adding a card with existing mechanics from implementing a new rule. Track parser changes, script support, rebuilds, assets, UI and AI changes, regression failures and likely upgrade work.

## Trial 3 — Scale a persistent population

Use native headless two-player games. Keep the player registry, collections and history outside the engine. Test scaling along two independent axes.

| Experiment | Vary | Hold fixed |
| --- | --- | --- |
| Population size | 2, 100 and 1,000 persistent player profiles | Worker count, match count, decks and policy mix |
| Parallel matches | 1, 2, 4 and 8 workers where hardware permits | Profile pool, match manifest, search work and seeds |
| Cost of realistic play | Simple policy, bounded search, then bounded search with durable match logs | Player assignments, deck revisions and seeds |

Start with a smoke run. Target 1,000 completed matches per measured configuration and a 10,000-match sustained run for viable candidates within a declared resource budget. Label any shorter runs. Count attempted games, completions, failures, timeouts and exclusions separately. Do not equate registered players with simultaneous games.

- Schedule matches from a fixed manifest. Load versioned player snapshots with owned card counts, legal deck lists and distinct strategy settings. Reject an unowned card. Update one player's history and lesson version between rounds and check that other profiles are unchanged.
- Compare single-worker and parallel traces per match under deterministic work limits. Interrupt a batch, restore checkpoints and verify no duplicate results, lost updates, cross-match information leaks or changed replays. Keep updates ordered by round.
- Measure completed games/hour, decisions/second, p50/p95 decision latency, CPU utilization, peak memory, memory growth over time, storage per game, restart time and worker speedup. Show the effect of logging and search separately. Record whether workers can share immutable card data.
- Estimate time and storage for 100,000 games from the sustained rate and measured bytes/game. Show the arithmetic, hardware and assumptions. Label extrapolations and identify where throughput saturates. This tests the infrastructure for personalized agents. Learning quality needs later experiments.

## Decision and report

Apply the [implementation plan](implementation-plan.md) correctness gates first. Disqualify any candidate with unresolved required rules failures, information leaks, live-state mutation or irreproducible replay. Require a working external player and a repeatable path for adding supported cards. Compare qualifying options against the declared time and memory budgets for the intended workload. Prefer the option with less ongoing engine maintenance when both meet those budgets. Explain any tradeoff between browser integration and large-scale native use.

After implementation and testing, check in the comparison under `docs/decisions/engine-selection.md` and return a concise recommendation in chat before proceeding to Milestone 1. Include the following.

1. Recommend Phase, SA-engine or neither, identify the exact revision, explain the decisive evidence and state what would change the recommendation. If essential tests are blocked, mark the decision pending and give the smallest next test.
2. Show both candidates side by side for rules, hidden information, replay, browser behavior, effort per AI and card change, steady throughput, memory, recovery and maintenance. Separate measurements, source observations and projections.
3. Map the consequences to Milestones 1–2 (browser and matches), 3–4 (search and planning), 5–6 (learning and audit logs) and future local policies, collections and population growth. List required patches, blockers and retest costs.
4. Link the exact commands, revisions, fixture expectations, raw results, failing seeds and representative replays. Record skipped tests and limitations alongside passes. A harness-only demonstration cannot satisfy an engine test.
