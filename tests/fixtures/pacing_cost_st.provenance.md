# pacing_cost_st.ndjson

One row per main-loop iteration (`$9698`..`$9716`) of seven oracle runs under
`--timing st`: CPU cycles split by part, interrupt handlers apart, and the game
state at the start of the iteration (bd discr-1e1.1.2.18;
`reports/main-loop-pacing.md` section 8). `pacing_cost.ndjson`, its
legacy-timing predecessor, is unchanged.

    python3 scripts/pacing_cost_st.py --challenge seeds/match_challenge.seed \
        --training seeds/match_training.seed \
        --out tests/fixtures/pacing_cost_st.ndjson

* **Seeds** (gitignored), sha256:
  `match_challenge.seed`
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`,
  `match_training.seed`
  `2a920ae7618601cba0c83da2d845bbde2a52186e50af0a3c130dd79f6ae34308`.
* **sha256**
  `af29964c10c5072a84b45b3d9cd64a88a1e195c9ddad78c56f36ae7da2e125b3`; two runs
  of the command gave the same bytes.
* **Runs**: `idle`, `training`, `whole10` and `whole376`
  (`match_whole.script`), `leftright`, `hold_right`, `rand9`
  (`scripts/pacing_cost_st.py`, `runs`).
* **Replaced 2026-12-27** (bd discr-1e1.1.2.26): `whole10` and `whole376` were
  first recorded with `$6c4a` set at the set-up they resume from, so their
  palette fade never ended. The file is ST-only, so it was replaced; the other
  five runs came out the same.
* **Columns** are named in the first line. The parts and the four interrupt
  columns add up to `elapsed` exactly; `elapsed` runs from the VBL to `$9716`,
  and `frames` is the number of frames the iteration took. `timer_a_irqs`
  counts the sample interrupts in it. The `restore` column is always 0:
  background restores are counted with what they restore (`discs`, `players`,
  `barrier`).
* The first row of each run is a resumption from the seed, not a whole
  iteration of the game's: leave it out of statistics.
* **Oracle only.** Cycle counts are Musashi's with the ST's rounding
  (`cycles_hatari`), not measured on Hatari row by row.
