# banks.ndjson -- provenance

Change falling-and-floor-loss, task 1.1: the expected layout of the two tile
banks, one line, `$7596`..`$769e` (`mem`, hex), at the first sampled frame.
Oracle-only: not compared with Hatari here (the seed itself is a Hatari
`savebin`, so these bytes are the ones Hatari held).

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed --script idle.script \
        --frames 2 --window 0x7596 0x769e --trace out.ndjson

`idle.script` is the one line `j 1 00 00`. The committed file is the first line
of `out.ndjson` reduced to `frame`, `vbl_6ab4`, `win_lo` and `mem`.

* Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`,
  `$6ab4` = 7198.

## What it shows

33 entries of 8 bytes, `{type.w, hp.w, 4 bytes}`, offset from `$7596`:

| entry | address | far bank | near bank |
|---|---|---|---|
| 0..16 | `$7596`..`$761d` | 0 = unused, 1..8 hit points, 9..16 walk copies | |
| 16..32 | `$7616`..`$769d` | entry 16 above | 0 = unused, 1..8, 9..16 |

Far entry 16 (tile 8's walk copy) and near entry 0 are one word pair at
`$7616`. It reads `(1,1)`. Near entry 16 is `$7696`, `(1,1)`.

## Writes to the shared entry

By reading the code, two paths write `$7616`, both as the far bank's entry 16:

* match setup, `$9e92`-`$9ec6`: copies 16 entries (type and hit points) from
  the opponent's table at `$6296` to `$759e` and to `$761e`, so the far bank's
  last is `$7616`;
* a far-wall destroy of tile 8, which claims `$75d6 + d5` (`$a15a`), `d5` =
  64; the collapse later clears the type word at `$7616`.

Neither ran in these recordings, all from the seed above (mid-match), all with
`--permissive`: `--watch 0x7616 0x761e` reported no write in an idle run of
1500 frames or in `--autopilot 11 4 10`, `9 4 10` and `16 6 10` runs of 3000
frames each. The same four runs wrote 43, 20, 20 and 50 times into
`$7596`..`$769e`, so the banks were live.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
