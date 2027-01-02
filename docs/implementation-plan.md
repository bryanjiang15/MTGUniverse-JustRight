# Implementation plan

[Project overview](../README.md) · [Planner contract](strategic-planning.md) · [Learning and experiments](learning-and-evaluation.md)

## Goals and decisions

Build a web environment where a human can play against an agent, two agents can play each other, and a researcher can replay a decision and test a different plan. The two primary outcomes are the incremental value of LLM decisions and measurable improvement across games.

| Decision | Status |
| --- | --- |
| Two-player constructed with two curated 60-card decks | Confirmed first release |
| Browser play, headless experiments, multi-turn reasoning and learning from logged decisions | Core requirements |
| Existing Rust engine with WebAssembly support | Confirmed |
| Rules engine | Phase only. |
| Red pressure vs blue–white control, best of one, 20 starting life | Proposed starting matchup. Exact lists still need selection. |
| Model provider, model size, spend cap and training cadence | Experimental settings, recorded per run |

Defer multiplayer formats, ranked play, accounts, drafting, sideboards and open-ended deck imports. Version each deck, card definition, rules reference and test fixture. Publish a supported-interactions matrix. Reject unsupported decks before starting a game.

## Milestones 0 and 0.5 — complete

The [final engine decision](decisions/engine-selection.md) establishes one
Phase integration for native and browser targets. Preserve pinned builds,
independent rules expectations and private replay isolation. Validate deck
interactions, legal decisions, hidden information, branch safety and
performance before relying on them. Review licenses for engine code, data
and artwork separately before distribution.

## System boundaries

| Component | Owns | Contract |
| --- | --- | --- |
| Web table | TypeScript, React, hand, board, stack, prompts, priority stops and replay | Displays a filtered view. Submits an engine-issued option with a decision ID. |
| Match worker | Authoritative rules, random events, ordered history, legality | Returns events and the next decision. Rejects illegal or stale actions without mutation. |
| Agent worker | Seat observation, opponent beliefs, candidate generation, search, active plan and fallback | Returns one proposed legal action plus evidence. Runs hypothetical branches inside Rust/WASM. |
| Optional model gateway | Model access, structured outputs, redaction, cost ceilings, cancellation | Accepts a bounded seat-visible request. Credentials stay on the server. No access to live mutation. |
| Native arena | Seeded games, agent versions, paired matches, experiment manifests | Exercises the same player and action acceptance path as the browser. |
| Analysis service | Decision records, counterfactual replay, retrieval, training and promotion | Reads versioned logs. Publishes validated artifacts for later games. |

Start with local browser storage for saves and a file-backed database for experiments. Keep per-node simulation inside the engine. Cross the worker boundary once per decision or bounded tool batch. A local browser is a research environment. Move authoritative state to a server before offering competitive remote play.

### Adapter contract

These are proposed project interfaces. Map each to the selected engine's actual API.

| Operation | Required behavior |
| --- | --- |
| `start(decks, seed, revision)` | Construct the private match. Keep future randomness private. |
| `observe(seat)` | Return public history, the seat's private information and legally known cards only. |
| `decision()` and `legalOptions(partial)` | Expose the acting seat, decision ID and staged legal choices for targets, costs, blocks and prompts. |
| `apply(decisionId, optionId)` | Validate against the current decision, resolve deterministic work and stop at the next choice or game end. |
| `sampleWorld(observation, belief, seed)` | Construct a hypothetical state consistent with the observer's knowledge. Never seed it with the real match's unknown order. |
| `fork(world)` and `replay(trace)` | Branch independently and reconstruct a decision from pinned versions and accepted choices. |

Keep three identifiers separate. A **match revision** rejects stale inputs. A **simulation key** distinguishes complete states including active player, step, priority, passes, stack, pending choices, ordered zones and random state. An **observation key** identifies histories indistinguishable to a seat. Scope cached strategic results to that observation, belief version, policy and remaining horizon. Keep the private replay separate from any seat-visible export.

## Delivery sequence

Each milestone ends with a reproducible demonstration. Check in the scenario, expected result and actual measurements alongside the relevant implementation.

| Milestone | Deliverable | Exit condition |
| --- | --- | --- |
| 1 · Browser decision | Implement the Phase adapter, worker protocol, an interactive position, stack viewer and branch replay. | Native and WASM replay the same accepted actions. The human can inspect costs, pass priority, respond and restore the position. |
| 2 · Full matches | Opening hands, mulligans, deck validation, both decks, a legal greedy opponent, local saves and headless play. | Human versus bot and bot versus bot finish from shuffle to result. Rejected inputs, stuck prompts and no-progress loops have regression tests. |
| 3 · Search baseline | Add payment, combat and lethal solvers, hidden-world sampling, opponent replies, time limits and a fixed baseline policy. | Exact small trees match hand-checked traces. Swapping unknown cards with fixed observation and search seed leaves choices and exposed tool results unchanged. |
| 4 · Strategic planning | Add a persistent typed LLM planner to the search baseline. Keep tactical tools available to search and the planner. Record plan acceptance, candidate changes, cost and the final action. | Replay the same positions with the planner enabled (D) and disabled (A) under equal search budgets. Generic, invalid, timed-out and stale proposals fall back safely. |
| 5 · Reflection and learning | Add decision replay, scoped lessons, retrieval, a trained value estimator and a versioned evaluation tournament. | One lesson passes supporting and opposing tests. Show a failed promotion and rollback as well as a reproducible comparison to an earlier agent. |
| 6 · Research dashboard | Compare trajectories, decision overrides, learning curves, forecast calibration and spend per match. | Reproduce an agent comparison from its manifest and trace a reported improvement to the affected moves. |

## Persistent population of AI players

**Long-term goal** — Simulate a large community of AI players across many two-player matches. Each player owns a collection, builds decks from it and develops a recognizable strategy through experience. Track how the field changes as players adapt to opponents and revise their decks. Keep the two curated decks for the first release and as a permanent control.

### What persists between games

- Give each player a stable ID independent of seat, deck and model version. Record owned card counts and versioned deck lists. Check both inventory and supported interactions before each match.
- Share the rules engine, verified card facts and a base policy. Keep each player's match history, validated strategy lessons, opponent estimates and learned preferences separate. Players can use only information they could observe. Freeze the player snapshot for a match and apply reviewed updates between matches.
- Record the player, collection, deck and policy versions in the private match manifest. Replaying an earlier match must still work after a player changes decks or learns a new lesson.

### First population experiment

1. Start two copies of the same player with the same deck. Give one more practice against opponents with sweepers and the other more practice against fast creature decks. Keep training budgets equal.
2. Test both on identical unseen positions with the same visible information and search budget. Measure how often each commits another creature, holds protection or spends removal early when both choices are viable. Compare against their starting versions and repeat across seeds. Swap the learned profiles to check whether the behavior follows the experience.
3. Give the players different collections and allow deck revisions. Check that they cannot use unowned copies. Report deck choices separately from play decisions and repeat the common-deck test. Track playing strength alongside differences in style.

### Scaling the experiment

Use the native arena for batch games. Test whether a compact local policy can reproduce the [LLM-assisted player's decisions](learning-and-evaluation.md#controlled-comparisons) while using the same player's lessons, plan checks and tactical search. Train on seat-visible examples of accepted moves and plan changes. Sample unfamiliar positions reached by the local policy for later teacher review. Keep batch play runnable with no language model calls.

Before substituting local games for teacher games, compare non-forced decisions, responses on later turns and whole-game patterns against repeated runs of the same teacher on held-out scenarios. Break results down by player and matchup. Report games per hour and total model cost, including offline review. Similar win rates alone cannot establish similar play.

## Cost and responsiveness

The local baseline and batch self-play must work with zero paid calls. Initial p95 targets for local play on a documented reference laptop are 20 ms for forced actions, 250 ms for routine choices and 1.5 s for complex positions. Set a 2 s local deadline with time reserved to return a legal fallback. These are targets awaiting measurement.

Measure model-assisted play separately. Set limits per request, decision, game and experiment for wall time, tokens, calls and spend. Stop on the first limit. Run local search while awaiting a model. Ignore late responses after the decision changes. Keep AI thinking time separate from optional display pacing. Long-running offline experiments must label their budgets explicitly.

## Release checks

- [ ] No unsupported card silently resolves as a no-op. Every offered action applies to a copy of its originating state.
- [ ] Illegal inputs and speculative searches leave the live state unchanged. No stale commits or hidden-information leaks in the regression suite.
- [ ] All shipped agent configurations log the action the rules engine accepted, including fallbacks.
- [ ] Results separate decision quality, game strength, latency and cost. Publish negative and inconclusive findings.
- [ ] The baseline, prompts, model versions, memory snapshot, evaluator and test split are reproducible or explicitly marked unavailable.

See the [RiftUnbound review](riftunbound-review.md) for the failures these checks address.
