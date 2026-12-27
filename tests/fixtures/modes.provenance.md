# modes.ndjson, modes_training.ndjson -- provenance

game-modes-and-progression 1.1 and 1.2.

    python3 scripts/mode_probes.py --seed seeds/match_challenge.seed \
        --training-seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

(writes `modes.ndjson`, `modes_training.ndjson` and `modes_training.script`).
Two runs gave byte-identical files.

| file | sha256 |
|---|---|
| `modes.ndjson` | `23f18ea1142a1736476317dfa1664b2f33b780f9a7c613540375e2143f7583b4` |
| `modes_training.ndjson` | `f88a7f5d155382d5e26053c30ed839feceaf4f853677ae0e7cd5c10d443a9c98` |
| `modes_training.script` | `62f52ce507531c3b56166425d5d11268f89d802e707d1889eb7b1e087cc8d175` |

* **Seeds** (gitignored): `match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`;
  `match_training.seed`, sha256
  `2a920ae7618601cba0c83da2d845bbde2a52186e50af0a3c130dd79f6ae34308`
  (Hatari, TRAINING stage 1; see `seeds/MANIFEST.md`).
* **Oracle only.** The Hatari capture that made the training seed shows stage 1
  as expected (no opponent, a mark on the far wall, SHIELD on both sides), but
  no run was compared frame by frame.

## modes.ndjson

| `kind` | what | original code |
|---|---|---|
| `opponent`, `character`, `character_training_opponent` | name and rating word of each record, as data in the seed | `$77de`, `$79be`, `$67f2` |
| `strength_row` | the table | `$11542` |
| `arena_ai` | the arena list and AI table pointers of opponents 1..18 | `$67a6`, `$e3f2` |
| `choice`, `draw` | who is met: each game type, two players, the random draws | `$116ac`, `$11716`, `$11744` |
| `two_player_setup` | the whole setup chain (`$9628`'s, as `match_probes.py` runs it) with `$6c96` set, two characters' records at `$6d18` / `$6d96`, each with its own rating: who is drawn, both fighters, clock, far bank, AI pointer | `$116ac`-`$99a8` |
| `strength` | both sides at and below each threshold, and at a champion's `$4010` | `$11512`, `$cd7c` |
| `progress` | one call per state: rating, next opponent, stage, series, which screen | `$11782` |
| `codes_at_setup`, `hit_after_setup`, `code_timer` | training's protection | `$9a52`, `$1116e`, `$c9a6`, `$81dc` |
| `mark`, `mark_claim` | the target marks | `$9c52`, `$9f5e`, `$a24c` |
| `racket` | player 1's racket return in each mode and stage | `$11096` |

Calls are the `--call` method of `match_probes.py`. The one change to the code
under test: `$942c` (the screen after a game) and `$95ac` (the victory picture)
are replaced by a stub that notes the call and returns; `$11782` writes the
rating before either. In `code_timer`, `$8250` is an RTS. In `progress`,
`next_match` is `d0 == 0` on return (the main loop's `$806e`). Fields of `out`
that a branch does not touch keep the value of the input or of the seed.

`two_player_setup` was added by group 2; the other records are unchanged.

`choice` cases with `two: 255` are two players (`$6c96` set, as the menu does at
`$90a6`). `mode: 0` without it is not a state the menus produce.

## modes_training.ndjson

One whole-machine run of 9500 frames from the training seed with
`modes_training.script` on joystick 1, `--permissive` (the palette fade reads
the palette registers). The script is random input, picked among seeds 0..79 as
one that hits a mark in stage 1 and returns the opponent's disc in stage 3.
The three stages end early (the player falls or finishes); the run shows the
progression, not the one-minute length.

Records are probes (`words` = the memory window at that PC), every write to
`$6d14`-`$6d15` (`write_6d14`), and the trace rows where opponent, score,
finished count, time-up or energy change. Stage 1 adds 1 to the rating, stage 2
adds 1, stage 3 adds 1.
