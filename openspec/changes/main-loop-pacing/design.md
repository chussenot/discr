## Context

`GameState::tick_frame(passes, outer)` takes both counts and both joystick bytes
from the caller (beads discr-ovl.7). `disc-app/src/main.rs` holds `Ai` and
`Surroundings` and passes the frame counter as the stride.

Confirmed with `disc-oracle --disasm`: the VBL handler decrements `$6ab6`
(`$819c`); each iteration zeroes it (`$9698`), waits after rendering for at least
one VBL and until it is negative (`$9716`-`$9724`), and sets
`$6ab8 = -$6ab6 - 1` (`$9726`). The next iteration runs `$6ab8 + 1` passes
(`$96ba`-`$96cc`), collapse (`$96b6`) once. So passes in one iteration equal the
frames the previous one took: the game logic averages one pass per frame and only
rendering is dropped. `$10eac` calls `$d2cc` between `$f104` and `$abb2`.

Measured (oracle, idle full match, 929 frames): passes per frame 1 x 852, 0 x 50,
2 x 27; iterations 1 x 879, 0 x 50. p1_walk: 200 / 37 / 37.

The only unmodelled input is how long an iteration takes, which depends on the
68000's cycle cost of drawing. Musashi counts instructions' cycles without ST bus
timing, so the oracle's schedule is itself approximate; Hatari is the reference.

## Goals / Non-Goals

**Goals:** the simulation plays alone and is deterministic.
**Non-Goals:** cycle-accurate CPU or blitter cost modelling.

## Decisions

- Default schedule 1 pass / 1 iteration. Rejected for now: a load model that
  guesses frame cost from game state; nothing shows it can be made exact.
  Effect: a collapse takes 50 frames where a loaded original took up to 85.
- `tick([p1, p2])` uses the default; an explicit-schedule entry stays for replay
  and takes iteration spans, so pass counts follow from the rule above.
  A trace's zero-pass frames are expressed as they are today.
- The generator byte and `Ai` state move into `GameState`; stride is
  `frame as u8`. `ai::Surroundings` is built internally; its bonus fields are
  filled by `bonus-system`. `update` is split so player 1 steps, then the AI,
  then player 2.
- `new_match` (round-rules) seeds the generator from a caller-given frame value.
- Replay flags: computed opponent, own pacing; each gets its own `--min-agree`
  in `mise.toml` next to the existing ones.
- Validation: the idle full-match trace minted by `round-rules#1` (or here if
  earlier) and `bonus_code1.ndjson` carry `rng_6c5d`; older fixtures do not and
  their seeds are not in the tree, so they keep fed AI bytes.

## Risks / Trade-offs

- A stride read by a pass that crosses a VBL may differ from the sampled frame;
  group 1 measures this per call.
- Other users of the generator (bonus rolls) make computed replay diverge until
  `bonus-system` lands. That is expected and reported.
- Own-paced play differs from a loaded ST in collapse timing and random sequence.

## Open Questions

- **Owner decision:** is one pass per frame the faithful target, or should the
  original's slowdown of per-iteration work (collapse, falling check) be
  reproduced under load?
- "Replay no longer feeds pass counts" cannot hold for traces where the original
  fell behind without a cost model. This change keeps timing as declared data
  for those. Accept?
- What the pass schedule looks like on Hatari for the same seeds.
