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

## Reproduction

After the normal locked native builds in a clean target, run from the repository root.

```sh
extensions/run.sh sa
extensions/run.sh sa patched
extensions/run.sh phase
```

An incorrect result exits 1 after all six cases. Other errors (including an unbuilt
native library) also fail, so inspect the output. The harness links to the existing
native adapter dependencies. Set `TARGET_RELEASE` to a different release directory
if needed. The patched run builds one unoptimized SA library in a new temporary
directory under `out/` from a pinned Git archive. It checks that the patch applied,
leaves the upstream checkout untouched and reuses the locked dependency artifacts.
No patch enters normal benchmarks. These are correctness checks only.

## Source findings

* [SA keyword damage](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/src/keywords/turn.rs#L233-L239)
  places counters and records the deathtouch flag.
  [SA state-based actions](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/src/sba.rs#L54-L59)
  additionally require positive marked damage, hence the hypothesized failure.
  [nonmarked.patch](nonmarked.patch) removes just that extra condition. The existing
  zero-toughness, indestructible and flag-expiration paths remain intact. This would
  require one upstream change or a maintained fork with native and WASM rebuilds.
  One lookup in `effects/objects/exec.rs::lethally_damaged` also assumes positive marks.
  Its use outside this combat test needs a separate review.
* [Phase post-counter effect](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/engine/src/game/effects/deal_damage.rs#L2943-L2956)
  records the flag, and the [lethal test](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/engine/src/game/lethal_damage.rs#L136-L147)
  accepts the flag independently of marked damage. No source change proposed.
* The first case needs scenario setup, an SBA change on SA, plus the controls.
  The second substitutes one keyword and one name in the same fixture. No card-specific
  rule branch, grammar change or script compiler change. SA uses compiled Forge entries.
  Phase uses its public test-support scenario builder and Oracle keyword parsing.
  Fixtures cover combat from pre-placed creatures, skipping casting, color, cost,
  AI enumeration, browser execution and the full upstream regression suite. For dead
  blockers the harness reads the graveyard. It checks counters only on survivors.
