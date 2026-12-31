# SA-engine probe

This crate targets [367e63b](https://github.com/smallchao/SA-engine/tree/367e63b561c61f12df84745c693f7209cba7f8ff).
Use the commands below from the repository root with the pinned checkout in place.

```sh
scripts/build.sh sa native
cargo test --release --locked --manifest-path sa/Cargo.toml --lib -- --nocapture
printf 'fixtures 1 0\nmicro 1 0\ngame 1 0\ngame 1 1\n' | sa/target/release/sa-probe
scripts/build.sh sa web
```

## Boundaries

* [build.rs](build.rs) embeds only the pinned upstream scripts for the two decks and
  named tactical cards. The [original cards](cards/) enter through
  `CardDb::add_custom_card` and compile on `get`. Replacing the Scout text before
  parsing exercises a data-only revision at runtime. Shipping changed embedded
  input requires rebuilding this adapter and the WASM package. A runtime script
  stream would not need that packaging step. There is no art or UI dependency.
* [Game](src/lib.rs) holds the authoritative SA state. Actors receive a serialized
  `view_for`, local indices and labels. Priority actions come from `legal_actions`.
  Cast options carry targets and use automatic payment unless sources are activated
  first. The adapter lists keep and redraw, every single bottom card, attack none,
  singles and all, no blocks, single blocks and one spread assignment. Larger
  mulligan bottom sets and forced multi-card discards use the first set. Damage
  allocation uses the engine suggestion. An unhandled prompt ends the probe as
  stuck. This is a bounded menu for these lists, with no claim of exhaustive
  enumeration for arbitrary combinations, targets or costs. Recomputing the
  legal menu at acceptance is included in timing.
* Immutable `Arc<CardDef>` lists initialize once per process or worker. A new
  `Game` creates its own objects, RNG and events. SA uses copy-on-write object
  records. Python arena processes each load their own definitions.
* Search branches have private cloned state. Upstream
  [determinized](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/crates/mtg-engine/src/knowledge.rs#L274)
  shuffles an opponent's unknown pool in its current order. The adapter sorts
  unknown slots' contents before drawing a seeded permutation, includes both
  libraries and resets future randomness. It preserves known slots and labels
  hypothetical spells by hand slot. This relies on open lists and the frozen
  mechanics. No samples are offered during mulligan, suspended payment or card
  choices. A rollout from a saved internal continuation could restore private
  state. The Broker fork tests actual independent private branches there.
* [Trials](src/trials.rs) start from legal deck play or explicit scenario positions.
  Scripted policies select offered actions, record events and replay accepted
  indices through the adapter on a second state. They compare the next acting
  view, options and terminal result. Trace fields separated by slashes are
  seat, local index and accepted label. The tax and sweeper scripts test
  specified alternatives against actual engine replies. They do not establish
  that a shallow policy discovers those plans independently.

The [upstream NOTICE](https://github.com/smallchao/SA-engine/blob/367e63b561c61f12df84745c693f7209cba7f8ff/NOTICE)
claims MIT licensing for engine and scripts. Preserve upstream notices when
redistributing code or compiled assets. Check card names, rules text and trademarks
separately before publication.

A three-Divination sequence exposed an extra LoopRepeat number prompt on seed
198. The adapter now offers the explicit zero answer (decline shortcut), leaving
subsequent priority windows under player control. The regression checks prompt
392, termination and replay. Other number prompts remain unsupported.
