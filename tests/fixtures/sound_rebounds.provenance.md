# sound_rebounds.ndjson

openspec `original-audio` task 1.2: which disc bounces reach the rebound sound
at `$a6c2`. **Oracle only.** Made by the same command, seed and programmes as
[`sound_starts.ndjson`](sound_starts.provenance.md), which has the details,
including which programmes patch RAM (`patch_*`).

Probes at the four bounds of `$a4ea` (`$a594` x > 155, `$a5aa` x < 0, `$a5c0`
z > 79, `$a602` z < 0), at the end of the disc's step (`$a6ba`) and at `$a6c2`.
One record per disc pass that met a bound: `run`, `frame`, `disc` (slot),
`surfaces`, `owner_in` (`disc+$11` as the first bound was entered), `d4` (at
`$a6ba`; negative means silent), `x`/`y`/`z`, `reaches_a6c2`. **Thinned**: the
first 3 per run, surfaces, owner and outcome.

## What it shows (counts before thinning, as printed by the script)

| surface | `owner_in` | rings | silent |
|---|---|---|---|
| side wall x = 0 | `$00` / `$ff` | 72 / 37 | 0 |
| side wall x = 155 | `$00` / `$ff` | 98 / 8 | 0 |
| near wall z = 0 | `$00` (near tiles can take it) | 51 | 158 |
| near wall z = 0 | `$ff` (no tile test) | 43 | 0 |
| far wall z = 79 | `$00` (no tile test) | 63 | 0 |
| far wall z = 79 | `$ff` (far tiles can take it) | 1 | 17 |
| x = 155 and z = 0 together | `$00` | 0 | 1 |

Every silent bounce at z = 0 or 79 has a tile priority test in the same frame:
the tile routine (`$a24c` near, `$9f5e` far) set `d4` back to -1, and the tile
sound is what starts (or is dropped) instead. The bounces that ring at those
walls with a tile-testing owner met a cell that is gone (`$a272`/`$9f84`
branch round the sound): code-read for the reason, measured for the ringing.

No floor or ceiling exists here: `$a4ea` bounds x and z only, so `wy` never
reaches `$a6c2`. The disc hooks can change velocity without going through it.
