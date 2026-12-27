# results_hatari.ndjson -- endings and the points they give, on Hatari

match-hud-and-screens (bd discr-1e1.4.1.11): what a match ended by a fall or by
energy, and a lost match, do to the player's points. Hatari only (the result
screen reads the floppy, where disc-oracle stops).

    python3 scripts/results_hatari.py --work <scratch> \
        --out tests/fixtures/results_hatari.ndjson

Run twice in two Hatari processes; the fixture is written only if both agree on
the points and the flags. Clock and scores differ between runs, since the CPU
opponent's play does; the file holds the first run.

- Hatari 2.6.1, `hatari.cfg`, plain ST, 1 MB, floppy write-protected
- disk sha256 `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
- `etos512us.img` sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- `results_hatari.ndjson` sha256
  `f99e0ce5dd58cde660ec1482e3b6e9e0efaaaae01fe529bf6f9d666c1bae661a`

**Poked, not natural play.** No input wins a match here. At the first loop
iteration (`$969e`) MACDO's points word is written and then one of: the floor
under a side is removed (`$75d6` for the far side, `$7656` for the near one, 64
bytes), a side's energy word is set to 0, or the scores are written and the
clock run out. The program then ends the match itself. MACDO stands idle; the
challenge opponent is DOUGH (1024 points), the championship's WEIRD.

A record: `side` and `how` say what was poked, `exit` is the match record where
the loop is left (`$97ea`), `points_after` MACDO's word at the result screen.

| tag | points before, after | shows |
|---|---|---|
| `fall_win` | 0, 256 | a win not by time-up takes 1/4 of the opponent's |
| `energy_loss` | 2000, 1750 | a knock-out (state 23, energy 0) costs 1/8 of one's own |
| `fall_loss` | 2000, 1750 | so does a fall (state 31) |
| `time_loss` | 2000, 1500 | a time-up loss costs 1/4 |
| `both_fall` | 500, 756 | both floors go at once: the first side wins |
| `fall_win_over_weaker` | 2000, 2000 | a weaker opponent gives nothing |
| `championship_loss` | 2000, 2000 | a championship loss costs nothing |
| `energy_win` | 0, 256 | a knock-out win takes 1/4, then the winner's screen |
| `tournament_loss` | 2000, 2000 | a tournament loss costs nothing, then the winner's screen |

`energy_win` also writes the far side's down flag (`$6d2c`) with its energy at
0, as `$111c4` would leave them after a hit: MACDO stands idle and never throws.

`energy_win` and `tournament_loss` were added later (bd discr-1e1.4.1.17) with
`--only energy_win tournament_loss`, which appends them; the tournament draws
its opponent by chance.
