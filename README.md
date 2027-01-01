# MTGUniverse-JustRight

A planned browser-based Magic: The Gathering research environment for two-player constructed games with two curated 60-card decks.

**Research questions**

1. When does a language model improve on a conventional search player, and how much time and money does each improvement cost?
2. Can an agent learn from its mistakes, apply a lesson to another deck and recognize when that lesson no longer holds?

**Status** — [Milestone 0 evidence](docs/decisions/engine-selection.md) is available. Selection is pending. [Reproduce the tests](docs/TESTING.md) or read the [handoff](docs/HANDOFF.md). Milestone 0 compares Phase and SA-engine on rules correctness, custom AI integration, adding cards and running many matches with persistent players. There is no playable build yet.

**Long-term goal** — [Simulate a persistent population of AI players](docs/implementation-plan.md#persistent-population-of-ai-players). Each player builds decks from a personal card collection and develops a distinct play style through experience across matches.

[Run MTG Engine Evaluation](https://github.com/bryanjiang15/MTGUniverse-JustRight/actions/workflows/engine-evaluation.yml) · [Workflow guide](docs/WORKFLOW.md)

## Project documents

| Start here | What it covers |
| --- | --- |
| [Implementation plan](docs/implementation-plan.md) | Scope, engine selection, browser architecture, milestones and release criteria |
| [Milestone 0 trials](docs/milestone-0.md) | Hands-on engine tests, scaling benchmarks and the recommendation after testing |
| [Strategic planning](docs/strategic-planning.md) | Typed plan proposals, opponent modeling, tactical tools and worked decision tests |
| [Learning and evaluation](docs/learning-and-evaluation.md) | Postgame replay, card and deck knowledge, generalization, controlled experiments and promotion |
| [RiftUnbound review](docs/riftunbound-review.md) | Evidence behind the design, including latency, missed defenses and evaluation pitfalls |

## First experiment

Give the agent a choice between trying to win now and holding removal to survive until it can pay for a counterspell. Vary the opponent's available mana and the player's next land drop. Check whether the plan, simulated replies and accepted move change for the right reasons. Then compare the same positions with the language model disabled.

The baseline must run without a paid service. Experiments with a model must log the moves it actually influenced, including rejected proposals and fallbacks.
