# Provenance: `body_runs.ndjson`, `body_frames.ndjson`, `body_struck_p*.ndjson`

A struck walker's silhouette and the sinking faller (discr-1e1.3.2.9).

## Commands

```sh
python3 scripts/capture_body_runs.py --seed seeds/match_challenge.seed \
    --oracle oracle/disc-oracle
python3 scripts/capture_body_frames.py --seed seeds/match_challenge.seed \
    --oracle oracle/disc-oracle
```

Base seed `match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`; the runs
poke copies of it (the pokes are in the scripts and in the ones they import).
`--check` compares instead of writing. **Oracle only**, not compared with
Hatari, and **not natural play**: two-player dispatch, holes made by zeroing
floor words, discs placed by hand.

## `body_runs.ndjson`

`$6cce`/`$6cd2` and `$6d4e`/`$6d52` at `$9700`, every iteration, over every
replayable run that leaves the standing hook (21: `fall_p*`, `drop_*`,
`gap_fall_*`, `hit_jump_*`, `body_struck_p*`). The script refuses if the
oracle no longer writes the committed trace (shared columns).
`body_struck_p1.ndjson` and `_p2` are new: a disc meets a walking player.
Compared with the simulation in `crates/disc-tools/src/bodies_runs.rs`.

## `body_frames.ndjson`

Whole frames, as `effect_frames.ndjson` holds them (status bar zeroed), with
the hooks and counters as each iteration's draw found them (`$9d9c`).
Compared in `crates/disc-app/src/effects.rs`. No pixel is in the file.

## What it shows

* A player struck in states 1-4 or `$15`/`$16` gets `$130da`/`$141f6` with a
  counter of 4: five draws of the shadow and the picture's mask in colour 4.
* A faller has no shadow and drops 2 lines a draw. `$1334a`/`$14324` hide it
  behind the floor from line 143 / 111 on; `$138e4`/`$1455c` draw over it.
* Player 2's counter stops once its picture is 26 lines under the projected
  point (`gap_fall_left_p2`: at 48, two draws before the sequence ends).
* **ST bug**: player 1's sinking draws add to player 2's counter too.
* No player is drawn dissolving: the routines at `$139ac` and `$1462a`, which
  read the dissolve table `$ee6`, are installed by no instruction.
