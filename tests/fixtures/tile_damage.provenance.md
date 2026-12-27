# tile_damage.ndjson — provenance

215 frames. The fixture the project lacked: one where a disc actually damages
and destroys tiles, so `tile::damage` is exercised by trace comparison instead
of only by unit tests.

    ./oracle/disc-oracle --timing legacy --seed seeds/diff.seed \
        --script tmp/idle.script --frames 215 --trace <out>

* **Seed**: `seeds/diff.seed`, sha256 `4dee348993853659...`, captured at
  PC == `$8198` in a live CHALLENGE round (`$6ab4` = 6949).
* **Input**: none. Idle. The tile events come from the opponent's play, which
  is why no input programme was needed to provoke them.
* **Why the window is trustworthy**: `scripts/oracle_diff.py` reports **275
  frames of tier-1 (frame-exact) agreement** with Hatari over this seed. All
  215 frames here are inside it.

## The tile events it contains

Oracle frame numbers; the Hatari reference sits 5 frames earlier because
minting the seed costs a `savebin`.

| oracle frame | cell | change | reading |
|---|---|---|---|
| 70 | 6 | `(1,1) -> (0,0)` | destroyed: hp reached 0 and `$a354` cleared the type |
| 119 | 14 | `(1,1) -> (0,1)` | **anomaly** — type cleared, hp untouched; not `$a354`. bd discr-b4q |
| 170 | 7 | `(2,4) -> (2,1)` | damaged, -3 |
| 208 | 8 | `(1,4) -> (1,1)` | damaged, -3 |

The frame-119 row is the interesting one and is why this fixture is worth
keeping even though `disc::step` cannot yet reach `tile::damage`
(bd discr-5w5): it is a tile change that the decoded damage rule **cannot**
produce, sitting inside a validated window.

## Coverage note

Recording this fixture required widening the Hatari memdump window. At
`nMemdumpLines = 200` it stopped at `$767f`, so tile cells **13-16 were never
compared** — the far row of the floor, where the player stands. `hatari.cfg`
now uses 232 lines and `scripts/oracle_diff.py` asserts full coverage instead
of skipping absent bytes.

## Regenerated for Part 10

Re-emitted from the same seed and the same input programme with the oracle's
Part 10 columns added. **Every pre-existing column is byte-identical on every
frame** -- checked field by field, not assumed -- so this is a strict superset
of the file it replaces and no earlier result is invalidated.

New per-disc columns: `vy` (`disc+$08`), `dk` (`disc+$0a` read **signed**, where
`flag` is the same word unsigned and is kept for compatibility), `act`
(`disc+$10`), `own` (`disc+$11`), `hook` (`disc+$12`) and `dmg` (`disc+$16`).
New per-frame columns: `joy_6c59`, `ai_6da1`, `mode_6da0`, `bonus_6d9a`.

With `dmg` present, `tracecheck` compares all 15 of `docs/state-schema.md`'s
compared rows and says so in its header instead of naming missing columns.

## Regenerated again for Part 10b-d

Same seed, same programme, more columns, and every pre-existing column verified
byte-identical again. Added per player: `anim` (`player+$3a`, the animation
sequence cursor the serve gates on), `throw_dk` / `throw_mag` (`+$6e` / `+$70`,
the dir_kind and damage that player's throws carry), `box` (`+$1c`..`+$22`, the
hit box, copied out of the current animation cell) and `energy` (`+$76`).

## Regenerated for Part 10e-f

Two more additive columns, old ones verified byte-identical again: `banks`
(**both** 16-cell tile banks, `$7596` then `$7616`, 32 entries -- the 17-cell
`grid` above predates the discovery that a bank is 16 and is kept so earlier
fixtures still load) and per-player `reach` (`player+$12`).

## Regenerated for Part 10g

Three more additive per-player columns, old ones verified identical again:
`discs_out` (`player+$6a`, how many discs that player has in play) and
`disc_cap` (`player+$6c`, the cap state 18 refuses to throw past).

## Regenerated for Part 10j

`discs_out` (`player+$6a`) and `disc_cap` (`player+$6c`) were declared in the
emitter's argument list in Part 10g but missing from its format string, so
neither reached the JSON until now -- which is why they read as 0 and 0 and
`disc-core` could not tell "no discs out" from "at the cap". Fixed, and
`x_delta` (`player+$1a`) added alongside.

## Seed status (2026-12-27)

**Seed not available (bd discr-1e1.8).** The seed named above (`seeds/diff.seed`,
sha256 `4dee3489...`) is not on disk any more, and `seeds/MANIFEST.md` cannot
rebuild it (a new capture does not give the same bytes). The committed
recording is used as it is; the command above does not reproduce it byte for
byte.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
