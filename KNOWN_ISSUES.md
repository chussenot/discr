# Known issues

What is open in the game, what is not verified, and what bites in the tools.
Each issue appears once. Bead ids are in `bd`; an entry without one has none
open. A snapshot of 2026-12-27.

* [Decisions waiting for the owner](#decisions-waiting-for-the-owner)
* [Fidelity gaps](#fidelity-gaps)
* [Verification gaps](#verification-gaps)
* [Loosened comparisons](#loosened-comparisons)
* [Tooling](#tooling)

## Decisions waiting for the owner

* **Own pacing** (discr-1e1.1.2.14; discr-1e1.1.2.9 is blocked on it). The game plays one pass per video frame.
  The original takes two frames when an iteration's work exceeds one (160,256
  cycles). Options: a cycle-budget model in the simulation; keep one pass per
  frame (recommended in the bead); another. Figures under
  [Fidelity gaps](#fidelity-gaps).
* **Which scratch words `oracle-check` may ignore** (discr-1e1.1.2.15). The
  list holds the five ranges measured before the decision. Others of the same
  kind differ now and then and are not on it, so the check still fails on them:
  see [Verification gaps](#verification-gaps). Add them (recommended: the four
  of `main-loop-pacing.md` §9, one entry each), or leave them failing.
* **The black during floppy loads** (discr-1e1.4.1.25). Reproduce a fixed
  length, or leave it out as now.
* **Decoy files and other image formats.** The decoy files in
  `assets/original/`: replace with true contents, or delete. Support for a
  `.zip` / `.st` image for players without the `DSC` file: wanted or not
  (`offline-asset-pipeline` design).
* The `input-devices` design asks the owner to accept that a press and release
  between two passes is delivered, where the original drops it.
* **Smaller questions from the archived designs**, none answered, no bead. The
  current behaviour is in brackets: keep ratings across restarts (not kept);
  offer the manual's eight-match variants (no; recommended no); a CRT or 4:3
  pixel option (square pixels); `DISC.PCH`, which is not the original's (left
  out); keep the floppy's pauses in the opening (not kept).

Decided on 2026-12-27: the original's files stay in git (`mise run
strip-originals` removes them from tracking on request); no gamepads; `Tab`
stays the pause key; the logo hold and the sound mixing stay as they are; the
title plays the original music; `oracle-check` ignores
renderer scratch words in long iterations, counting them, and replays the
joystick arrivals.

## Fidelity gaps

What the game does differently from the original.

* **Slowdown under load is not reproduced.** Stepping on its own draws under ST
  timing, the simulation follows the idle match for 39 ticks (282 under the
  legacy timing). 350 of 3,811 measured iterations take two frames, none more
  (`reports/main-loop-pacing.md` §8.2). A fitted cycle model still misplaces 12
  of those 3,811 with its inputs read from the oracle (§8.3); an exact one is
  estimated at about 1,000 annotated basic blocks. Decision above.
* **Blind-throw spin** (`$da0e`). The opponent redraws until the VBL changes
  the stride. The stick, the stride and the lost frame are computed; the number
  of draws before the VBL is CPU time (what is left of the frame, at 80 cycles a
  draw) and sets the generator's high nibble. A game with no recording takes
  1,759 (`SPIN_DRAWS`), the median of twelve spins in play, 1,689 to 1,799
  (`spins_in_play_st.ndjson`); the original's count differs from call to call.
  A replay is given the count, and whether the VBL falls between that draw's
  `add.b $6ab5` and its store (`<trace>.vbl.json`, `"mid"`).
* **A VBL inside a match's first pass** splits the generator's stride (measured
  against opponents 5, 6, 7, 9 and others): the game here takes it whole, a
  replay is given the count.
* **The black while loading from the floppy** between front screens is not
  reproduced: 96 to 276 VBLs on Hatari, varying between runs
  (`front_fades.ndjson`). The fades and the shorter blacks are the original's.
* **Opening music**: the front end applies a sequencer tick at once; the
  original spreads it over the mixer's interrupts, 0.2 to 1.8 ms later (about
  4 ms at the first).
* **Exit wipe**: 20 VBLs with no sample and no control moving, 28 with a sample
  all through, and one VBL more for each silent step in which a key or joystick
  goes down or up, as on Hatari (`wipe_keys_st.ndjson`).
* **Controls**: keyboard play is an addition. `Tab` pauses (the original: `P`,
  which the second key map needs; decided, discr-1e1.4.2.12). `R` restarts a
  match, also an addition. No gamepad support (the owner's decision, 2026-12-27). A tap shorter than a pass is
  delivered; the original drops it.
* **Points are not saved** between runs of the app. The original writes them
  to the floppy (`$15556`, code-read).

## Verification gaps

What is true only against the oracle, or never compared.

* **Most recordings are oracle only** (`disc-oracle`, the original code run
  headless). Each `tests/fixtures/*.provenance.md` says whether Hatari was
  used. In particular no `*_st` recording or ST frame capture was compared with
  Hatari; each `_st` recording named for an effect shows it, asserted by a
  test (`st_effects.rs`, `p1_st.rs`).
* **Recordings without the `_st` suffix use the legacy timing**
  (discr-1e1.1.2.6): their game rules are the original's, their schedule of
  long iterations is not a real ST's. `reports/main-loop-pacing.md` §3 (oracle
  column), §4's figures, §5 and §6 rest on it.
* **`--timing st` is not cycle-exact**: it follows Hatari's schedule on the
  runs compared (§7), to about one sound interrupt, so a VBL that lands inside
  a routine can cut it differently.
* **`mise run oracle-check`** (discr-1e1.1.2.11, .15, .24) passed three times
  out of three on the final code, with fresh references, 2026-12-27 (393 or 394 frames of the
  400-frame runs, 253 or 254 of `leftright`, 135 of the relayed seed; nothing
  differed and nothing was ignored). **It does not always pass**: a disc's
  scratch word that is not on the ignore list, `$6e64-5`, stopped `leftright`
  at frame 173 in 3 of 54 runs. With other seeds (other `settle` times)
  `sweep` has stopped at frame 307 (`$6e6e-f`, floor 360), and two `right+fire`
  runs parted at frames 175 and 208, past their floor of 112, because one
  iteration was long on Hatari and not in the oracle; such a run then fails
  on a listed byte in a one-frame iteration (`main-loop-pacing.md` §9).
* **Raster split one line late** in 12 ST-timing frame captures: Hatari's
  handlers write after the line's picture too (5 of 630 idle frames on line 40,
  23 on line 125; `raster_split_hatari.ndjson`). The 12 pictures themselves were
  not compared.
* **Frame colours** come from the oracle's palette record, not from Hatari
  (the two-player palette and the front screens do).
* **Sound**: four sites that start a sample are code-read only (`$bf5e`,
  `$c01a`, `$c42a`, `$10bea`; 25 of 29 are reached by a recording). The effects
  have not been compared cue by cue with the original by ear.
* **Opening music** (discr-1e1.6.1.11): its volume register writes equal a
  Hatari recording; nobody has compared it with the original by ear.
* **The owner played the game** on their own machine on 2026-12-27 (one match
  won, one lost) and found picture, sounds, keys and pace right. That run had a
  silent title. It was a confirmation at play, not a comparison with the
  original.
* **The keyboard is not two joysticks on the menus**: port 1 takes either
  player's keys there, so player two's fire also leaves the title and chooses
  on the player count, which the original's joystick 2 does not
  (`joy2_held.ndjson`).
* **A fire held from a one player result starts TRAINING**, as on the ST
  (`result_fire.ndjson`), but sooner: the original reads the floppy for about
  two seconds first, and a button let go then is not taken. The app has no such
  pause, so holding fire past its half second fade out is enough.
* **Versus screen reached from the menus**: the app does not pass the fire
  that leaves it to the match; the original leaves the bit set (code-read).
* **Not measured**: a report in the frame a wipe step is swapped is
  counted for the next step (the length is the same).
* **Code-read only**: the cap of 16383 points; that two-player and abandoned
  matches give none; no clearing of fire when a player has more discs out than
  the cap. Not measured: a report arriving between the two passes of one
  frame.
* **What the opponent reads from renderer memory** at disc x = 9, and what is
  carried between matches, are oracle only, on synthetic states for the former.
* **Older traces feed the joystick byte as it stood after the dispatch**, and
  can be wrong on a pass during which a report landed. Newer ones record the
  byte each player read.

## Loosened comparisons

Each exists for a measured cause. None covers the generator `$6c5d` in the ST
tests, which is compared exactly: a VBL between two draws is declared
(`<trace>.vbl.json`, `scripts/vbl_draws.py`).

* **`oracle-check`'s ignore list** (`scripts/oracle_diff_ignore.json`; owner,
  2026-12-27): five ranges of renderer scratch (`$70b8-9`, `$70d6-7`,
  `$70f4-5`, `$70fa-b`, `$733a`), only in frames of a two-frame iteration,
  counted in the output. A listed byte differing in any other frame fails the
  run. `--strict` turns the list off.
* **`tracecheck`'s disc count.** It accepts `discs[n].active` one too high on a
  row that opens a two-frame iteration when the next row shows the
  simulation's value: the count is taken down by the draw, after the VBL may
  have sampled. The whole-match test replay has the same rule.
* **Rows torn by the VBL, ST training tests** (`crates/disc-tools/src/computed.rs`).
  A first row sampled between `$96b6` and its pass is not compared field by
  field; a value sampled mid-pass is accepted when the next row shows the
  replay's.
* **ST frame gate, raster band** (`compose::gate`, `_st` captures only): either
  edge of a band may start one line late. Every other line and pixel is exact.
* **What a replay feeds** and does not compute: the joystick bytes, which
  frames start a loop iteration (except under `--own-pacing`), `player+$12`,
  `+$6e`, `+$70`, the disc's owner byte; `$6c5d` under `--resync rng`.
  `--skip-waived` also resyncs player 2's rows.
* **Gates that stop before their recording's end** (`mise.toml`; seven of the
  `tracecheck` runs):

  | recording and mode | ticks | stops because |
  |---|---|---|
  | `handover`, with and without `--skip-waived` | 269 of 449 | a bonus tile is placed (`tiles[4].hp`); a fed replay cannot roll it |
  | `farbank` | 281 of 294 | the same (`tiles[8].hp`) |
  | `match_idle`, own pacing | 282 of 928 | no cost model |
  | `match_idle_st`, own pacing | 39 of 632 | no cost model |
  | `bonus_code1`, computed, with and without `--resync rng` | 1,024 of 1099 | after the round (`players[0].world_x`) |

## Tooling

### Recordings and seeds

* Several fixtures come from seeds that no longer exist and cannot be rebuilt
  (`golden`, `tile_damage`, `p1_walk`, `handover`, `bonus`, `farbank`,
  `bonus_code1`; see each provenance file).
* `handover` and `farbank` cannot be regenerated (their seed is gone). The
  fall, gap and hit recipes write the committed files again.
* **The legacy recordings made from set-up carry an endless fade**
  (`match_whole`, `match_walk`, `match_entrance`, `match_report*`): the recipe
  resumes the seed with `$6c4a` still set, which the game never does, and a
  legacy recording is never regenerated, so its exit wipe and the cost of every
  third VBL are not the original's. The `*_st` recordings are entered as the
  game enters a set-up (bd discr-1e1.1.2.26).
* **A change of `$6c58` is not a report.** The game clears the fire bit it has
  used (`$f606`, `$f81a`, `$fb90`). `oracle_diff.py` records every report at
  `$83b2` / `$83b8` with its cycle and byte, and refuses a reference without.
* **Seeds must not be minted mid-press.** A seed frozen while a key is held
  bakes `$6c58 = $80` into the image. `seed_relay.py` waits for the byte to
  settle, `seed()` records it as `joystick_6c58`, and relay refuses to mint
  with input held.
* **Seed relay fails structurally at times.** A 1 MB `savebin` takes about five
  frames; if Hatari drops a frame in that gap, seed and reference start one
  frame apart and the oracle never matches. Mint, verify, expect to discard
  some; `seeds/MANIFEST.md` records rejected seeds, whose Hatari reference is
  still valid.
* A relayed seed's JSON holds its parent's hash as `parent_sha256`; the oracle
  checks every `sha256` occurrence (a nested key once shadowed the right one).

### disc-oracle

* **Keep runs inside the round.** A match touches the floppy once it ends; the
  oracle aborts on the unstubbed `write.w $ff8606` rather than returning 0.
* **`m68k_end_timeslice()` does not abort the current instruction**, and
  `PC == $8198` is not observable from outside `m68k_execute()`: sample from
  the instruction hook, which fires before execution.
* **The ACIA must stay asserted while a byte waits** and be cleared by reading
  `$FFFC02`. The game's decoder takes two interrupts (`$FF` re-points vector
  `$118`), so clearing on acknowledge loses the second.
* **IKBD packets arrive anywhere in the frame.** Arrivals are uniform; the game
  reads `$6c58` at a median 20,700 cycles. The default delay, half a frame
  (80,128), is the best constant: about one change in six is still consumed an
  iteration apart. A script line can carry the measured arrival cycle
  (`reports/main-loop-pacing.md` §8.4). Invisible with an idle input.
* **Realigning after a dropped frame does not work.** At a divergence, shifting
  back a frame matches for one frame and then falls apart.
  `oracle_diff.py --tier2` implements it with a guard and has never accepted
  one.
* **Retracted: the "validated-window law"** (agreement with Hatari falling as
  input density rises, as a permanent property). It was measured with the
  oracle's wrong CPU time (§7).
* **Disassemble a handler to its `rte`, on every branch.** Timer A's loop looks
  like PSG writes only; its exit path writes below `$8000`.

### Hatari 2.6.1

* **It segfaults** when a breakpoint's command file adds enough breakpoints to
  grow its table. `scripts/hatari_replay.py` keeps one armed at a time.
* `hatari-debug echo` aborts the emulator; replies are bracketed with
  `evaluate #<n>` instead.
* Debugger output is split between stdout (command output) and stderr, so run
  it under `stdbuf -oL -eL`.
* Long output pages and the pager eats the next command: `hatari.cfg` raises
  `nDisasmLines` / `nMemdumpLines`, and `dbg_capture()` re-sends its end marker.
* `statesave` prompts before overwriting; with no stdin the save is silently
  cancelled. `statesave()` unlinks the target first.
* The control socket has no mouse motion, and its key events bypass joystick
  emulation: joystick input has to be real X key events (XTEST on Xvfb).
  Injected mouse movement never reached the ST; not chased, the game does not
  need it.
* `hatari-event keydown 1` types the `1` key, not Escape (send `0x01`).
  `collect.py`'s `stkey("Escape")` still sends `1`; `screens_hatari.py` does
  not.
* Breakpoint conditions take no parentheses (`d3 & $ffff = 5`); the refusal is
  only text in the log, so check for "added".
* A joystick press in fast forward can vanish: turn it off around the press.
* `memdump` and `find` ranges need a dash (`m w $7616-$76b6`), not a space.
* `b pc = $addr` works; if it never fires, the address is probably not an
  instruction boundary. Chunked `disasm` misaligns: disassemble one continuous
  stream.
* A breakpoint cannot stop at an instant: `hatari-stop` lands milliseconds
  later. Use the breakpoint's `:file` action, as `Hatari.seed()` does.
* The control socket is serviced once a frame, so each `savebin` costs about
  two. For per-frame traces use `lock memdump` with `b VBL ! VBL :trace :lock`
  (`Hatari.frame_trace()`, 3200 bytes a frame with the shipped config).
* The CPU profiler cannot be driven over the control socket.
* The game writes to the floppy image: keep `--protect-floppy on`.

### Driving the original

* The repository's `hatari.cfg` and `--joy1 keys` matter: in Hatari
  `nJoystickMode = 1` is a real stick, so the stock config delivers the cursor
  keys as ST scancodes the game never reads.
* The title needs Space; menus are joystick-driven. The keyboard moves nothing
  in them. Credits and menus listen only once drawn: tap until the next
  screen's breakpoint hits.
* The attract loop has no fixed schedule, and a blind fire during a floppy load
  is swallowed or lands in the match: `navigate_to_match()` detects each screen
  from the framebuffer.
* An idle CHALLENGE round from the cached savestate lasts about 300-500 frames;
  `collect.py` records `in_match` beside each dump.
* TRAINING is a poor capture target for disc flight: its first stage has no
  opponent throw (the third stage's serves every few seconds).
* `wait_frames()` polls `evaluate VBL` and lands within about a frame; each dump
  records the VBL it was taken at.
* The frame counter is `$6ab4` (`$6ab6` is zero in a match).
* `ramdiff.py` is `scripts/ramdiff.py`, with positional triplets
  (`OP fileA fileB ...`).
