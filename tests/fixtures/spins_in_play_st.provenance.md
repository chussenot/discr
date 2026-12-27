# spins_in_play_st.ndjson -- provenance

bd discr-1e1.1.1.17. The blind throw's loop (`$da0e`) spinning in ordinary play,
with where in the video frame it started. Oracle only (`--timing st`), not
compared with Hatari.

    python3 scripts/spins_in_play.py --seed seeds/match_challenge.seed \
        --training-seed seeds/match_training.seed \
        --out tests/fixtures/spins_in_play_st.ndjson

* Seeds (gitignored): `match_challenge.seed` sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`;
  `match_training.seed` sha256
  `2a920ae7618601cba0c83da2d845bbde2a52186e50af0a3c130dd79f6ae34308`.
* 12 records, sha256
  `3b78896d6dfeb7e2b592198613b3decb65ef6b45a446c38bfb0d14adbce3b9a0`.
* **Replaced 2026-12-27** (bd discr-1e1.1.2.26): the five records of the first
  file came from recordings whose palette fade never ended (and from training
  runs, which no longer spin). Input seeds 1 to 32 are searched now.
* `routine_at`, `loop_at`: cycles since the frame began at `$d2cc` and at the
  loop's first draw. `draws`: the loop's own, up to the VBL. (The `.vbl.json`
  sidecars count every draw of the call, three more.)

`draws` is `(160,256 - loop_at) / 80` less 4 or 5, and less 8 in one record
(input seed 22, where a joystick report lands in the frame): the rest of the
frame at 80 cycles a draw, less the interrupts in it. `SPIN_DRAWS` (`disc-core`,
`ai.rs`) is the median, 1,759, and a test there holds it to these rows.
