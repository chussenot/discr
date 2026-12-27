# pacing_cost.ndjson -- provenance

openspec main-loop-pacing, bd discr-1e1.1.2.9. The CPU cost of every main-loop
iteration of the run `match_idle.ndjson` records.

    python3 scripts/pacing_cost.py --seed seeds/match_challenge.seed \
        --frames 929 --out tests/fixtures/pacing_cost.ndjson

sha256 `6b95102ff98d62ba302ac199e9c8c0d3874d7bfd8e54446b521c78a29ff55655`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle only**, and a patched build of it (the script adds a cycle count to
  the probe records; the run's updates/outer equal `match_idle`'s).
  Cycles are Musashi's, without ST bus rounding. Not compared with Hatari:
  Hatari's schedule differs from the oracle's (reports/main-loop-pacing.md).

One line per iteration: `row` (trace row it starts in), `elapsed` (cycles from
the VBL to the wait loop `$9716`, interrupts included), `sound_irqs` and
`sound_cycles` (Timer A, `$83d2`, inside that span), `calls`: [kind, routine
address where the call is indirect, cycles **net** of Timer A].
