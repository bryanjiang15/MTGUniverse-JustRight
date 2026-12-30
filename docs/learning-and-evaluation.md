# Learning and evaluation

[Implementation plan](implementation-plan.md) · [Strategic planning](strategic-planning.md)

Measure two effects separately. **Planning** changes a decision with a fixed agent. **Learning** changes how a later version performs on unseen decisions. A convincing explanation, a lucky win or a larger collection of memories cannot establish either effect.

## What to record

Store append-only records keyed by experiment, match, seat and decision. Keep private match reconstruction separate from the data exposed to players, models and retrieval.

| Record | Required fields |
| --- | --- |
| Run manifest | Code and engine revision, supported card data, deck versions, visibility policy, variant, model and prompt versions, evaluator, knowledge snapshot, seed groups, hardware, budgets and split |
| Match | Deck assignments, starting player, mulligans, private seed, ordered engine events, accepted actions, result and stop reason |
| Decision | Historical seat observation, legal options, known cards, timing, baseline, candidate plans, compiler verdicts, scenarios, tool results, predicted replies, selected and accepted option, fallback and active lesson IDs |
| Cost | Wall time by stage, model calls including retries, cached and uncached input tokens, output tokens, price version, search work, completed horizon and deadline status |
| Review | Position ID, proposed alternative, evidence available at the time, observed consequence, paired counterfactual result, uncertainty, failure category and review status |
| Lesson | Scope and versions, conditions, exceptions, recommendation, supporting and conflicting positions, confidence interval, owner version, status and supersession history |

Use separate random streams for match events, hidden-world sampling and policy exploration. Save model outputs for replay when inference is nondeterministic. Keep only concise proposals and evidence needed to audit the decision. Redact credentials, player identifiers and unrevealed information from exports. Use a fixed retention policy for model inputs.

## Postgame process

1. **Select decisions.** Prioritize missed lethal, large estimated value swings, expensive disagreements, surprises, repeated mistakes and invalid plans. Sample some ordinary decisions and wins too. Identify failures in candidate generation, ranking, belief calibration, timing, tool use and execution separately.
2. **Reconstruct the decision.** Restore the exact state for rules debugging. Rebuild the original seat's information for judging strategy. The reviewer may see the outcome, but the player and the proposed alternative must use only evidence available then.
3. **Test alternatives.** Replay the actual action and the best credible alternatives in paired hypothetical worlds, with the same opponent policy, search budget and continuation evaluator. Allow the opponent to adapt to changed plays. Evaluate delayed consequences through comparable horizons. Record the difference in expected win utility and its uncertainty. Label inconclusive cases.
4. **Propose a narrow lesson.** Bind exact card definitions, deck version, opposing evidence, critical timing and the failure mode. Include exceptions and a counterexample that should reverse or suppress the recommendation. Require references to real replay and test IDs in production.
5. **Verify independently.** Rules claims need engine fixtures checked against the rules reference. Strategic claims need multiple independent positions, adverse cases and held-out matches. Use a stronger search or human review for disputed examples to avoid grading the same heuristic against itself.
6. **Publish or reject.** Stage validated lessons in a candidate agent, run the tournament and compare with the frozen incumbent. A failed lesson stays searchable for analysis with its failure reason. Freeze the deployed knowledge snapshot for each match.

## Example — from a card interaction to a strategy

Use the [postcombat position](strategic-planning.md#preserve-the-clock). A player casts Centaur Courser and loses the board to Supreme Verdict. The loss justifies investigation. The alternative might still have been worse against a different range of replies.

| Scope | Proposed knowledge | Evidence needed |
| --- | --- | --- |
| One decision | Preserve Make a Stand through the next opposing main phase in this position | Reconstruct the payment and compare both lines under the original belief |
| Card pair | Indestructibility granted before Supreme Verdict resolves can prevent destruction | Resolve both stack orders and compare affected creatures with a no-protection control |
| Deck and matchup | In this version of the creature deck against this control list, test holding protection when another body does not accelerate lethal | Vary life totals, mana, blockers, counter availability, card counts and opponent policies |
| Capability | Consider a team protection response against destruction if it preserves the clock | Substitute cards such as Heroic Intervention and Wrath of God. Verify actual targets, costs, timing and duration. |
| Wider principle | Compare incremental clock gain with the value of keeping a response payable | Test unfamiliar decks and cards, including situations where developing is correct |

A capability record comes from reviewed card definitions and verified engine behavior. Account for conditional effects and the current state. A shared keyword alone is insufficient. Sunfall exiles creatures and Languish lowers toughness. Team indestructibility alone does not solve either threat. A creature that shortens the clock is a separate strategic counterexample.

An illustrative candidate record follows. The references are examples. No supporting results have been claimed.

```json
{
  "id": "reserve-protection-v1",
  "status": "HYPOTHESIS",
  "scope": {
    "deck": "fixture-gw-v1",
    "opponent": "fixture-uw-v1",
    "answer": "Make a Stand",
    "threat": "Supreme Verdict"
  },
  "whenAll": [
    {"kind": "PAYABLE_ANSWER"},
    {"kind": "CREDIBLE_THREAT", "window": "NEXT_OPPONENT_MAIN"},
    {"kind": "DEPLOYMENT_CLOCK_GAIN", "equals": 0},
    {"kind": "PROTECTION_PRESERVES_NEXT_COMBAT_LETHAL"}
  ],
  "unlessAny": [
    {"kind": "IMMEDIATE_WIN_AVAILABLE"},
    {"kind": "ANSWER_INEFFECTIVE"},
    {"kind": "MUST_DEVELOP_TO_SURVIVE"}
  ],
  "recommendation": {"kind": "COMPARE_RESERVATION_WITH_DEPLOYMENT"},
  "evidence": {"supporting": [], "contradicting": [], "heldOutDelta": null}
}
```

Keep each generalization as a new version linked to its parent. Broaden one dimension at a time. Test new cards in the same role, then new lists, then new archetypes. Keep the narrower version when transfer fails. With two release decks, evidence for cross-archetype transfer will be limited. Use separate fixtures and leave broader claims unvalidated until held-out deck families exist.

## Runtime memory and training

- Keep per-game observations and inferred opponent tendencies in the session. Store exact interactions as tested facts, conditional strategy as compiled predicates, and historical examples in a filtered index.
- At a decision, filter active lessons by engine and card versions, timing, capabilities and matchup. Evaluate exceptions first. Retrieve only the most relevant examples within a fixed token cap. Map advice to candidate generation or search ordering. Never let a memory force a play or bypass legality.
- Score each lesson's contribution with it enabled and disabled. Track conflicts, age and calibration. Quarantine stale records after rules, deck or model changes. Split training and evaluation before building retrieval indexes.
- Start from an interpretable evaluator. Fit a regularized win-probability model on seat-visible features from training games, with game stage and matchup as features. Compare calibration and playing strength with the fixed heuristic. Try more complex models only after showing a gain. Keep opponent prediction, plan retrieval and board evaluation independently switchable.
- Use local self-play for volume. Spend model calls on selected decisions and review. Consider distilling verified plans into a smaller policy later. Model weights, prompts, lesson sets and opponent estimates have separate version IDs.

## Controlled comparisons

Keep the same rules engine, legal actions, seat visibility and evaluation harness across variants. Freeze a reference search player. Use Phase's player if it meets the fairness checks and the selected adapter supports it. Otherwise use the project search baseline. Keep cross-engine comparisons in a separate report.

Start with A and D on the same tactical positions. Search selects the move in both configurations. The planner can propose strategies and request bounded calculations. Record whether each proposal changed the accepted move immediately or at a later decision before expanding paid trials.

| Agent | Configuration | Question |
| --- | --- | --- |
| A | Frozen conventional search | How strong is the reference? |
| D | A plus a persistent typed LLM planner | Does strategic guidance improve search? |
| E | D plus verified lesson retrieval | Does experience improve the planner? |
| F | E plus a trained value estimator | Does a learned evaluator improve the combined agent? |
| G | A plus the same trained estimator | How much improvement is available without LLM calls? |

Use D versus A for planning, E versus D for memory, F versus E for training and G versus A for training without planning. To isolate the planner with a trained evaluator, run F with memory off versus G. Include a control that uses scripted plans under the same compiler and search budget. Exclude the offline shadow baseline from player latency only when it cannot influence the move. Report its cost separately.

### Match protocol

1. Group games by seed, originating position and related variants before splitting train, validation and sealed evaluation sets. No fitting, lesson generation, retrieval or prompt tuning on sealed games. Refresh the sealed set after a promotion decision.
2. For each seed, play both assignments of agents to decks with each deck on the play. Keep deck draws paired where possible and log divergence. Include mirrors, frozen historical versions and multiple opponent policies. Score wins as 1, draws as 0.5 and losses as 0. Report timeouts, failures and excluded runs explicitly.
3. Run a fixed-work study for reproducible search and a common wall-time study for practical play. Separately report any unrestricted quality runs. Enforce a spend cap and count all calls, retries and fallbacks. Start with small pilots, estimate variance and predeclare the primary comparison and sample size before the sealed test.
4. Estimate differences with paired confidence intervals resampled over independent seed groups. Many continuations of one position still represent one position. Break results down by deck, seat, starting player, decision type and budget.
5. At fixed training checkpoints, challenge the same frozen opponents on validation positions. Plot improvement against training games and cumulative spend. Reserve fresh sealed trials for promotion. Preserve negative results.

### Measures and promotion

| Area | Metrics |
| --- | --- |
| Strength | Paired game score, uncertainty, matchup and play/draw breakdown, performance against previous versions |
| Tactics | Missed forced wins, avoidable losses, candidate recall, ranking errors and response coverage |
| Plan impact | Validity, abstentions, duplicate and no-effect rates, immediate and delayed overrides, estimated benefit or harm under paired replay |
| Prediction | Brier score and calibration for observed replies. Grade hidden-hand predictions only when postgame ground truth exists. |
| Learning | Held-out value change, transfer to unseen cards, regression rate, improvement per training game and per unit of spend |
| Operations | p50/p95/p99 time, completed depth, calls, input and output tokens, cost per game, deadline misses, fallback and stale responses |

Proposed promotion rule for a strength release against the incumbent in direct paired play: predeclare the comparison, require a lower 95% confidence bound above 50% game score, pass rules and hidden-information checks, and meet the agreed latency and cost limits. Predefine tolerable matchup regressions before inspecting results. Treat ambiguous gains as inconclusive. For a cost-saving release, predeclare a non-inferiority margin and required savings separately.

Promote the complete versioned bundle only after those checks. Retain the previous bundle for rollback and rerun the affected fixtures after any rollback. Keep experimental agents available for research even when they fail the production gate.
