# training_*_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out DIR training training_chain training_side

* **Seed**: `seeds/match_training.seed` (gitignored), sha256
  `2a920ae7618601cba0c83da2d845bbde2a52186e50af0a3c130dd79f6ae34308`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari. The recipes are `scripts/training_traces.py`'s.

| file | rows | sha256 |
|---|---|---|
| `training_stage1_st.ndjson` | 207 | `32079ae5426caea514717b89d440958aaefd724cd91ec402e1064ef4434b5736` |
| `training_stage2_st.ndjson` | 354 | `da4a694ee1f1dfea019de088a401ea8603c22752f51186a70b64d7a6061303ac` |
| `training_stage3_st.ndjson` | 557 | `b33b0c63540abc60830d4ebcca479d087605d0bac1b5888116b0aafcb882d80c` |
| `training_chain1_st.ndjson` | 130 | `8982f32cb2bbe02ec43ab42da5581d1e4ea3392978b5b22c5d88ad8a80dc787e` |
| `training_chain2_st.ndjson` | 204 | `b5b84908d0cd7898d487e5b67c81cff3495504630d6707fbe04d2c94b41e724d` |
| `training_chain3_st.ndjson` | 110 | `0dc77caabebad37c53ff2e2fa931daf434ee1912c71ed2b098e29977d31be3b8` |
| `training_side1_st.ndjson` | 301 | `c02ddbf915b0ffc17d1c4efb499437995722dac6b2b84b1530d40ada8484a9a0` |
| `training_side2_st.ndjson` | 240 | `9fc1321d57b678efd359d77ba27759d74a05b1acc9d66f9f7bea4b907ae9187a` |

Replayed by `computed::training_stages::the_training_recordings_under_st_timing_replay`,
with every value and the generator of every row compared, except:

* a first row sampled between `$96b6` and its pass (stages 2 and 3);
* a row that opens a two-frame iteration and was sampled part way through its
  pass, where the next row shows the replay's value;

`training_stage3_st` and `training_chain3_st` were recorded again 2026-12-27
(oracle change of bd discr-1e1.1.2.26: the palette reads back without
`--palette-out`). No pass of theirs has a VBL between two of its draws any
more (`vbl_draws.py training training_chain training_side` writes no sidecar),
and both now start in a manoeuvre, so each has a `.ai.json` with the plan, which
the recipe writes. Stage 3 is replayed with player two's last side (`$6d28`)
carried from stage 2, which the trace does not hold.
