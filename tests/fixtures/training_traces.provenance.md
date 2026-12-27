# training_stage1..3.ndjson -- provenance

game-modes-and-progression 5.2. One whole training stage each, from the first
row of its match loop to three rows past the exit.

    python3 scripts/training_traces.py --seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

| file | sha256 |
|---|---|
| `training_stage1.ndjson` | `4df19029eda390225b56d22b9d8b7949e090ae620dd5f6379cf3e74c9f46faf8` |
| `training_stage2.ndjson` | `c693582a83e6026acc286ee9109f4899fccd36dad359560217a8bc38b308255b` |
| `training_stage3.ndjson` | `50fa573bf6034eaf47a90b9eafcd51c7c4387e3e92340ab57597a526ae32ac09` |
| `training_stage3.ai.json` | `1c0905a50f36f44891be32004ea719861738a2f434162ae982ded01b6c0e0da5` |

* **Seed**: `seeds/match_training.seed` (gitignored), sha256
  `2a920ae7618601cba0c83da2d845bbde2a52186e50af0a3c130dd79f6ae34308`.
* **Oracle only.** Not compared with Hatari frame by frame; the Hatari run of
  the three stages is `training_hatari.ndjson`.
* Joystick input is random, one script per session (`random.Random(2680)` for
  stages 1 and 3, `random.Random(64)` for stage 2), picked among a few
  thousand for short stages that show the rules. Every stage here ends with a
  fall.
* `state_sha256` and the discs' `sx`/`sy`, which no replay reads, are removed.
* `training_stage3.ai.json`: the stage begins with a manoeuvre latched; its
  plan is read from `$6dac` at the trace's first row.

What they show:

| stage | rows | content |
| --- | --- | --- |
| 1, target practice | 205 | a mark goes out, is claimed for a point, player 1 falls |
| 2, moving target | 354 | the dodging opponent, no mark, player 1 falls |
| 3, dodging | 560 | a racket return scores for player 1; the opponent's disc hits them, scores and takes no energy |

Replayed by `disc-tools` (`computed::training_stages`): every compared value,
the opponent's bytes and `$6c5d`. Stages 2 and 3 are also replayed from
`GameState::new_match`.

A session with other input (`random.Random(2602)`, its third stage) diverged
while the simulation lacked the fall from the far edge (`$105a4`); it replays in
full since that was added.

## training_chain1..3.ndjson (bd discr-1e1.5.1.16)

The three stages of **one** session, so that each set-up follows the stage
before it.

    python3 scripts/training_traces.py --chain --seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

| file | sha256 |
|---|---|
| `training_chain1.ndjson` | `8ed43f26952e8086095b1c9385f5c3625540d56a5332822b849598d29a2c18c8` |
| `training_chain2.ndjson` | `815488e57d7d1cf1f1a20eb1bdf0bd19ce7843814d4984b708be08701b1703db` |
| `training_chain3.ndjson` | `e2c9674c2c7fa875a42a8a2232811c653265ea735a2f4a6d3343c24ae919b151` |
| `training_chain3.ai.json` | `275efa477d4b1e0a8ada7561625b35c849c36eb46cdf36944403e9a384ce43fb` |

Oracle only, same seed. Input `random.Random(4954)` up to frame 372, where
stage 3 is set up, then nothing but fire with no direction for frames 414-421.
Stages 1 and 2 are whole; stage 3 is its first 110 rows (the serves).

## training_side1..2.ndjson (bd discr-1e1.5.1.17)

Two stages of one session in which **player 1's** last side (`$6ca8`) shows.

    python3 scripts/training_traces.py --side --seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

| file | sha256 |
|---|---|
| `training_side1.ndjson` | `5b891099bff0cb033d6c7edeeb9752d38544f176c5b4e8adb81dce1c5700f7ed` |
| `training_side2.ndjson` | `d583d0ab91aad2477acb81779293e41db1372743a18e3d5a1895e9b281383d68` |

Oracle only, same seed. Input `random.Random(5)` up to frame 343, then nothing
but up and fire at frames 440, 500 and 560. Stage 1 (300 rows) leaves the side
to the right; stage 2 (first 240 rows) opens with that fire before any walk, so
the throw goes by the carried side: state 16 at frame 442 (row 104).
`computed::training_stages::a_stage_inherits_player_ones_last_side` sets stage 2
up from the simulation's own stage 1; with `Carried::last_right[0]` taken as
false it fails at row 104 (checked by hand).
