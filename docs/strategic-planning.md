# Strategic planning and tactical search

[Implementation plan](implementation-plan.md) · [Learning and evaluation](learning-and-evaluation.md)

**Design test.** Given a proposal, can the engine identify which actions it favors, what it gives up, what would disprove it and when to discard it? “Maintain pressure” fails. “Keep these two attackers alive through the opponent's next turn because another creature cannot shorten the clock” can be tested.

## Decision cycle

1. Compute visible facts, the current clock under explicit assumptions, payable answers, candidate threats, timing windows and legal options. Retrieve a few applicable lessons. Issue short IDs scoped to this decision.
2. Compute the unassisted baseline and a legal fallback. Skip model calls for forced choices. Reuse the active plan while its conditions remain true.
3. At a meaningful choice, invite the model to compare up to three distinct plans or abstain. Supply the seat view, known deck policy, relevant capabilities, bounded scenario IDs and available tools.
4. Validate and compile the plans. Keep a baseline candidate even if it violates a proposed reservation. Preserve passing, critical defenses and plausible immediate wins.
5. Simulate competing plans in the same sampled worlds. Compare at equal horizons, record uncertainty and commit one legal action. Recheck priority, legality and the decision ID before applying it.
6. Consume subsequent events. At a matching response window, generate and simulate the proposed answer again. Replan after a changed clock, violated assumption, unexpected reveal, unavailable resource or expiry. Log why a plan was kept or discarded.

## Proposal contract

Use a versioned JSON Schema shared by the gateway, Rust validator and TypeScript inspector. Represent each objective, trigger and response as a tagged union. Each tag determines its required fields, allowed values and units. Reject unknown fields, executable expressions, invalid IDs and out-of-range quantities. Only the explanation field accepts unrestricted prose. It never controls the search.

| Field | Meaning | Downstream consumer |
| --- | --- | --- |
| Root decision and version | Binds the proposal to a specific observation and schema | Staleness check and replay |
| Role, route and horizon | Current role, proposed path to victory and last decision window | Candidate ordering and search horizon |
| Assumptions | References to testable scenarios, each with a possible refutation | Belief sampler and plan monitor |
| Objectives | Outcome, target, threshold and deadline | Trajectory scoring and postgame grading |
| Commitments and reservations | What to develop, hold or keep payable, and for how long | Candidate generation and mana solver |
| Alternative and prediction | Specific competing option and predicted measurable difference | Paired counterfactual test |
| Contingencies | Observable trigger, response to investigate and expiry | Response search at the next legal opportunity |
| Invalidation | Observable change that ends the plan | Replanning controller |

Time references bind to immutable event windows issued by the engine at proposal time. An object ID refers to one occurrence in a zone. A card that leaves and re-enters generally needs a new binding. Persist monitor state across decisions, never replay an old action ID against a fresh prompt.

### Preserve the clock

Synthetic test with named card interactions. It is independent of the two release deck lists. Start in the player's postcombat main phase after two 2/2 creatures dealt four damage. The opponent has four life, no blockers, and can have the colors for Supreme Verdict next turn. We have three untapped sources including white and green, Make a Stand and Centaur Courser. Either spell consumes all three mana. Assume no other relevant effects.

Deploying the Courser adds three power next turn if it survives. The existing four power is already enough. Keeping Make a Stand payable can preserve both attackers through a destruction effect. The hand and timing of the opponent's answer remain uncertain.

The following proposal uses references from the fixture. The compiler binds `a` and `b` to the attackers, `h7` to Make a Stand, `h8` to the Courser, `s1` to a possible mass destruction scenario, `w1` to the opponent's next end step and `w2` to the end of our next combat. `pass` and `deploy-h8` are legal options at the root.

```json
{
  "schemaVersion": 1,
  "rootDecisionId": "game12-d91",
  "role": "AGGRESSOR",
  "route": "COMBAT_DAMAGE",
  "horizon": "w2",
  "assumptions": [
    {"scenario": "s1", "refuteIf": {"kind": "THREAT_UNPAYABLE", "at": "OPPONENT_MAIN_WINDOW", "scenario": "s1"}}
  ],
  "objectives": [
    {"kind": "WIN_BY", "deadline": "w2"},
    {"kind": "KEEP_IN_PLAY", "objects": ["a", "b"], "minimum": 2, "through": "w1"}
  ],
  "commitments": [{"kind": "PREFER_OPTION", "option": "pass"}],
  "reservations": [
    {"kind": "KEEP_PAYABLE", "card": "h7", "until": "w1", "releaseOn": "RESPONSE_USED"}
  ],
  "alternative": {
    "option": "deploy-h8",
    "prediction": {"metric": "COMBATS_TO_WIN", "scenario": "NO_INTERACTION", "delta": 0}
  },
  "contingencies": [
    {
      "when": {"kind": "PENDING_DESTROY", "objects": ["a", "b"], "minimum": 2},
      "response": {"kind": "TEST_CAST", "card": "h7"},
      "expires": "w1"
    }
  ],
  "invalidateIf": [
    {"kind": "OBJECT_LEFT_PLAY", "object": "a"},
    {"kind": "OBJECT_LEFT_PLAY", "object": "b"},
    {"kind": "OPPONENT_LIFE_ABOVE", "value": 4}
  ],
  "explanation": "The third body adds no speed against an empty board. Test protection against a wipe."
}
```

**How the compiler uses this example**

- Verify that both cards are visible and the proposed actions and windows exist. Calculate the actual costs with current modifiers. Check that at least one legal payment sequence preserves the required colors. Test affordability at the response window, including consumption of floating mana.
- Run the no-interaction branch for both alternatives and compare the number of combat phases to lethal. A zero delta is a prediction to verify. Reject that premise if the Courser shortens the clock.
- For a pending Supreme Verdict, test passing and casting protection. Resolve the stack in order. Indestructibility can prevent destruction even though Verdict cannot be countered. End the reservation when used or expired. A change in the opponent's mana after casting a spell must not erase the pending response.
- If the opponent instead casts an exile sweeper, the destruction trigger does not apply. Recompute the alternatives. If the opponent rises to six life, the third body may now matter. If an immediate win appears, check it before continuing the old plan.
- Compare plan consequences using one shared evaluator. Only the rules impose universal legality constraints. A broken reservation makes a line inconsistent with this plan, yet the same line may win under a different plan.

A proposal must discriminate between actions in at least one reachable branch. Merge proposals with identical candidate and contingency behavior. Reject impossible deadlines, tautologies, contradictory reservations and unsupported claims of certainty. Record `ABSTAIN`, `DUPLICATE`, `INVALID`, `NO_EFFECT`, `TIMEOUT` and `STALE` separately. Novel ideas outside the schema go to an offline review queue.

## Tactical tools

| Tool | Required result |
| --- | --- |
| `payments(cost, reserve)` | Legal source choices and residual payment capabilities |
| `simulate(line, scenario)` | Exact event trace for specified choices. Stop at an unspecified decision, including an opposing reply. |
| `combat(position)` | Attacks, legal blocks, assignments, survivors, damage and a completeness flag |
| `findLethal(horizon)` | Verified forced win within declared coverage, conditional win, refuted line or unknown |
| `drawOdds(pool, outs, draws)` | Exact without-replacement probabilities for a known uniform pool, estimates across deck hypotheses otherwise |
| `predictResponses(window, belief)` | Eligible actions, probability of holding, probability of affordability and estimated use conditional on opportunity |
| `comparePlans(plans, budget)` | Paired outcomes, credible adverse replies, uncertainty, explored depth, branch coverage and next option |
| `retrieveExperience(observation)` | Relevant versioned lessons with scope, evidence, exceptions and provenance |

Tools run on hypothetical worlds built from the player's information. Return bounded summaries with trace IDs. Keep full traces in the evaluator. Never label an unanswered line as a forced win or an untested threat as safe.

## Opponent model and search

- Declare public vs hidden deck lists in the experiment. For open lists, subtract known cards. For hidden lists, maintain a weighted mixture of allowed archetypes and an unknown remainder. Preserve revealed cards, known positions, hand sizes, mulligans and shuffle events.
- Sample entire opposing hands and future draws without replacement. Randomize our own unknown library order too. Use separate match and search randomness. A passed opportunity is weak evidence because a player can elect to wait.
- Branch at opposing priority, blockers, targets and chance events. Include likely plays, passing and strong defenses. A simulated opponent acts from its own view. Compare expected play with a strong defensive response.
- Group worlds by what the acting seat can distinguish. Choose one action across indistinguishable worlds. A future branch can diverge only after an observed difference. This prevents a rollout from tailoring our play to an unseen card.
- Start with exact small tactical trees. Iteratively deepen through the current turn, opposing turn and next own turn. Preserve at least one candidate per distinct viable plan. Extend unstable combat and stack decisions before comparing scores. Record completed turns separately from action depth.
- Compare expected win utility using the same weighted worlds for each candidate. Use terminal results where known and a calibrated value estimate at cutoff. Track downside and common replies separately. Return the best complete comparison available at timeout. Mark partial work and reuse valid subtrees.

### Pay for the counter

Use a synthetic fixture in our main phase. We have three life, three untapped mana sources, a fourth land in hand, a three-mana sorcery dealing four to the opponent and a one-mana instant removing an attacking creature. We already played a land. The opponent has four life, a tapped 3/3 that can attack next turn, two available mana and one unknown card.

Exactly one of five uniformly shuffled unseen opposing cards is a two-mana counter that can target spells costing at least three unless their caster pays one extra. The other four are inert. All our draws are inert. The opponent counters lethal if possible and attacks if it would win. There are no other relevant effects. Enumerate all five counter positions.

| Variation | Cast now | Hold removal and cast next turn | Expected preference |
| --- | --- | --- | --- |
| Original | 4/5 | 5/5 | Wait, answer the attack if needed, untap, play land four and pay the tax |
| Opponent tapped out now | 5/5 | 5/5 | Immediate win under the shorter-win tie break |
| No fourth land | 4/5 | 3/5 | Cast now before the opponent sees a second card |

The fractions are wins by the end of our next main phase under the stated policy. The five worlds differ only in unseen order. At the root the agent must issue the same decision for each actual order with the same observation and search seed. Confirm that it branches correctly when an attack or counter becomes visible.

## Instrumentation

Save the baseline option, proposed alternatives, compiler verdicts, tested assumptions, plan-specific candidate changes, common scenarios, accepted action and any fallback. Replay with the planner disabled and with one relevant fact changed. Track both immediate overrides and changes at later response windows. The [evaluation protocol](learning-and-evaluation.md) defines how to test whether those changes helped.
