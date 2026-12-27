# series.ndjson -- provenance

game-modes-and-progression 6.1 (bd discr-1e1.5.1.6). Two-player series chained
through the original's `$11782` (`$11976`-`$11a3e`).

    python3 scripts/series_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures/series.ndjson

Two runs gave byte-identical files, sha256
`14adf952e8383992a9d44df61c7e6bae2ca46ce12f299b0307957249de751d90`. The seed
(gitignored) has sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
**Oracle only**: the matches themselves are not played, and nothing here was
compared with Hatari.

One record per state and result: `series` (`$6c98`, `$6c9a`: the wins of
MACDO, who started on the first side, and of YEYE), `swapped` (`$6c97`: port 0
drives the first side), `side_one` (whose record `$6d18` points at), `played`,
`won` (`$6cad`: the first side won), `escaped` (`$6c5a`); then what the call
left: `next_match` (`d0` = 0), `screen` (the result screen `$942c` was called),
`out_won` (`$6cad` as that screen reads it) and `out`, the input of the next
match. Up to 8 matches.

The result screen shows the record `$6d18` if `out_won` is set, else `$6d96`
(`$9496`-`$94a2`, code-read). A series abandoned with the wins level has
`out_won` clear, so it shows the second player (**ST bug**, kept).
