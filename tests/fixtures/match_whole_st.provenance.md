# match_whole_st*.ndjson -- provenance

bd discr-1e1.1.2.13. `match_whole.ndjson`'s recipe under the oracle's ST timing:
whole challenge matches, set-up to exit, under random joystick input.

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 19 --name match_whole_st      # likewise 11 and 5

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, resumed
  at `$963e` with opponent 15; `--permissive`. **Oracle** at commit `10d0834`,
  not compared with Hatari.

| file | input seed | rows | exit to `$11782` | sha256 |
| --- | --- | --- | --- | --- |
| `match_whole_st` | 19 | 396 | 27 VBLs | `43d8434b909727c2f93ab1e38664ce16796511e7b8c3514ad909a02483d83740` |
| `match_whole_st_11` | 11 | 505 | 26 VBLs | `9749861f6b648367be2e97082fe5d06509f329f5e47453b2c78bac46f6dc8904` |
| `match_whole_st_5` | 5 | 485 | 27 VBLs | `ba86d1359a494344d10ff2d0a360536c77a9cdfac7dbf0188b4ddd4fdeae664a` |

Two things differ from the legacy recording:

* **The first row is mid set-up** (`outer` 0): set-up is long enough for a VBL
  to fall inside the first iteration before it opens. The replay takes that
  row as the set-up frame, and the second iteration runs two passes.
* **The screen wipe** takes 26 or 27 VBLs, not 20. **Not the original's**
  (bd discr-1e1.1.2.26): the seed is resumed at set-up with `$6c4a` still set,
  and the run has no `--palette-out`, so the palette fade never ends and costs
  about 5,000 cycles every third VBL, through the whole match as well as the
  wipe. The pacing of these recordings (which iterations take two frames) is
  that of this state, not of a match reached through the game's own exit. The
  game's rules as recorded are not affected by it, as far as the replay shows.

Replayed from `GameState::new_match` by `disc-tools`
(`computed::training_stages::whole_matches_under_st_timing_replay_from_set_up`):
every compared value, the generator and the opponent's byte of every row.

Input seeds 1, 2, 3, 4, 10, 22 and 376 also replay to their last row (not
committed, 1.3 to 2.3 MB), and so do 6 and 21 (bd discr-1e1.1.2.23; run again
with the oracle at `bb74c75`'s source, no VBL inside a pass in any of the
twelve).

## match_whole_st_6 and match_whole_st_21

The first 726 rows of input seed 6 and 951 of input seed 21:

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 6 --rows 726 --name match_whole_st_6      # 21: 951

| file | rows | sha256 |
| --- | --- | --- |
| `match_whole_st_6` | 726 | `bc3b92c3729ad760a9cc8ceb95a53cce71d5c1fcaec8075f0fbbe32e9da7dbed` |
| `match_whole_st_21` | 951 | `a5e7e4f4376c5eb6b1c3cd758f62e198eeb4807302deb60345172ff1c8f4d15d` |

Each has rows (6: 719, 721, 723; 21: 948) that open a two-frame iteration and
still hold `discs[n].active` of a disc counting down after a catch: the draw
(`$012582`) had not counted it when the VBL fell. The replay accepts that as
`tracecheck` does: one higher than its own value, and the next row, of the same
iteration, showing its own (`computed.rs`, `before_draw`).
