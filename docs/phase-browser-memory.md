# Phase browser crash and native memory

At engine pin 07a94ce, the adapter missed the [upstream 16 MiB stack setting](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/.cargo/config.toml).
Cargo runs from the evaluator checkout and does not discover configuration
inside a dependency. The default 1 MiB WebAssembly shadow stack overflowed
while resolving Test of Faith on Grizzly Bears. The trace ends in the
resolved-ability vector push inside install_replacement_continuation.
Neither Shock had been cast. The [link fix](../phase/build.rs) applies only
to the Phase WASM library. Initial linear memory rose from 9,568,256 to
25,296,896 bytes, an extra 15 MiB per worker, independent of game count.

* [Original stack](../results/fidelity/53229701121/phase-prefixes.jsonl) at d65ca8b. Fresh workers succeeded at setup and cast, then trapped at every prefix from step two.
* [Corrected stack](../results/fidelity/53229803772/phase-prefixes.jsonl) at 5665d9d. All seven prefixes succeeded. Both implementations recorded two counters and no damage after Shock one, then three counters and one damage after Shock two.
* [Standard Phase](../results/fidelity/53229865919/) at a5fc3d7. Native results unchanged. Complete browser parity rose from 193 to 194 of 200. Three partial and three unsupported cases were unchanged. The workflow now fails on a replacement17 parity regression.

Run `gh workflow run rules.yml -f mode=standard -f engine=phase -f focus=replacement17` for fresh-worker traces or omit focus for the matrix.

## Why fresh native games are large

The [allocation probe](../phase/src/bin/phase-memory.rs) measures requested
live Rust allocation bytes plus inline state size across 64 seeds after
warming the shared card database. It runs in a separate executable.
[Results](../results/fidelity/53229865919/phase-memory.txt) are averages
for the two M0 decks. They exclude allocator overhead and shared database
startup. They are distinct from whole-process RSS.

| Stage | Bytes per game | Increment |
|---|---:|---:|
| Empty two-player state | 131,387 | 131,387 |
| Both decks installed | 1,558,235 | 1,426,848 |
| Game started | 1,750,214 | 191,979 |
| Additional unchanged fork | | 27,251 |

Deck loading accounts for 82% of the started game's size. Each of 120
[objects](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/engine/src/game/game_object.rs)
takes 5,808 inline bytes, or 696,960 together. The rest of the loading
increment includes heap data and container storage. The probe does not
attribute that remainder field by field.

Sixteen sampled optional fields occupy 3,294 bytes per object even when
empty. None was populated on any of the first game's 120 cards at startup.
That is 395,280 bytes within the inline total, including 220,800 for two
alternate-face fields. These features matter when applicable, but empty
storage does not improve rules accuracy. These figures are layout costs,
not guaranteed savings. A later action could populate those fields.

For search, reuse a root and fork it. The [persistent object map](https://github.com/phase-rs/phase/blob/07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb/crates/engine/src/types/object_map.rs)
shares unchanged objects and copies them on mutation. For independent
matches, bound active games. If optimizing upstream, first measure a
prototype with lazily allocated alternate faces and retest clone and
mutation costs. No native representation or rules were changed.
