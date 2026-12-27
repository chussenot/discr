# match_whole_st*.ndjson -- provenance

bd discr-1e1.1.2.13. `match_whole.ndjson`'s recipe under the oracle's ST timing:
whole challenge matches, set-up to exit, under random joystick input.

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 19 --name match_whole_st      # likewise 11 and 5

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, resumed
  at `$963e` with opponent 15; `--permissive`. Not compared with Hatari.
* **Entered as the game enters a set-up** (bd discr-1e1.1.2.26;
  `setup_state_hatari.provenance.md`): `from_setup` clears `$6c4a`, `$6c80`,
  `$6c5b`/`$6c5c` and Timer A, points `$6d96` at the opponent's record, and the
  oracle takes `--palette-black`. From the exit the stick is held still.
  Recorded again 2026-12-27; the first files resumed with `$6c4a` set, so their
  palette fade never ended.

| file | input seed | rows | exit to `$11782` | sha256 |
| --- | --- | --- | --- | --- |
| `match_whole_st` | 19 | 706 | 20 VBLs | `67b3c9e0d0b457dcf8c2a9951cab99fea187184c08e5766dea18f7c5ec431f81` |
| `match_whole_st_11` | 11 | 437 | 20 VBLs | `eb2fca7a4eddae8ae2f033fa9a6e6228f57b4dc850a05f48525ca474d72af11b` |
| `match_whole_st_5` | 5 | 486 | 20 VBLs | `51d46f7842f2734e6ba048de643b32f4396044ea6d47851f937d259a52cb2f0e` |

The first row is sampled between `$96b6` and its pass: set-up is long enough for
a VBL to fall inside the first iteration. The replay drives that frame and
compares nothing of it.

Replayed from `GameState::new_match` by `disc-tools`
(`computed::training_stages::whole_matches_under_st_timing_replay_from_set_up`):
every compared value, the generator and the opponent's byte of every later row.
The test also holds the 20 VBLs of each against `wipe_hatari.ndjson`.

Input seeds 1 to 60 and 376 were recorded and replayed (not committed): all
reach their last row except three. Seed 15 leaves the original at row 340
(`bonus.barrier`), seeds 32 and 54 at rows 381 and 386
(`players[0].state_index`, the replay staying in state 6 when the original
leaves it). Not analysed.

## match_whole_st_6 and match_whole_st_21

Input seed 6, first 726 rows, and input seed 21, which is left at row 393:

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 6 --rows 726 --name match_whole_st_6      # 21: no --rows

| file | rows | sha256 |
| --- | --- | --- |
| `match_whole_st_6` | 726 | `31ee593dd09508918131b3c809ac036598680154f6474b6a46ce9877303c2f30` |
| `match_whole_st_21` | 397 | `f23ceddd6be2b50ee4321d8ebfbf277b45bee4e6baa74df639abefd90cc89688` |

## match_whole_st_36 and match_whole_st_38

    python3 scripts/match_whole.py --timing st ... \
        --input-seed 36 --rows 280 --name match_whole_st_36    # 38: 210

| file | rows | sha256 |
| --- | --- | --- |
| `match_whole_st_36` | 280 | `72fbde966fe6d1955352179554042a1a4c6cf257375e1df4d55a1836db92b04d` |
| `match_whole_st_38` | 210 | `1d2ac774f6cb242e3ca42cbb647d83212e3cf8cdbdb4e17dc9f000be1967dcc4` |

Each has rows (36: 270, 272, 274; 38: 198) that open a two-frame iteration and
still hold `discs[n].active` of a disc counting down after a catch: the draw
(`$012582`) had not counted it when the VBL fell. The replay accepts that as
`tracecheck` does: one higher than its own value, and the next row, of the same
iteration, showing its own (`computed.rs`, `before_draw`). Seeds 6 and 21 held
such rows before they were recorded again.
