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

## match_whole_st_32

    python3 scripts/match_whole.py --timing st ... \
        --input-seed 32 --rows 390 --name match_whole_st_32

sha256 `e1e59d04e8a7c19905bbab2242793750ea1b565fe9d8ee02cf1480e720fa888b`. At row 381 player one leaves state 6 although fire is still
held: down has been let go with a disc in hand, `$f306` sees fire alone and
only runs the tail (`$f30a`), and the sequence's terminator writes state 0
(`$f202`-`$f210`). Input seed 54 leaves state 6 the same way at row 386.

## match_whole_st_15

    python3 scripts/match_whole.py --timing st ... \
        --input-seed 15 --rows 346 --name match_whole_st_15

sha256 `7d476ab9ceba04e91cfe819ab86e2cbde75db46b998315981af62e3158fd5c75`. Row 340 opens a two-frame iteration and
still holds `bonus.barrier` 1: the draw of the leaving barrier counts `$6e17`
down (`$01243e`), in the iteration's second frame (oracle `--watch 0x6e17`).
The replay accepts it as it does a disc's count.

## match_whole_st_18_206

    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \
        --out tests/fixtures match_whole_st_18_206:18:206:800

sha256 `be9bd4be2c2e1fdd8f4cf07d5fd53742c1cef318e8c7ec4ab9db5a9704c87f92`. Opponent 18's blind
throw spins at row 796 and the VBL falls after 1,760 draws
(`match_whole_st_18_206.vbl.json`). The loop then ends within three draws; the
replay used to add a second VBL at its 1,759th try, which this count had not
reached when the declared one landed.

## match_whole_st_18_205

    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \
        --out tests/fixtures match_whole_st_18_205:18:205:880

sha256 `3e5d1f771f929fe1ab4772e5cc8eb8dfe4276015a282f53585fade67c4fc29cd`, seed
`e0132ceb...` (above). Oracle only. At row 876 the VBL falls inside the blind
spin's draw 1,872: after `add.b $6ab5` (`$da12`), which read the old stride,
and before the store (`$da16`), so the sample holds the generator from before
that draw (`match_whole_st_18_205.vbl.json`, `"mid": true`).

## match_whole_st_14_204

    python3 scripts/match_whole.py --timing st ... \
        --opponent 14 --input-seed 204 --rows 364 --name match_whole_st_14_204

sha256 `7e6f95d8729d35ee89ac32cb64f9ae3bfd4c604e017d98a91863206a661eda46`. Player one is struck down while
already in the knockdown sequence: it restarts at cell 0, whose block is the
one `$6ce4` still holds, so `$10562 cmp.l $6ce4,D0; beq` leaves `$6ca6` alone.
The replay sank them a row (row 359). Input seeds 154 (row 431) and 165 (row
375) of opponent 15 left the original the same way.

## match_whole_st_first

    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \
        --out tests/fixtures match_whole_st_first:15:1:300:first

sha256 `51e9c185f96fe93de636b0f1b7995f0dd204b86313c060e5faaf0ab9eaf046d2`. `match_whole.py
--first-match`: both fighters' stored cells (`$6cb0`, `$6d30`) are cleared, as
they are at the first set-up after a boot (measured on Hatari:
`setup_state_hatari.ndjson` holds `$6d30`, and the same script run once on
2026-12-27 with `$6cb0` added to its fields read 0 there too). The VBL inside
the first pass is declared (`match_whole_st_first.vbl.json`).
