## Context

`tile::bonus_damage_multiplier` exists and is never called. `ai::Surroundings`
carries `bonus_code` and `bonus_cell`, which every caller leaves empty. Bit 7 of
a tile's hit points is read as part of the number.

Confirmed with `disc-oracle --disasm`:

| What | Where |
|---|---|
| Gate: barrier, else tile, else countdown | `$9c52`-`$9d88`, inside the pass loop (`$96c6`) |
| Countdown 20 `$6e3c`; pending code `$6e3a`; life `$6e38` = 250; tile `$6e36` | `$9a7a`, `$9d16`, `$9ada`, `$9b1c` |
| Below 4: barrier object (`$6e17`), x = roll & `$70`, not "no bonus" | `$9ab6`-`$9ae8` |
| Table, (uses, frames) per code 1..5: (5,0) (0,500) (3,0) (0,1000) (0,1000) | `$9aa2` |
| Held code / uses / frames: P2 `$6d9a/e/c`, P1 `$6d1c/$6d20/$6d1e` | `$a2b0`, `$9fc6` |
| Frame countdown in VBL, only while `$6c80` | `$8230`-`$824c` |
| Damage, breaker, shield, reach, speed | `$9f90`-`$a05a`, `$a282`-`$a344`, `$c9b4`, `$11178`, `$cb56`, `$11316`, `$c094` |
| Match setup clears all; training grants both a shield for 5000 frames | `$9a52`-`$9a9a` |

The shield ambiguity in the notes is settled: each strike tests the struck
fighter's own code word to skip the loss, and the other word for doubling.

## Goals / Non-Goals

**Goals:** the three bonus fixtures agree further; bonuses work in play.
**Non-Goals:** training's code 10 target tiles; art; sound.

## Decisions

- One `bonus` module owning gate, object state and both held powers in
  `GameState`; effects are queried at the existing damage, serve and reach sites.
- The roll uses the shared generator owned by `main-loop-pacing`; a tile roll
  takes two steps (bucket, then position), a barrier roll also two.
- The gate runs once per pass; frame countdowns run once per video frame.
- Bit 7 stays in the hit-point value, as in the original; damage masks it.
- Validation: `bonus.ndjson` (pickup), `bonus_code1.ndjson` (double damage),
  `farbank.ndjson` (far wall), with `--min-agree` raised to what is achieved.
  Codes 3, 4, 5 and code 2's throw have no trace: probe the routines with
  `--call` on synthetic states, or capture with the hunt recipe in
  `reports/part12-z8m.md`. Expected values come from those runs only.

## Risks / Trade-offs

- `bonus.ndjson` leaves Hatari agreement at frame 147 (`$6c5d`), and
  `bonus_code1` is not Hatari-validated; rolls after that are oracle-only.
- Fixtures replay with fed pass counts, so roll timing is right only in that mode.

## Open Questions

- The capture in `reports/part12-z8m.md` shows a second mint about 107 frames
  after an unclaimed one, which the gate as read should forbid. Which clears the
  "tile out" flag early?
- The barrier: what it looks like and whether its height test (`y >= 70`) means
  only high throws. Needs a recording.
- Position is drawn over destroyed tiles too; confirm a claim there with a probe.
