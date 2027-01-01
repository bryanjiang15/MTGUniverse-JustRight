# M0.5 interim comparison

Selection pending owner review. [Predeclared criteria](../milestone-0.5.md) and [exact pins](../../fidelity/reference.json). Freeze commits 7def334, 5fd3f48, 0f5ee74. Pool fcb2496, instrumentation 8ad52ca, adapters 043f7d5. [First hosted evaluation at 8a6f8a3](https://github.com/bryanjiang15/Universe-Within/actions/runs/53190857612).

## Evidence boundaries

The two authors cross-checked 100 cases each before execution. Treat free-text exclusions and choices as manual checks. Automated matches cover the numbered predicates only. Choose generic payments preserving later scripted colors. The Oracle export comes from Scryfall. No independent per-printing Gatherer audit. No multiplayer. All twelve new lists remain quarantined until their interactions have behavioral evidence. The 1,000 identities include controls and scenarios plus a deterministic printing-era sample, with no format-legality claim for the decks.

## Maintenance and extension

[Public GitHub API sample](../../results/fidelity/) collected January 1, 2027 by [script](../../scripts/upstream.py). Commit window Oct 3 to Jan 1 UTC capped at 100. Phase's 100 commits reach only Dec 28, with 22 linked user accounts and a leading account on 22. SA's 40 commits all have one author name (Damian Wu, checked via commit.author.name) and no linked accounts. These are proxies, not verified human counts. Four of five sampled recent merged Phase PRs show another user approving. No comparable merged SA sample. Five Phase releases Dec 26–31 versus no SA releases returned. Both histories include Claude coauthor trailers. Coauthor counts include all trailers and cannot measure authorship or quality. Latest Phase head differs from tested pin.

[Phase CI](https://github.com/phase-rs/phase/tree/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/.github/workflows) includes integration, browser, AI, deployment and release infrastructure. Its separate parser, rules, AI and browser components explain some of its size. [SA CI](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/.github/workflows/ci.yml) exercises Rust, quickstart and Python. SA's script database simplifies routine additions but a broken shared rule can still require a fork. Phase imports structured faces and exposes a playability check. Neither path guarantees behavior. The M0 license and card-data cautions still apply.

## Judgment

Greater concentration raises continuity risk for SA. Phase's faster release pace also creates integration churn. Neither architecture establishes wider verified coverage or a lower cost for new mechanics. Neither qualifies for autonomous training. SA leads the [short M0 simulation](../STANDARD.md), with no demonstrated deep-search advantage for either. Retain the separate [X1 patch](../../extensions/README.md). Do not score unresolved discrepancies or infer root causes from disagreement. For milestones 1–2 require legal prompt and replay parity, 3–4 require knowledge-consistent search, 5–6 exclude disputed games from lessons and tournament data. Do not admit autonomous deck revisions until full behavior checks pass.
