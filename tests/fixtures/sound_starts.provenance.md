# sound_starts.ndjson

openspec `original-audio` task group 1 (bd discr-1e1.6.1.1): every time the
original reaches one of its 29 sample start sites, over the programmes in
`scripts/sound_log.py`. **Oracle only** -- nothing here was compared with
Hatari and nothing was listened to.

    make -C oracle
    python3 scripts/sound_log.py --seed seeds/match_challenge.seed \
        --out tests/fixtures/sound_starts.ndjson \
        --rebounds-out tests/fixtures/sound_rebounds.ndjson

About 1 minute on 4 cores; two runs give byte-identical files.

* Seed `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  `$88.w` = 1: the large-memory sample set.
* Oracle built from `oracle/disc-oracle.c` of commit 428ff88, unmodified,
  `--permissive`. It does run MFP Timer A (about 99 entries to `$83d2` per
  frame), whatever `oracle/README.md` says.
* Programmes: `idle`, `walkleft`, `leftright`, `autopilot` (`--autopilot 11 4
  10`), `rand1`-`rand12`, `hold_*`, `holds4`, `holds37`, `down_taps` run on
  the seed as it is.
* Runs named `patch_*` change RAM first and are **not ordinary play**:
  `$6c82` (clock expired), `$6cac`/`$6cad`/`$6d2d` (a side down or winning),
  floor words at `$761e`/`$759e` cleared, `$88` = 0 (small memory), `$6da0` = 0
  (player two on the second joystick). The exact bytes are in `programmes()`.

## Records

`run`, `frame` (the trace row the instruction first shows in), `site` (the
`move.l A0,usp`), `what` (code-read label), `priority` (the site's `cmpi.b` on
`$6c5c`), `started` (false: the test dropped it), and when started: `sample`,
`addr` (A0), `ret` (return address of the routine holding the site), and
`replaced` (frame of the start that cut it off) or `ended` (frame the streamer
reached the zero byte). `events` is the difference between the trace rows
either side: what else changed that frame, not proof of cause.

Order within a frame and `replaced`/`ended` come from a `--watch` on Timer A's
control register; the script fails if a write there has no start or end to
account for it. So in these runs nothing else started a sample.

**Thinned**: the first 8 records per run, site and outcome. The counts the
script prints are before thinning; do not count rows.

## What it shows

25 of the 29 sites reached. Not reached, so still code-read: `$bf5e`, `$c01a`,
`$c42a` (opponent falls) and `$10bea` (player one fall).

| sites | game event | sample (`$88` != 0) | priority |
|---|---|---|---|
| `$a894` / `$a972` | player one / opponent throws | LAUNCH | 1 |
| `$a6e8` | disc meets a wall and no tile takes it | VITRE15K (IMPACT if `$88` = 0) | 1 |
| `$a0de` / `$a3d8` | far / near tile hit, not destroyed | IMPACT | 1 |
| `$a0a4` / `$a372` | far / near tile destroyed | DESDALLE | 3 |
| `$9baa`, `$9c1c` | the mid-court barrier turns a disc back (`$9b3e`) | TOUCHDEF (IMPACT) | 1 |
| `$1115e` / `$c996` | player one / opponent struck | TOUCHDEF (IMPACT) | 1 |
| `$11086` / `$c8d4` | player one / opponent parries | PARADE | 1 |
| `$105c2`-`$10f92` | player one falls | CHUTE | 5 |
| `$bebe`-`$c7e0` | opponent falls | CHUTE | 4 |
| `$f190` | player one knocked out | MORT (no site if `$88` = 0) | 5 |
| `$f144` / `$abf0` | player one / opponent wins | VICTOIRE | 5 / 4 |
| `$9792` | match clock expired | GONG (no sound if `$88` = 0) | 6 |

`ended - frame` is the same for every record of a sample and is its length at
2457600/4/124 values per second: IMPACT 22, DESDALLE 65, VITRE15K 30, MORT 97,
CHUTE 67, TOUCHDEF 40, PARADE 19, GONG 147, VICTOIRE 52 frames.

The opponent's victory sample is dropped 25 times out of 26 reached: player one's
death sample (priority 5) is still playing when `$abd6` tests for priority 4.
The one start is in `patch_p2_wins`, where nobody died first.

**Retracted**: `$9baa` / `$9c1c` were labelled "bonus mark hit" until group 4.
Both sit inside `$9b3e`, the barrier. A disc claiming the marked tile has no
site of its own: it goes on to the tile's IMPACT (`$a002`, `$a2f4`).

## `patch_p2_floor` (bd discr-1e1.6.1.10)

The patch now clears the eight route masks at `$1556` together with player
two's floor words, as `$a07a` clears a cell's bit when the cell breaks.
Re-recorded with the current oracle, only this run's records differ: of its
first records the two at frame 37 (`$a3d8`, `$a372`) now list two more tile
events, and 43 records follow them (frames 72 to 514, up to player one's win),
where the run had none. In `sound_rebounds.ndjson` 18 records of this run are
added. Every other run's records are unchanged.
