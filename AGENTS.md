# Research workflow
Read docs/HANDOFF.md and docs/decisions/engine-selection.md first. M0.5 is closed.
Phase is the sole engine for native and browser work. Keep historical comparisons archival.
Use scripts/setup.sh and the locked builds in docs/TESTING.md. Keep vendor checkouts disposable.
When changing a fixture or upstream pin, version it and rerun affected trials. Keep failures and
timeouts in the denominator. Never expose a live game, unknown order or match seed to a player.
No paid inference in M0. Commit one numbered batch at a time.
