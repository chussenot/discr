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

## Open Questions

- Backdrop selection (opponent, round, random?) and the use of DECOR00.
- Formats of DISC, DISC01, IMPACT01, BONUS01, GENERIC; consumers `$a4a0`/`$14d38`,
  `$a1d4`/`$14f38`/`$14980`, `$ab42`/`$12b2a`, `$9c36`/`$1490c`.
- Meaning of frame-block byte `+$14` (a third blit path at `$13094`, possibly mirroring).
- Is the opponent's art per character, or one sprite set for all opponents?
- Owner: is a CRT or aspect-ratio (4:3 pixel) option wanted? Default proposed: square
  pixels, integer scale, nothing else.
