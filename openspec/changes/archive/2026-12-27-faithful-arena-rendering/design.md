## Context

`disc-app` maps a 160x40 world linearly onto the window (`main.rs` `draw_match`,
`draw_bank`, `tile_shape_for_hp`); `gfx.rs` decodes DALLES01 and player frames.

Confirmed for this design (disassembly with `disc-oracle --disasm`, bytes of
`seeds/match_challenge.seed`):

- Two screen buffers, `$70600` and `$78300`; `$6aac` points to the one being drawn.
  `$9700`-`$9712` swaps them and writes the screen base. So memory at `$9700` holds a
  complete frame.
- Palette: the VBL handler `$8198` sets colours 4-7 and 12-15 to fixed values while
  `$6c4a` is set; Timer B `$8320` then loads colours 4-7 and 12-14 from `$15704` and colour
  15 from `$6c54`; `$8362` reloads colour 15 from `$1571a`. Line counts `$28` and `$55`.
  One frame therefore has at least three palette bands. `$8250`-`$82F0` fades toward the
  table at `$6c4e` (= `$156FC`).
- The backdrop (palette + screen) sits at `$156FC`/`$1571C`; in this seed it is DECOR03.
- Main loop draw calls: `$9e7a` (list at `$731e`), `$ab98`, `$a4a0`, `$9c44`, `$a1d4`,
  `$a0f2`, `$a4bc`; simulation; `$ab42`, `$9c36`, `$9d9c`, `$ab64`, `$a484`; HUD; swap.
  Which routine draws what (beyond discs from `$6e3e`, HUD, collapse) is a hypothesis.

I did not render or view any asset.

## Goals / Non-Goals

Goals: pixel equality for match frames; renderer testable without a GPU.
Non-goals: HUD and menus (`game-ui`); widescreen, smoothing, shaders, higher resolution;
emulating the blitter's dirty-area bookkeeping when it has no visible effect.

## Decisions

1. **Software composition** in a new `disc-app` render module: `[u8; 64000]` indices plus a
   palette per line, built by plain functions; macroquad only uploads one texture with
   nearest filtering and integer scale. This makes the frame testable headless.
2. **Reference capture**: oracle `--probe 0x9700` over `0x6000..0x7700` (pointers, state) and
   over `0x70600..0x80000` (buffers). The oracle discards palette writes and does not run
   Timer B, so the per-line palette is rebuilt from the RAM sources above and checked once
   against a Hatari screenshot (`scripts/collect.py`). If that fails, add a palette log to
   the oracle. The same screenshot check validates the oracle's screen memory, which
   `oracle-check` does not compare today.
3. **What is committed**: per reference frame, a small state record and the SHA-256 of the
   index frame and palette bands. Images contain original art, so they are regenerated
   locally from the seed for diffing and never committed. The check therefore runs on any
   clone with the disk image.
4. **The renderer reads game state only.** Anything it needs that changes with rules
   (animation cursors, collapse phase, bonus icon, tile values) comes from `disc-core`;
   if missing it is requested from the owning change, not invented in the app.
5. Projection uses the original's tables from `disc-assets`, in integer arithmetic.
6. No interpolation: draw the latest tick. Game speed is `main-loop-pacing`'s.

Each requirement is validated by reference frames chosen to exercise it; expected pixels
never come from `disc-core` or the renderer.

## Risks / Trade-offs

- The original draws incrementally into two buffers, so a frame may carry residue that is
  not a function of the current state. If so, record it and decide per case; do not add a
  tolerance.
- The oracle stops at a disk access, so only states reachable from a seed are capturable.
  More backdrops need more seeds from Hatari.
- Fixture states must be reproducible from a seed plus input script; record both.

## Findings (task group 5)

Method: `tests/fixtures/effect_frames.provenance.md`; the code is
`disc-core/src/effects.rs` and `disc-app/src/{discs,effects,compose}.rs`.

- Draw order after the simulation: marks with a layer (`$ab42`), bonus icon
  (`$9c36`), then discs, players and barrier sorted by depth (`$9d9c`: farthest
  first; at one depth barrier, player 2, player 1, discs 7..0, so a disc is on
  top), marks at layer 0 (`$ab64`), near-wall flashes (`$a484`).
- A disc is drawn as older trail, newer trail, shadow, disc. Both trails take
  the size of the disc's last depth (`disc+$1a`). A serve leaves `disc+$1a`, so
  its first frame has the size of the slot's previous disc. **ST bug**, kept.
- A wall mark is drawn 15 iterations (5 pictures, 3 each) and holds its slot
  17. It is made by a disc (side, far, near wall) and by a player pushed into a
  side wall (entering the stumble). A far hit that claims a bonus tile marks
  layer 0, over everything. **ST bug**, kept.
- A near wall with a tile flashes instead: 80x40 pixels, 4 iterations, slot
  free after 6.
- The barrier's picture steps once per draw (`$6e18`), not with its life.
- **In the core:** the simulation now carries `GameState::effects` (trails,
  disc size depth, marks, flashes, the barrier cursor), as decision 4 wants. It
  adds no rule: nothing in the simulation reads it.
- The two-player disc colours (`$6c97`) were drawn later
  (`exchanged_frames.provenance.md`).
- Not drawn: a mark or disc whose
  projected line is off the screen (the original reads `$6aba` out of bounds;
  no court position was found that projects there with a height of 60 or more).
- `tracecheck` has no column for `effects`; the evidence is
  `effect_frames.ndjson` and, tick by tick over four runs (1540 iterations),
  `effect_runs.ndjson` (`disc-tools/src/effects_runs.rs`): trails, disc size
  depth, mark and flash slots and the barrier cursor are the original's.
- Measured there: a mark ends at its first picture that is off the screen
  (`$12c00`, `$12ac8` add 2 to the slot's state). `disc-app` no longer draws
  it from then on. The core has no screen, so it holds that slot until the
  list would have ended; only a seventh mark at once could tell.

## Findings (task group 6)

Method: `tests/fixtures/effect_frames.provenance.md`; the gate is
`disc-app/src/compose/gate.rs`.

- The order is the main loop's straight-line code: the floors and far wall,
  then after the simulation marks with a layer, bonus icon, the sorted list,
  layer-0 marks, near flash, status display. No change to group 5's order was
  needed. The sorted order the original ran is recorded per frame (probe at
  `$9e74`) and compared with `compose`'s.
- **Whole-frame equality** now holds over every recorded match frame: all
  320x200 pixels of `frames`, `effect_frames`, `overlap_frames`, `body_frames`,
  `exchanged_frames`, `tile_frames`, `players` and `tile_restore`. No area is
  masked in them; the status-bar masks are gone.
- What is not compared, and why: colours outside `frames.ndjson` (the oracle
  drops palette writes; the palette rule is checked by `frames.ndjson` and
  `backdrop.rs`); lines 40-199 of `hud_frames.ndjson` (it records the display
  alone); effects whose drawing call the `tile_frames` and `players` seeds
  patch out are not drawn on either side.
- The far tiles' flash (`$769e`) and a destroyed tile's last picture moved from
  `disc-app` into `GameState::effects` (`tile_flashes`, `broken`), checked over
  121 iterations (`effect_runs.ndjson`). Nothing in the simulation reads them.
- Training's target mark is bonus code 10 and is drawn as any bonus icon; a
  recorded frame now shows it.

## Open Questions

- Resolved (discr-1e1.3.1.9): `DECOR00.DAT` (front screens, opponent number
  0) differed from the original in 14572 of 32032 bytes. It was a bug in both
  depackers, not a transform by the loader: they misread the bit that asks for
  the bit-plane pass (`offline-asset-pipeline` design, findings of group 1).
- Resolved (5.1): DISC.DAT is the title logo and GENERIC.DAT the text of the
  credit cards; `$5f10` holds the cards' records and `$9536` reads it. No match
  routine reads either, so drawing them is match-hud-and-screens' work
  (`docs/loriciel-formats.md`, section 4).
- Is the opponent's art per character, or one sprite set for all opponents?
- Owner: is a CRT or aspect-ratio (4:3 pixel) option wanted? Default proposed: square
  pixels, integer scale, nothing else.

## Findings (task group 1)

Method and numbers: `tests/fixtures/frames.provenance.md`.

- The oracle's screen buffers equal Hatari's (0 bytes differ through +64 VBLs
  from a common seed), and the palette can be rebuilt from RAM (0 of 64000
  pixels differ from a screenshot). No palette log is needed in the oracle.
- Bands are lines 0-39, 40-124 and 125-199. In the court band the table at
  `$156FC` also supplies colours 4-7 and 12-14; only colour 15 differs from the
  lower band (`$6c54`).
- On the ST, colour 15 of line 40 changes 17 to 31 pixels into the line
  (Timer B latency). The recreation gives a whole line one palette, so "the
  same sixteen colours on each line" holds except for those pixels of line 40.
- A frame is drawn partly from the state before the simulation
  (`$969e`-`$96b6`) and partly after it (`$96d8`-`$96e8`); the fixture holds
  the state at both `$969e` and `$9700`. Which routine draws what is still the
  hypothesis of "Context".
- Over longer runs the oracle and Hatari part (`$6ab6`/`$6ab8` differ first),
  so the fixture frames cannot be replayed in Hatari frame for frame.
- Not determined: whether a frame carries residue of the two-buffer drawing
  (see "Risks"). Every reference holds the HUD too, which
  `match-hud-and-screens` owns.

## Findings (task group 2)

- Backdrop: `$154dc` loads by `$6c60` through the table at `$67a6`: 1-15
  cycle `DECOR01`-`04`, 16-18 `DECOR01`, 0 `DECOR00`. A training game starts
  at 16 (`$116c4`). Measured in Hatari for 0-18
  (`tests/fixtures/backdrops.provenance.md`).
- The restore buffer `$1571c` is the backdrop with the floor and far-wall
  tiles drawn into it (`$121d0`); in the seed it differs from `DECOR03` only
  there. Group 4 can draw tiles over the backdrop the same way.
- `$115d4` moves the picture's colour 15 to `$6c54` and writes `$0200` to
  `$1571a`; that, not the file, is the lower band's colour 15.
- Two-player games (`$6c96`) replace the sixteen colours with the table at
  `$11644` or `$11664` (`$11622`); drawn so, and equal to Hatari's palette in
  both matches (`exchanged_frames.provenance.md`).
- No palette cycling: one value over every frame of two oracle runs.
- Fades: `$8250`-`$82f2`. The court appears at a match's opening by a fade in
  from black (`$12142`, inside `$121d0`, before `$6c4a` is set) together with
  a dissolve (table `$ee6`). The app runs the fade and holds the game for it;
  the dissolve is not drawn (`match-hud-and-screens`), so the opening's length
  is not the original's.
- Until groups 3-5, `disc-app`'s `compose.rs` draws placeholder floors,
  player positions and discs on the native frame.

## Findings (task group 4)

Method: `tests/fixtures/tile_frames.provenance.md`; the code is
`disc-app/src/tiles.rs`, which reads every picture, position and mask from the
resident image's tables.

- `$121d0` draws the far wall (32x16, opaque) and both floors (colour 0
  transparent) into the restore buffer at a round's start. Effects then draw on
  the screen: `$a1d4` (wall breaking, `$76de`; far floor dissolve, `$775e`),
  `$a0f2` (hit flash, `$769e`), `$a4bc` (near floor dissolve, `$779e`).
- Retracted: "a destroyed wall tile and its floor tile disappear together".
  The wall breaks over 40 iterations, the floor dissolves over 48.
- Retracted: the heuristic `tile_shape_for_hp`. 1 is the circle and 7 the
  lemniscate; 6 is a hexagon, which the manual does not name.
- The near player's wall has no tiles. A hit on it draws a 40-line effect
  (`$a434`, `$a484`, slots `$770e`, list `$5efc`): group 5, impacts.
- At a round's start `$121fe` draws a tile whose hit-point word has bit 7 (the
  bonus flag) as 7. A flag set later leaves the picture; the recreation always
  draws the low bits. Bonus icons are group 5.
- **Not from game state:** the hit flash. `disc-app` follows it from one tick's
  far bank to the next (`WallHits`), against decision 4. A hit on an
  indestructible tile changes nothing and `disc-core` emits no event, so it
  does not flash. Fixing it needs an event or the `$769e` slots in the core.
- Not reached: `$14980`/`$14ba4` have a second branch for a slot with `+2`
  set, which draws a tile back in; no claim site sets it (code-read).
- `disc-app`'s rounds still fill both banks with (1, 4)
  (`round::FRESH_FLOOR`), not the opponent's table at `$6296` (`$9e92`), so a
  live match shows squares only.

## Findings (task group 3)

Method: `tests/fixtures/players.provenance.md`; the code is
`disc-app/src/{project,players,gfx}.rs`.

- Projection (`$a668`-`$a6ae`, repeated in each draw hook): `$7abe` and
  `$7b5e` are empty on the disk and filled at start with 80 and 40 times the
  depth (`$11592`). Screen y is signed by the leftover high byte for heights
  below 60. A player's height is always 99 (`$11482`, `$ccbe`).
- Frame block `+$14` is the width, not mirroring, and the two hooks read it
  differently (player 1: 0 = 32px, positive = 48px, negative = 16px; player
  2: 0 = 16px, else 32px). Retracted: width tied to the plane byte `+$15`.
- A data bit under the mask is ORed into the background; two frames of player
  2 have such bits (`$5984e`, `$595ba`; the first runs past `ENEMY01.DAT` into
  `CONVERTX.DAT`). **ST bug**, kept.
- Each hook draws a shadow first (`$13f34`, `$14868`): colour bits 0 and 1
  ORed in where the floor mask `$6ae80` is set. No requirement named it.
- Player 1's picture stays in `$6ce4` while a new sequence has copied none;
  disc-core keeps no such register, so `SpriteAtlas` remembers the last cell
  drawn (against decision 4, presentation only).
- The silhouette of a player struck while walking (`$130da`, `$141f6`) and
  the sinking of a faller (`$1334a`, `$138e4`, `$14324`, `$1455c`) were
  drawn later (discr-1e1.3.2.9, `body_runs.provenance.md`): the hook and the
  counter are `GameState::effects.bodies`, checked over 21 runs and 61 whole
  frames. Retracted: "dissolving". The two player hooks that would dissolve
  (`$139ac`, `$1462a`, table `$ee6`) are installed by no instruction; the
  table's other reader, `$11fa0`, dissolves the credit cards.
- Retracted (group 5): the bonus icon's and the discs' pixels are no longer left
  out of the comparisons. Since group 6 nothing is (`compose/gate.rs`).
- The 85 player frames equal the original's whole screen, all oracle-only.

## Findings (misc3: a wall mark cut off the screen, bd discr-1e1.3.2.13)

* `$12a0c`/`$12b2a` end a mark whose picture is off the screen, which frees its
  slot early (`effects::first_picture_off`). `effects_cut.ndjson` shows it: a
  seventh mark takes the freed slot.

## Findings (polish1: right-wall layered marks, bd discr-1e1.3.2.17)

* Fixed: `$12b2a` has no right bound, only `$12a0c` does (`$12a22`), so
  `placed()` applies `MARK_RIGHT` to marks without a layer only. This replaces
  the "seen and not fixed" note under misc3's heading. Recorded frames
  `rightwall_*` of `effect_frames.ndjson` (7 of them, marks at screen x 303 and
  307) differed by 59 to 134 pixels before and are exact now.

## Findings (polish2: the frame captures under ST timing, bd discr-1e1.1.2.21)

Every family of the whole-frame gate now has a recording under `--timing st`
beside the legacy one (`scripts/st_capture.py`,
`tests/fixtures/frames_st.provenance.md`). The app draws all of them with the
same colour index at every pixel: the real schedule exercises no drawing rule
the legacy captures did not.

The only difference is in the colours: in 12 pictures the Timer B band at line
40 or 125 starts one line late (oracle only; not looked for in Hatari). That is
the interrupt's latency, not a state of the match, so the app keeps the nominal
lines and the gate allows the late first line for the ST recordings alone.

What differs in the recordings is when things happen: the idle and walk
matches end at VBL 630 and 687, so their late frames were placed again on the
same points of the match, and the HUD programmes reach fewer states.

## Findings (tools5, bd discr-1e1.3.2.18): the late raster split is real

Hatari, idle match, 630 frames (`raster_split_hatari.ndjson`): the Timer B
handler's write lands after the line's picture has ended on line 40 in 5 frames
and on line 125 (colour 15) in 23; the oracle, 599 frames from the same seed,
9 and 22. The interrupt waits for the instruction it lands in. The gate's
allowance for `_st` recordings (`compose::gate`, `late_split`) stays as it is;
the oracle's timing was not changed. Measured as register writes on the idle
match, not as screenshots of the 12 captures.
