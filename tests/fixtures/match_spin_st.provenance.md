# match_spin_st.ndjson -- provenance

bd discr-1e1.1.1.16. A whole challenge match from set-up against opponent 18,
under the oracle's ST timing, in which the blind throw spins at `$da0e` in play.

    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \
        --out tests/fixtures match_spin_st:18:6:830

which runs `scripts/match_whole.py --timing st --opponent 18 --input-seed 6
--rows 830 --name match_spin_st` and writes `match_spin_st.vbl.json`.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, resumed
  at match set-up (`match_probes.from_setup`). Oracle only.
* 830 rows, sha256
  `31dc83ddafb14d48e8d9505bd2d4c83d5a04fb47be3cbc41e977cd690cec7acb`.
* Row 796 (frame 834): 1,762 draws, then the VBL.
* Recorded again 2026-12-27 (bd discr-1e1.1.2.26), entered as the game enters a
  set-up (`match_whole_st.provenance.md`); input seed 2, the first recording's,
  no longer spins.
