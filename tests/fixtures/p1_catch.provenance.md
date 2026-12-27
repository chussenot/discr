# `p1_catch.ndjson` — provenance

223 rows in six runs, recorded on the oracle; confirmed on Hatari (below). Minted for
OpenSpec change `player-one-offense`, group 4 (bead `discr-1e1.2.1.4`). A
one-player CHALLENGE match from the seed, nothing poked: player 1 catches the
discs it threw, misses two and is hit by one.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored.

The four joystick scripts share their first 17 lines (the ones that earn
player 1 its discs, from `p1_throw.ndjson`) and differ after. They were found by
running random inputs from frame 905 and keeping the runs that reached a catch,
a miss or a hit.

```sh
base="'40 06' '80 00' '87 0a' '105 00' '159 06' '173 00' '222 09' '230 00' \
      '800 84' '804 04' '818 00' '840 88' '844 08' '858 00' '880 81' '884 01' '898 00'"
script() { eval "printf 'j %s 00\n' $base $1" > p1.script; }
run() { ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
          --script p1.script --frames "$1" --trace full.ndjson; }
keep() { jq -c "select($1) | {frame,joy_6c58,updates,outer,pass_joy,pass_ai,player,disc,grid,banks}" full.ndjson; }

script "'905 04' '921 06' '939 80' '960 80' '984 00'"; run 987
keep '.frame>=943 and .frame<=986'

script "'905 01' '915 00' '937 89' '945 00' '971 88' '999 00' '1009 08' '1013 84' \
        '1035 02' '1055 85' '1080 00' '1101 00' '1122 08' '1134 85'"; run 1142
keep '(.frame>=975 and .frame<=1012) or (.frame>=1108 and .frame<=1141)'

script "'905 01' '926 00' '937 00' '955 89' '973 81'"; run 989
keep '.frame>=968 and .frame<=988'

script "'905 04' '916 81' '919 04' '929 81' '955 00' '978 08' '1002 88' '1027 02' \
        '1056 00' '1068 00' '1082 00' '1088 85' '1102 85' '1130 00' '1160 81' \
        '1179 08' '1190 00' '1207 85' '1218 84' '1239 00' '1265 00' '1288 04'"; run 1299
keep '(.frame>=949 and .frame<=975) or (.frame>=1135 and .frame<=1170) or (.frame>=1276 and .frame<=1298)'
```

The fixture is the `keep` output of the four, appended in that order. Only the
columns the test reads are kept.

## What it shows

| run | frame | event |
|---|---|---|
| 1 | 946, 958, 964 | state 19 (disc on the right, hook `$a7cc`), catch, commit to state 16 with fire held |
| 2 | 989, 995 | state 18 catch, commit to state 15 (sequence `$2bdc`) |
| 2 | 1111, 1122, 1130 | state 19, catch of one disc, miss of the next (`$2c46`, state 17) |
| 3 | 982 | state 27 catch, hook `$a78e` |
| 4 | 958 | own disc knocks player 1 down from idle; energy unchanged |
| 4 | 1149, 1153 | state 18 catch, then a miss (`$2c1a`, state 17) |
| 4 | 1279, 1291 | state 19 and its catch |

## Use

`crates/disc-core/tests/p1_catch.rs` computes player 1 and the discs it owns in
every run and compares them on every row; player 2, its discs and the tiles are
copied from the trace. The countdown byte of a retired slot is not compared.

## Confirmed on Hatari

With the frame counter and the gate's countdown fed at each pass, player 1 and
its discs are equal on Hatari at all 220 covered passes: every catch, commit,
miss and own-disc hit. With Hatari's own pacing the game parts long before the
recorded frames. See `p1_hatari.provenance.md`.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
