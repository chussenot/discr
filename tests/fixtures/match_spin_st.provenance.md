# match_spin_st.ndjson -- provenance

bd discr-1e1.1.1.16. A whole challenge match from set-up against opponent 18,
under the oracle's ST timing, in which the blind throw spins at `$da0e` in play.

    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \
        --out tests/fixtures match_spin_st:18:2:490

which runs `scripts/match_whole.py --timing st --opponent 18 --input-seed 2
--rows 490 --name match_spin_st` and writes `match_spin_st.vbl.json`.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, resumed
  at match set-up (`match_probes.from_setup`). Oracle only.
* 490 rows, sha256
  `7c375d9d0649132ed754ce852566af973f896c763f4eaece7a19645dc261b634`.
* Row 473 (frame 514): 1,660 draws with a stride of `$20` from a generator whose
  nibble is F, then the VBL, then one draw with `$21`.
