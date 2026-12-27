# bonus_probes.ndjson -- provenance

    python3 scripts/bonus_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

Seed: `seeds/match_challenge.seed` (not committed), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Oracle: `oracle/disc-oracle` as built at bd1d002.

**Oracle-only.** Every record is original code run on patched state; none was
compared with Hatari (see `bonus_hatari.ndjson` for what was). Running the
command again gives the same bytes. Each record is `{kind, in, out}`; the
patches are in the script.

| kind | routine | shows |
|---|---|---|
| `roll` | `$9c52` | every roll value at three strides: outcome, cell or barrier x, second PRNG step |
| `gate` | `$9c52` | countdown, cooldown, object states, training (code 10) |
| `lifetime` | `$9c52` x n | the object after n gate calls from its roll, removal draws not run |
| `removal_draw` | `$1490c`, `$12438` | state 2 -> 1 -> 0 |
| `claim` | `$9f5e`, `$a24c` | power, uses, frames, point, mark, destroyed tile |
| `tile_hit` | `$9f5e`, `$a24c` | hit points and uses by held code |
| `body_hit` | `$11174`-`$111ce`, `$c9ac`-`$ca06` | energy and uses by both held codes |
| `throw` | the 8 sites | depth speed by held code |
| `reach` | `$11316`, `$cb52` | disc depths that start the fighter moving, and that catch |
| `barrier_test` | `$9b3e` | which crossings are turned back |
| `vbl` | `$81dc` | when the frame countdown runs |
| `setup` | `$9a52` | match setup, and the training shield |
| `releases` | whole runs | every event that releases an object, 24 runs of 6000 frames |

`wall` 0 is the far wall (`$9f5e`, player 1's disc), 1 the near one. `player`
and `struck` 0 is player 1. `powers` is `[code, uses, frames]` for player 1 then
player 2. `d4` -1 means no wall-impact flash is drawn (`$a6ba`); the disc's
depth speed is reversed by the caller either way.
