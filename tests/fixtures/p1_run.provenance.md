# `p1_run.ndjson` — provenance

289 rows in eight runs, recorded on the oracle; confirmed on Hatari (below). Minted for
OpenSpec change `player-one-offense`, group 3 (bead `discr-1e1.2.1.3`). A
one-player CHALLENGE match from the seed, nothing poked: player 1 presses fire
while walking each way, with and without room ahead.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored.

The scripts share their first 17 lines (the ones that earn player 1 its discs,
from `p1_throw.ndjson`). The rest was found by running random inputs from
frame 905; the variants replace the stick between the press and the release.

```sh
base="'40 06' '80 00' '87 0a' '105 00' '159 06' '173 00' '222 09' '230 00' \
      '800 84' '804 04' '818 00' '840 88' '844 08' '858 00' '880 81' '884 01' '898 00'"
script() { eval "printf 'j %s 00\n' $base $1" > p1.script; }
run() { ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
          --script p1.script --frames "$1" --trace full.ndjson; }
keep() { jq -c "select($1)
  | {frame,joy_6c58,updates,outer,pass_joy,pass_ai,
     player: [.player[] | {x,y,facing,state,cell,anim,throw_dk,throw_mag,box,
                           energy,reach,discs_out,disc_cap,x_delta}],
     disc: [.disc[] | {wx,wy,wz,vx,vy,dk,act,own,hook,dmg}],
     grid,banks}" full.ndjson; }

left="'905 88' '908 08' '930 81' '935 08' '940 84' '970 04' '980 05' '995 01' \
      '1018 08' '1043 01' '1076 01' '1085 04' '1110 85'"
script "$left '1135 08'"; run 1148; keep '.frame>=1106 and .frame<=1147'
script "$left '1126 05'"; run 1144; keep '.frame>=1106 and .frame<=1143'
script "$left '1126 00'"; run 1144; keep '.frame>=1106 and .frame<=1143'

right="'905 02' '932 85' '942 05' '974 08' '1001 84'"
script "$right '1024 08' '1038 08'"; run 1043; keep '.frame>=994 and .frame<=1042'
script "$right '1015 01'"; run 1035; keep '.frame>=994 and .frame<=1034'
script "$right '1015 04'"; run 1035; keep '.frame>=994 and .frame<=1034'

script "'905 04' '921 85' '956 89' '962 08' '984 08' '1001 04' '1007 84'"
run 1013; keep '.frame>=1006 and .frame<=1012'

script "'905 81' '941 08' '952 00' '986 04' '1013 08' '1047 08' '1079 00' \
        '1088 84' '1124 08' '1146 04' '1165 88' '1190 08' '1215 04' '1251 88' \
        '1272 84' '1307 88' '1313 04' '1341 08' '1359 04' '1368 08' '1377 84' \
        '1394 08' '1417 85' '1432 08'"
run 1439; keep '.frame>=1406 and .frame<=1438'
```

The fixture is the `keep` output of the eight, appended in that order.

## What it shows

A running throw enters on the frame of the press, slides one unit a pass, lunges
ten on its fifth cell, and releases on its eighth, 27 frames after entry here
(frames that run two passes shorten it). The stick is read at the release.

| runs | walk | entry | release | stick at release: `vel_x`, `vel_y` |
|---|---|---|---|---|
| 1-3 | left | 1113, state 3, x 130 | 1140, x 105 | right `+2,0`; up-left `-2,-5`; none `0,0` |
| 4-6 | right | 1002, state 4, x 103 | 1030, x 129 | right `+2,0`; up `0,-5`; left `-2,0` |
| 7 | left, no room | 1009, state 15 | | standing throw |
| 8 | right, no room | 1420, state 16 | | standing throw |

## Use

`crates/disc-core/tests/p1_run.rs` computes player 1 and the discs it owns in
every run and compares them on every row, as `p1_catch.rs` does.

## Confirmed on Hatari

With the frame counter and the gate's countdown fed at each pass, player 1 and
its discs are equal on Hatari at all 281 covered passes, the running throws each
way included. With Hatari's own pacing the game parts long before the recorded
frames. See `p1_hatari.provenance.md`.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
