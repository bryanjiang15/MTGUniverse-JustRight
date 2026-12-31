# M0-X1 • Non-marked damage from sources with deathtouch

Proposed combat expansion for future tactical tests, separate from both curated decks.
This interaction tests an engine rule shared across cards, independent of supporting each
keyword alone. The cards and checks below were fixed on the isolated `m0-extension`
branch before executing the probes. No images, UI changes, AI logic or paid calls.

| ID | Original card | Text |
| --- | --- | --- |
| X1a | Ash Needle, {1}{B}, Creature — Insect, 1/1 | Wither, deathtouch |
| X1b | Blight Needle, {1}{B}, Creature — Insect, 1/1 | Infect, deathtouch |

Turn 2, seed 42, both players at 20. Place the attacker on the battlefield ready to attack.
Attack seat 1 and block with a vanilla 3/3. Pass priority through combat damage.
The attacker dies. The blocker receives one -1/-1 counter and no marked damage.
Its remaining toughness is positive. **It must die** when the damage source has deathtouch.
Repeat each case without deathtouch and separately with an indestructible blocker.
Both controls must leave the blocker on the battlefield with one counter, no damage marked.
See [Comprehensive Rules](../docs/ORACLE.md) 120.3d, 510.2, 702.2b, 702.12b, 702.80a,
702.90c and 704.5h. In particular 704.5h tests damage *dealt* since the last check,
independent of the *marked* damage threshold in 704.5g.
