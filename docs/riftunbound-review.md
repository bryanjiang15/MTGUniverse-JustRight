# Lessons from RiftUnbound

This review covers [RiftUnbound at 5dfb75c](https://github.com/bryanjiang15/RiftUnbound/tree/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9). Its results describe the original Riftbound player. MTGUniverse needs its own baseline and controlled trials.

## Decision flow
A human command and a simulated move both run through the game controller. The AI serializes a seat's position, pre-simulates actions and can search a beam of possible turn sequences. Search uses the live rules on cloned state. It scores positions with weighted features and returns candidate lines, including intermediate choices and expected state keys. The Godot player can follow a stored line until a mismatch forces a new decision. These are good foundations for reproducible play.

With the service's default search and Reasoner settings, main-phase play can take the following path.

1. [Serialize the board](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/AI/BriefStateSerializer.gd#L14-L37), including up to 20 single-move simulations and eight lines.
2. [Scout candidates and probe risk](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/AI/AIPlayer.gd#L364-L478). The configured scout allowance is 800 ms plus 400 ms for risk. Send up to five lines to the Python Reasoner.
3. The Reasoner can ask Godot to search, deepen or simulate again. Its [investigation requirement](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/ai_agent/reasoner.py#L576-L601) generally requires a novel search or deepening before accepting a choice. Its [loop](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/ai_agent/reasoner.py#L930-L966) permits repeated model calls. The [tool budget](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/ai_agent/tool_budget.py#L10-L66) tracks engine work. Model latency and retries can consume additional wall time.
4. A verified line can finish the request. Otherwise goals or fallback can lead to another 800 ms search, 350 ms of risk work and a selector request. Actual elapsed times vary. The UI also defaults to a half-second pause before decisions. Reactive search, offline capture, local mulligan logic and heuristic fallback follow different paths.

## Evidence from the saved evaluation

The medians and totals come from the [archived decision-v2 rows](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Data/AI/Eval/runs/decision-v2/results.jsonl) and the [published report](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Data/AI/Eval/runs/decision-v2/report.md). Each profile had one attempt on each of seven hard positions.

| Recorded result | Search baseline | Reasoner |
|---|---:|---:|
| Positions passed | 4 of 7 | 4 of 7 |
| Median elapsed time | 1.51 s | 51.24 s |
| Reported p95 | 1.97 s | 182.88 s |
| Total model calls | 0 | 22 |
| Total prompt / completion tokens | 0 / 0 | 297,630 / 4,788 |

The recorded first moves matched on all seven. Both profiles failed the same three traps involving resource reservation, overcommitment and an exposed attack. The Reasoner used about **34 times the median elapsed time**. Its mean of 42,519 in the report counts [prompt tokens only](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/ai_agent/eval/runner.py#L226-L241). Including completions brings it to 43,203 per case. Pricing and cache discounts are unverified.

**Important evaluation flaw.** Five Reasoner outputs were lines. Two were goals. The [adapter](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/ai_agent/eval/adapters.py#L193-L218) grades the scout's best complete line when there is no committed line. It skips the goal-driven re-search that the live player can perform. The adapter also uses different search limits. Treat the result as a warning about cost and measurement quality. It cannot establish a general win-rate difference. The times include evaluation overhead. The current position manifest also differs from the archived run.

## Diagnostic checks at the reviewed commit

The headless suite ran on Godot 4.7.2. The project README targets 4.6. The runner reported **594/596 assertions passing**, two failed equip assertions and two additional script errors from missing `assert_ne` calls. Shutdown also emitted object and resource warnings. The [enumerator](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/AI/LegalMoveEnumerator.gd#L141-L145) offers an equip action for gear in hand. The [controller](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/GameController.gd#L1204-L1220) looks for a permanent. Both UI and search should consume the same legal action objects.

The review used seven fixtures from the pinned revision, once each with their declared search budgets, plus a separate probe of the offline player's main search and risk ranking. No model calls were made. The bare searches reported **6–265 ms** of internal search time. These selected small positions are diagnostic examples. They do not predict browser performance.

| Test | Observed choice | Engineering implication |
|---|---|---|
| Save Gust to prevent defeat vs develop safely | Discarded Gust in the danger case. Developed correctly in the safe case. Ending the danger turn ranked fifth at −9.176 versus −8.676 for the winner. | Search generated the defense and exhausted its frontier. Evaluate the opponent's next turn before pruning it. |
| Commit into a wipe vs commit with protection | The highest-scoring complete line entered the contested location in both. The offline risk selector chose incomplete lines in both. | Compare plans at equivalent horizons. Report partial searches explicitly. |
| Open vs exhausted opposing resources | Both searches picked the same contested attack at −1.88. The open case is labeled fidelity-limited by the repo. | Make replies depend on actual available resources. Grade unseen cards probabilistically. |
| Immediate win | Found a winning sequence from six points. | Preserve exact short tactical search. |

Across **28 returned lines** in the second probe, the annotations recorded zero tested threats and zero penalties. The absence of tested threats leaves the safety of these lines unknown. All seven cloned roots retained the same search key after changing the active player and priority holder together. This demonstrates an omitted distinction, without establishing that it caused a particular loss.

## Why the bot misses plans

- **Search asks a narrow question.** [TurnSearch](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/TurnSearch.gd#L139-L185) advances each candidate through [automatic passes](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/MoveSimulator.gd#L122-L187). This answers what happens if nobody interrupts. A valuable defensive line can disappear before any opponent model evaluates it.
- **Risk is added late.** [LineRiskProbe](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/LineRiskProbe.gd#L93-L155) evaluates a small catalog, replacing the [opponent's hand with one assumed card](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/LineRiskProbe.gd#L410-L421). Marginal penalties cannot capture a bluff, competing uses of mana, or a removal spell followed by a second response. The separate [multi-turn rollout](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/OutcomeRollout.gd#L342-L356) explicitly uses oracle information. Keep that capability for debugging.
- **A score summary doubles as identity.** The [snapshot](https://github.com/bryanjiang15/RiftUnbound/blob/5dfb75c43f0fb3b3f91fd151e8b23b72722fabc9/Scripts/Game/ScoreModel.gd#L66-L93) omits phase, priority, stack contents and exact own-hand identities. Search may merge distinct states, and replay may miss changes. Repeated controller cloning and JSON serialization also add work per branch.
- **Performance and quality need separate fixes.** Budget model calls separately and test the same agent with planning disabled. Improve play by expanding opposing replies, preserving distinct plans and learning which resulting positions win. A faster version of the current scorer would still discard Gust.
