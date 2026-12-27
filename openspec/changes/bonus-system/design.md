## Context

Before this change, `tile::bonus_damage_multiplier` existed and was never
called, and `ai::Surroundings` carried `bonus_code` and `bonus_cell`, which every caller left empty. Bit 7 of a
tile's hit points was read as part of the number.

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

## Findings (tasks 1.1-1.3)

Fixtures: `tests/fixtures/bonus_probes`, `barrier_window`, `barrier_state`
(oracle) and `bonus_hatari` (Hatari), each with a `.provenance.md`.

**Roll.** As read. Per 128 values: barrier 4, fast throw 4, double damage, long
reach, shield 2 each, breaker 1, nothing 113. The roll is
`$6c5d += $6ab5; & $7f`; a tile or barrier adds `$6ab5` again, and that byte
`& 7` is the cell, or `& $70` the barrier's x. The countdown is reloaded to 20
by the roll and only runs while neither object is out nor being removed.

**Lifetime**, in gate calls with the rolling one as call 1: life reaches 0 at
call 251, the marks clear at 252, and `$6e16` becomes 2 at 259 (the barrier's
`$6e17` likewise). Two removal draws then take it to 0.

**Early re-mint (1.3): none.** With `--watch` on `$6e16`/`$6e17` over 24 runs of
6000 frames with `$6c5d` varied (`releases` records) there are 44 tile rolls.
Every roll that follows another comes after that one was withdrawn (`$9cdc`):
at least 109 frames later when it had been claimed, at least 279 when not. The
only other writers of 0 are the removal draw (`$14912`) and match setup
(`$9a56`, which zeroes `$6e3a` too). On Hatari an unclaimed code 1 tile stayed
259 counts and the next object came 521 counts after it. `$6e3a` keeps the code
after an expiry, so watching it alone does not show one. The 107-frame gap in
`reports/part12-z8m.md` remains unexplained: its trace was not kept, and the
report's "unclaimed" could not be checked.

**Claim.** Only the struck wall's mark is removed at once; the other goes on the
next gate call. A destroyed position is claimed like any other (the disc still
turns; only `D4` differs, which draws a wall-impact flash). Two claims of one
object in one pass would give the second code 0 (**ST bug**, probed as `code` 0:
a point, no power).

**Uses.** Spent by a damaged destructible tile and by every body strike,
shielded ones included. A shield also stops the doubled damage.

**Barrier.** See the two requirements. The test at `$9b3e` asks only that `$6e17` be
`$ff`, so it keeps turning discs while retracting; Hatari showed two discs
turned one count apart. Seen on Hatari: a green figure holding a white ball on a
pink disc, mid-court. For 6.1: `barrier_window.ndjson` turns one disc at frame
577; `bonus_probes.ndjson` `barrier_test` covers the edges.

**For 2-5.** The frame countdown skips the one VBL in which the clock finds
itself at 0000 (`$81ee`). Depth speed under fast throw replaces the fighter's
speed before the input's own adjustment, at all eight sites.

## Findings (groups 2 and 3)

`disc_core::bonus`, tested against `bonus_probes.ndjson` (oracle-only).

* **A claim before the object has appeared leaves the other wall's mark.** On
  the first pass after the roll the sprite pointer is still at its first frame,
  so the claim removes the object at once (`$a2f8`, `$a00e`) and the gate never
  runs `$9ca8` for it (**ST bug**, kept; the claim probes with `anim` `$1d51c`
  show both halves). A later claim of that mark gives code 0.
* **The barrier's lifetime is part of group 2**: the countdown stops while one
  is out, so later rolls depend on it. Its deflection stays group 6.
* **Player 2 must be computed for a roll to be replayed.** With `$6da1` fed, the
  opponent's draws from `$6c5d` are missing; such a replay counts down and
  places nothing. With `--computed-opponent`, `match_idle.ndjson` agrees to frame
  388 (16 before), through the placement on frame 37 and the claims, `rng`
  compared.
* `match_score.ndjson` (marks patched out) is replayed with player 2 fed, so the
  patch needs nothing: no tile is placed.
* Not modelled: the one video frame in which the clock finds itself at 0000,
  where the countdowns skip (no clock is counted yet); training's code 10
  tiles, so training places no bonus.

## Findings (groups 4 and 5)

`disc_core::powers`, tested against `bonus_probes.ndjson` (oracle-only).

* **Where the effects sit.** Tile strikes ask in `bonus::wall_strike`. The hit
  tests run with the struck fighter's reach and the disc's damage replaced and
  put back (`powers::hit_with`). Fast throw replaces the thrower's speed in the
  one release both players share, so the sideways step doubles (`$c0e8`).
* **A shield is a damage of 0.** The point, the knock and the thrower's use are
  as without one; energy 0 stays short of a knock-out (`$c9fc bpl`).
* **`double_damage.ndjson`** (oracle-only, unpatched, player 2 and `$6c5d`
  computed): a claim on row 158 and a doubled body strike that knocks player 1
  out on row 242, 244 of 244 ticks. The same command run to the oracle's stop
  after the match (row 510) also agreed to the end; not committed, for size.
* **`farbank.ndjson`** agrees to row 281 (106 before): the fast throw on row 107.
  Row 282 is the next tile, which a fed replay cannot roll.
* `bonus_code1` still stops at 46 fed and 20 computed, before its first doubled
  hit; its two hits stay covered by `tile::tile_bonus_code1`.
* **Placeholders** (`disc-app`, `marks.rs`): a diamond on the marked far wall
  tile (the near wall is not on screen) and a row per held power.
* Tile breaker, shield and long reach had no trace: probes only. **Since
  discr-1e1.2.4.11** they are recorded in play (`power_breaker`, `power_shield`,
  `power_reach`; `powers.provenance.md`), held and used by player 2, replayed to
  the last row with the opponent computed, and confirmed on Hatari. Player 1
  holding one of them is still covered by probes only.

## Findings (group 6)

* `Bonus::deflect` is `$9b3e`, called last in `disc::step` (`$a65a`). Every
  `barrier_test` probe replays.
* `match_idle.ndjson` covers the 1.2 window (same seed, same discs): computed, it
  now agrees to its last row, 928 (577 before), through the turn at frame 578.
  `barrier_match.ndjson` (`$6c5d` patched) adds the barrier's columns: 199.
* **The pictures are in the resident image**: 8 of 32 x 38, the list at `$4f94`,
  the appearing dither at `$ee6`, the projection at depth 40 (screen line 101,
  x cut to a multiple of 16). At x 16 the front end's pixels equal the screen
  the original draws (oracle-only). No placeholder is used. Not the original's:
  which of the 8 pictures is up (it follows the life), and that it is drawn
  between the two players.
* `$9b3e` also starts a sound (`$6c5b`, priority 1, `$6664c` or `$861a8`): not
  emitted by the simulation.

## Findings (hatari2: the barrier on Hatari)

`barrier_hatari.ndjson`: both recorded barriers (the patched `barrier_match` and
the unpatched `barrier_window`) appear, count down, turn a disc back and leave
on Hatari as on the oracle, and two early frames are byte for byte the same. The
picture cursor `$6e18` steps once per drawn frame, so it falls behind on Hatari
where its main loop draws less often. Nothing to change: `disc_core` already
keeps the cursor per draw, and no exact value exists beyond the pacing.

## Open Questions

- Whether two claims of one object in one pass can happen in play (both discs on
  the same position, both walls, same pass) was not observed.
