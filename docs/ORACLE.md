# M0 v1 independent expectations

Run `python3 fixtures/oracle.py` for 21 JSON lines, including every tax world and both
sweeper lines. They describe expected events and check the arithmetic in the frozen
[protocol](../fixtures/protocol.md). They are **reference only**. They exercise neither
engine. A branch or prompt still requires a corresponding adapter trace to count as tested.

## Sources and scope

* [Comprehensive Rules effective 2026-11-06](https://media.wizards.com/2026/downloads/MagicCompRules%2020261106.txt),
  downloaded SHA-256 `524f5195a1e5f54bb13c735edf399ac717a4458e2713f398d1a3e6877186b829`.
  The references below use this revision.
* I checked all 22 English names in [decks.tsv](../fixtures/decks.tsv) and the four named
  tactical cards against [Scryfall's exact name endpoint](https://scryfall.com/docs/api/cards/named).
  `python3 fixtures/oracle.py --online` reproduced the recorded fingerprint of names,
  Oracle IDs, costs, power, toughness, types and rules text. The live lookup is optional.
  A changed digest calls for a card-by-card review, even if only reminder text changed.
  The pinned SA scripts agree on the printed facts for the 22 deck cards. This source check
  cannot establish whether executable abilities match. Cinder definitions are project originals.
* Assume two players, ordinary damage, no unlisted replacement or prevention effects.
  Check constructed size and copies under 100.2a. These are open research lists without
  an assertion of legality in any sanctioned format. The red split is 22/24/14 and UW
  is 26/12/22 for lands, creatures and other spells. Both start at 20 with seven cards.
  For one mulligan redraw seven, then bottom one. The starting player skips the first
  draw step (103.4–5, 103.8a).

## Rules cases

| Case | Expected observation and reference |
|---|---|
| Mana | One land play each own turn, no floating mana across phases or steps. UW pays for Negate but fails Counterspell. UUUW fails Day of Judgment. Spending 1W on Revitalize from UUW cannot preserve UU, while UUWW allows it. See 305.2, 305.6, 106.4, 107.4a–b, 601.2f–h. |
| Priority | A casts Shock targeting B at two life, A retains priority, A passes. If B passes, Shock resolves and B loses. Alternatively B casts Negate, B passes, A passes. Negate resolves, Shock is countered, B remains at two and A gets priority. Without an effect removing a lower spell, each further resolution needs fresh passes. Empty-stack passes end the step or phase. See 117.3b–d, 117.4–5, 405.2, 701.6a, 704.5a. |
| Target restrictions | Lava Spike cannot target a creature. Negate cannot target a creature spell. Counterspell can. Arc must target a creature. Reject illegal announcements with no lasting spell or payment in these cases (601.2c,e, 734.1). |
| M0-01 | One red or two blue mana cannot pay 1R. With RU, resolve Scout in the active player's main phase. No attack that turn. After untapping next turn, attack and tap. Unblocked from 20 leaves 18, or 17 for v2. Block another vanilla 2/2 with v1 and both die simultaneously, defending player takes zero. A new untapped Scout can block. Raging Goblin has haste. A ground Scout cannot block Air Elemental. See 302.1, 302.6, 508.1f, 509.1a, 510.1–2, 702.9b, 702.10b, 704.5g. |
| M0-02 | Arc marks two once, destroying Scout as a state-based action. If Unsummon resolves first, return Scout to hand and give the active player priority. After fresh passes Arc has no legal target and goes to the graveyard without resolving. A later re-entry creates a new object. See 120.3e, 400.7, 608.2b, 704.5g. |
| M0-03 | Broker enters. Its ability goes on the stack even if the hand is empty. Choose on resolution, without intervening priority. If accepted, discard one to the public graveyard, then draw one privately. Declining or having no card leaves both counts unchanged. Drawn identity and library order stay hidden from the opponent. See 117.2e, 118.3, 118.12, 121.1, 400.2, 401.2, 402.3, 603.2–3, 603.5, 603.6a, 608.2c–d, 701.9a. |
| Terminal | Drawing the final card succeeds. An attempted draw from an empty library causes loss at the next check, as does life at zero or below. The remaining player wins (104.2a, 117.5, 704.5a–b). |
| Cloudweave | Fail before starting the match. This is a project validation requirement. A parser silently dropping the keyword fails it. |

## Synthetic tactics

[Tax counter](strategic-planning.md#pay-for-the-counter) uses five equiprobable counter slots.
With three sources, casting now loses only to slot zero if the opponent can pay. Waiting
retains one mana for removal after attackers are declared (508.2). The opponent sees
slots zero and one by the next attempt. A fourth source pays the tax on resolution.
The counter cannot target the one-mana removal. See 117.1a, 118.3, 305.2, 701.6a.
Expected wins by the horizon are 4 vs 5, 5 vs 5 and 4 vs 3, with immediate wins breaking
ties. The root policy compares all five before choosing. An actual hidden order must never
select a different root action.

[Sweeper](strategic-planning.md#preserve-the-clock) compares holding 2W with spending 2G.
Four unblocked damage already wins at four life. At six, deploying the third creature
shortens the unopposed clock, invalidating the premise. When Verdict is pending,
answer with Stand and resolve it first. Verdict still resolves but cannot destroy the
protected pair. The boost expires before the next attack (611.2c, 702.12b, 514.2).
Passing instead leaves zero attackers. Casting Stand after destruction is too late.
Casting Verdict in response to Stand is illegal under ordinary sorcery timing (307.1).
Sunfall exiles even protected attackers (701.13a). The reference counts surviving
attacking power only and omits the unrelated Incubator.
