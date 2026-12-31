# M0 v1, fixed before scoring
[Comprehensive Rules, 2026-11-06](https://media.wizards.com/2026/downloads/MagicCompRules%2020261106.txt).
Open lists in decks.tsv, columns seat (red 0, UW 1), count and exact English name as stable
ID under list v1. Best of one, 20 life, two players, no sideboards. Check payment for
Counterspell UU versus Negate 1U and Day of Judgment 2WW. Require legal mulligans, land limits,
priority after casting, consecutive passes resolving only the top object, response
windows, summoning sickness, blocks, lethal damage and empty-library loss.
Synthetic expected tax and sweeper branches are frozen in strategic-planning.md at af52a02.

* M0-01 Cinder Scout {1}{R} Creature — Goblin 2/2. Reject one mana, cast with two incl. red,
  enter, attack next turn for two unblocked, trade with another 2/2 if blocked. v2 changes to
  3/2. Reverting to v1 should restore the trace.
* M0-02 Cinder Arc {R} Instant. Cinder Arc deals 2 damage to target creature.
  Kill Scout once. With Unsummon above it, bounce first and do no damage.
* M0-03 Cinder Broker {1}{R} Creature — Goblin 1/1. When Cinder Broker enters, you may
  discard a card. If you do, draw a card. Fork at trigger choice, accept (one discarded,
  one private draw), decline (neither) and test empty hand (neither).
* NEG Cloudweave, an undefined keyword. Fail before play. No custom cards in release lists.

Reference VM Intel Xeon Platinum 8573C, 3 visible vCPU, 2 CPU quota, 8 GiB.
Rust 1.101.0 x86_64 and wasm32-unknown-unknown, release opt 2, 32 units, headless
Chromium 156. Warm each workload, three independent repeats. Smoke and replay seed 1,
scale seeds 1..1000 per cell, 1..10000 sustained for viable candidates. Same numbered
seeds, native shuffles may differ. Simple v1 prefers productive plays then combat over passing.
Search v1 tests up to four actions and a bounded reply in one seat-consistent world
(search seed 73, independent of game). Compare both simple, seat 0 search and search with
durable logs. Max 2048 prompts per game. Report errors and cap separately.
Target p95 under 20 ms forced, 250 ms routine, 1500 ms complex, 2 s local deadline.
Target 100k logged games within 24 h, 4 GiB steady RSS, 10 GiB logs. M0 measurement
budget 60 s per native cell per repeat, 10 min sustained per candidate, shorten to matched
seed prefixes for expensive or failing configurations. 1 and 2 workers under quota.
No paid calls. Disqualify unresolved correctness, isolation and replay failures before speed.
