# Phase evaluation adapter

Phase is the sole engine. See [browser verification](../docs/phase-browser-memory.md). Build steps are in [Testing](../docs/TESTING.md).
The standalone crate points at the pinned upstream engine and parser. No bundled
AI, renderer or shipped client is linked. It uses test-support for scenario construction.
The engine source is dual MIT/Apache-2.0. Review the upstream NOTICE before redistribution.

The frozen [card inputs](cards.jsonl) are reduced exact-name Scryfall records in the
parser's AtomicCard format. They are separate from the original [Cinder inputs](extensions.jsonl)
and [tactical cases](tactics.jsonl). Check [the oracle](../docs/ORACLE.md) for the identity review.
The loader builds Oracle faces, serializes the export and reads it back through the card
database. Input is embedded at compile time, so replacing it requires rebuilding the probe.
The Cloudweave test checks whether a recognized input with an unknown keyword can slip through.

[Game](src/lib.rs) translates staged choices into labels and ranks. The observation uses
an allowlist. Hypothetical states resample hidden zones, including the acting player's
future draws. The assumption is an open list without tutoring or private library inspection.
This approach needs known-card tracking for wider sets. Read [trials](src/trials.rs)
as test code, not evidence of coverage. Verify opening prompts, selected target binding,
payment, sampler invariance and replay before trusting any simulation.
