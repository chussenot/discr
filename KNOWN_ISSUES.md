# Known issues and corrections

Everything here was found empirically while building the pipeline; each entry
is something that did **not** behave the way the task brief or the Hatari docs
suggested, plus what the code does about it.

## Open in the game and its checks (2026-12-27)

Bead ids are in `bd`; this list is a snapshot.

### Fidelity

* **Own pacing** agrees with the original for 39 ticks of the idle match under
  ST timing (282 under the legacy timing), then needs a cycle-budget model: the
  original takes two frames when an iteration's work exceeds one
  (`reports/main-loop-pacing.md` §8, `tests/fixtures/pacing_cost_st.ndjson`:
  289 of 4,310 iterations are long). The game plays one pass per frame. Owner
  decision (discr-1e1.1.2.14).
* **Comparisons loosened for a sampling cause** (the trace samples memory at
  the VBL, which under ST timing can land inside an iteration):
  `tracecheck` accepts `discs[n].active` one too high on a row that opens a
  two-frame iteration when the next row shows the simulation's value; the ST
  training tests skip a first row sampled before its pass and accept a mid-pass
  value the next row confirms. None of that covers the generator, which is
  compared exactly: a VBL between two draws is declared (`<trace>.vbl.json`,
  `scripts/vbl_draws.py`).
* **Some `*_st` recordings replay but do not show the effect they are named
  for** (no shield in `power_shield_st`, no double damage in
  `double_damage_st`, 0-1 in `match_score_st`, no tie in
  `match_timeup_tie_st`): the recipes are timed in frames. The legacy files
  are the evidence for those effects until the recipes are re-timed.
* **`mise run oracle-check` differs in renderer scratch bytes** (`$733a`, the
  draw addresses at `$70b8`-`$70fb`) when a VBL lands inside the drawing, and
  its joystick differentials vary with the host's input timing
  (discr-1e1.1.2.15; `reports/main-loop-pacing.md` §8.4, §8.5). The differ
  stops at the first differing byte.
* **Every oracle recording committed before the timing correction**
  (discr-1e1.1.2.6) was made under the legacy timing (`disc-oracle --timing
  legacy`). Its game rules are the original's; its schedule of long iterations
  is not a real ST's. `reports/main-loop-pacing.md` §3 (oracle column), §4's
  figures, §5 and §6 rest on it.
* The default `--timing st` follows Hatari's schedule on the runs compared (§7),
  to about one sound interrupt, so a VBL that lands inside a routine can still
  cut it differently.
* In every recorded set-up the first loop iteration lasts two video frames;
  plain `tick()` does not model it, so own-paced draws differ from the start
  (discr-1e1.1.2.10).
* `bonus_code1`: an unexplained aim at row 21 was not reproduced elsewhere; its
  seed is lost (discr-1e1.1.2.7).
* A replay can be wrong when a joystick report lands during the dispatcher
  (discr-1e1.4.2.11).
* **Pause key:** the original pauses on `P` only; the app uses `Tab`, because
  the second key map needs `P` (discr-1e1.4.2.12, owner decision).
* The versus screen waits for fire on the original (`$92b6`, code-read); the app
  moves on by a timer (discr-1e1.4.1.12).

### Not verified

* **Nothing has been listened to, and the running window has not been looked
  at** (discr-1e1.3.1.7). Sound and pictures are checked by hashes, logs and
  frame comparisons only.
* Barrier: `barrier_match.ndjson` and its drawing are oracle-only
  (discr-1e1.2.4.12).
* Player 1 holding tile breaker, shield or long reach is covered by probes only
  (discr-1e1.2.4.13).
* Two-player series result and knock-out or lost-match endings not compared
  with Hatari (discr-1e1.5.1.15, discr-1e1.4.1.11).
* Four sound sites are code-read only: `$bf5e`, `$c01a`, `$c42a`, `$10bea`.
* Raw DMA load at `$42506` in `PROGRAM.HA` (discr-zg4); the NSQ player's
  two-screen swap (discr-0pr).

### Not drawn or not done

* The black the original shows while it loads from the floppy between front
  screens (96-276 VBLs on Hatari, varying between runs) is not reproduced; the
  fades themselves are the original's (`front_fades.ndjson`).
* The exit wipe lasts 20 VBLs, measured under the legacy timing; ST-timing
  recordings show 26-27.
* Opening music: the front end applies a sequencer tick at once; the original
  spreads it over the mixer's interrupts, 0.2 to 1.8 ms later (about 4 ms at
  the first). Nobody has listened to it (`original-audio` design, task 5.2).
* Credits: a key held over from the title is not counted as the original
  counts it (`credits_sampling.ndjson`).
* The frame gates' colours come from the oracle only, not from Hatari.

### Tooling

* **Hatari 2.6.1 segfaults** when a breakpoint's command file adds enough
  breakpoints to grow its table (discr-1e1.1.1.12.1).
  `scripts/hatari_replay.py` keeps one breakpoint armed at a time.
* `match_entrance.ndjson` no longer regenerates byte for byte
  (discr-1e1.2.3.7).
* Several fixtures come from seeds that no longer exist and cannot be rebuilt
  (`golden`, `tile_damage`, `p1_walk`, `handover`, `bonus`, `farbank`,
  `bonus_code1`; see each provenance file).

## Corrections to the starting assumptions

**`ramdiff.py` lives in `scripts/`, not the repo root**, and its CLI is
positional triplets (`OP fileA fileB ...`), not `changed(a,b)` expressions.
`scripts/analyze.py` calls it in that form.

**`hatari.cfg` did not exist**, and `~/.config/hatari/hatari.cfg` had
`[Joystick1] nJoystickMode = 1`. That is **not** keyboard emulation --
Hatari's enum is `0 = none, 1 = real stick, 2 = keys`. With the stock config
the cursor keys and Right Ctrl were delivered to the emulated machine as plain
ST *keyboard* scancodes and the game (which polls the joystick) never saw
them. The repo now ships its own `hatari.cfg` and additionally passes
`--joy1 keys` on the command line.

**The frame counter is at `$6ab4`, not `$6ab6`.** `$6ab6` is zero in every
dump taken in a match; `$6ab4` increments by exactly 1 per VBL and never
reverses (see the `disc_flight` table in `reports/findings.md`).

**The title screen needs SPACE, and the menu is joystick-driven, not
mouse-driven.** The arrow drawn on the menu is moved by joystick 1, and
joystick fire selects. There is no working mouse path at all (see below), so
no click coordinates were needed.

## Hatari 2.6.1 quirks the collector works around

**The debugger's `echo` command aborts the emulator.**
`hatari-debug echo anything` dies with
`hatari: ./src/str.c:240: Str_UnEscape: Assertion 's2 < s1' failed.`
Command replies are therefore bracketed with `evaluate #<n>` markers instead,
whose output (`#<n> (dec)`) is just as easy to find in the log.

**Debugger output is split across two streams with different buffering.**
Command output (`memdump`, `cpureg`, `disasm`, `evaluate`) goes to stdout,
while the `> cmd` echo and everything else goes to stderr. Piped, stdout is
block-buffered, so the merged log arrives out of order and reply markers show
up late or after the next command. Hatari is launched under
`stdbuf -oL -eL` to line-buffer both.

**Long debugger output pages, and the pager eats the next input line.**
A `disasm` over a wide range stops after N lines and swallows the following
socket command -- which was the reply marker, so the capture timed out. Two
mitigations: the shipped `hatari.cfg` raises `nDisasmLines`/`nMemdumpLines` to
200, and `dbg_capture()` re-sends its end marker once at half the timeout.

**`statesave` prompts before overwriting.** With stdin on `/dev/null` the
prompt is answered with EOF and the save is silently cancelled, while the
command appears to hang. `statesave()` unlinks the target first.

**The control socket has no mouse-motion event.** `hatari-event` supports only
`doubleclick`, `rightdown`, `rightup`, `keypress`, `keydown`, `keyup`, and its
keys are injected as ST scancodes straight into the IKBD, bypassing Hatari's
SDL-level joystick emulation entirely. Joystick input therefore has to be real
X key events, which is why the collector runs Hatari on an Xvfb display and
injects with XTEST. That is also what makes the pipeline headless --
`SDL_VIDEODRIVER=dummy` was not needed or tried, since Xvfb already works and
keeps XTEST available.

**Injected mouse input never reached the emulated machine.** XTEST pointer
warps and button presses do reach Hatari (`F11` toggles fullscreen, and a
button press shows up as an IKBD joystick-0 fire packet), but the ST mouse
pointer never moved, with or without `hatari-shortcut mousegrab`. Not chased
further, because the game turned out not to need the mouse. If a future
scenario does, this is the open problem.

**The game writes to the floppy image.** Without `--protect-floppy on` Hatari
logs `Updated the contents of floppy image ...` on exit. The collector always
passes it; do not remove it.

## Game behaviour that constrains the scenarios

**TRAINING is a poor capture target.** Its first stage has no opponent and no
throw of theirs, so `disc_flight` and `tile_hit` run with `mode: challenge`.
(This used to read "TRAINING never serves the disc": retracted. In the third
stage the opponent serves every few seconds,
`tests/fixtures/training_hatari.ndjson`.)

**A CHALLENGE round is short.** Standing still loses quickly -- roughly 300 to
500 frames from the cached savestate. Scenario windows have to fit inside
that. `collect.py` records `in_match` next to every dump so the analyzer can
tell when a dump was taken after the round ended, and prints
`(NOT in match!)` when it happens.

**The attract loop is not on a fixed schedule.** Waiting a fixed number of
VBLs for the menu is unreliable; SPACE is only accepted once the title screen
has finished loading. `navigate_to_match()` taps SPACE repeatedly and detects
each screen from the framebuffer instead (see the signature constants at the
top of `collect.py`).

## Accuracy of the timing

`wait_frames()` polls `evaluate VBL` over the control socket rather than
stopping the emulator, so a wait lands within about one frame of its target
rather than exactly on it. This is deliberate: stopping at a breakpoint would
drop Hatari into the debugger's readline loop, and the collector has no stdin
to get it back out. Every dump records the VBL it was actually taken at, and
`analyze.py` normalises deltas by the real gaps, so the imprecision does not
affect the analysis.

---

# Part 5 additions

## More Hatari 2.6.1 debugger quirks

**`memdump` ranges need a dash, not a space.** `m w $7616 $76b6` answers
`Invalid count 0!`; the syntax is `m w $7616-$76b6`. Same for `find` and
`disasm` takes the two-argument form.

**`b pc = $addr` breakpoints work -- my Part-5 note here was wrong.**
I recorded that a conditional breakpoint on `pc` was accepted but never
triggered. Re-tested in Part 6 against known-good addresses: `b pc > $1000`
fires immediately, `b pc = $8198` fires once per frame, and the `a <addr>`
shorthand does the same. The Part-5 failure was `b pc = $f650`, and `$f650`
is **not an instruction boundary** -- it came out of a chunked disassembly
that had misaligned (see the next entry). So the breakpoint was correct and
the address was wrong, which is itself a useful signal: if a `pc =`
breakpoint never fires on an address you believe executes, suspect your
disassembly alignment before you suspect Hatari.

**Chunked `disasm` misaligns.** Disassembling `$f400-$f600`, `$f600-$f800`, …
and concatenating produces plausible-looking but wrong instructions wherever a
chunk boundary lands mid-instruction — two different decodings of the same
addresses ended up in the same listing. Disassemble one continuous stream
instead: `disasm $a200` once, then bare `disasm` repeatedly, which continues
from where the previous one stopped. `scripts/collect.py` does not wrap this;
the probe scripts verify alignment by checking that known-good instruction
addresses appear in the output.

## The savebin sampling floor, and the way around it

Hatari services the control socket **once per emulated frame**, so every
`savebin` costs about two frames no matter how small the range. `--slowdown`
does not help — measured at slowdown 1, 4 and 8, the rate stayed at 0.5 dumps
per frame, because the cost is in frames, not wall time. This is the real
reason Part 4's `disc_flight` could only sample every ~14 frames and wrongly
concluded that no disc coordinate was stored.

The fix is to stop round-tripping: `lock memdump <addr>` plus
`b VBL ! VBL :trace :lock` makes Hatari write one memdump per VBL into its own
log, with no socket traffic at all. `Hatari.frame_trace()` wraps this and
returns one snapshot per frame; it captures whatever `nMemdumpLines` allows,
3200 bytes with the shipped `hatari.cfg`. Verified gap-free over 119
consecutive VBLs.

## Game behaviour

**A CHALLENGE round from the cached savestate lasts only ~300-500 frames.**
The player does nothing and loses. Traces have to fit inside that; `frame_trace`
windows of 60-120 frames are comfortable, longer ones are not. `in_match` is
recorded next to every dump so the analyzer can discard anything captured after
the round ended.

**`navigate_to_match` must not fire during floppy loads.** Blind fire presses on
a black loading screen get swallowed or land inside the match that is loading,
which is how an early CHALLENGE savestate ended up two seconds from the end of
a round. Navigation now checks for a dark screen and waits instead of firing.

## Not established

**Resolved.** Both players' throws are modelled and measured
(`openspec/changes/player-one-offense`, `live-opponent-animation`;
`tests/fixtures/p1_throw.ndjson`, `p1_run.ndjson`, `match_p2.ndjson`). The
paragraph below is the history of the question.

**No throw handler was identified**, because no scenario ever gets the player
into possession of the disc: TRAINING never serves it, and in CHALLENGE the
opponent starts with it and wins before our idle player touches it. What the
code shows instead is that all 8 disc records are created once per round by
the initialiser at `$aa50`, and thereafter a disc's X velocity is *steered*
(nudged +/-1 per frame toward a player-derived aim point, clamped to [-2,+2])
rather than re-launched. Whether a player-side "throw" writes the record
directly, or only sets the aim that the steering code converges on, is open.
Answering it needs a scenario that actually plays well enough to catch the
disc — the aiming problem that also blocked `tile_hit`.


---

# Part 6 additions (disc-oracle)

## Hatari

**The CPU profiler cannot be driven over the control socket.** `profile on`
followed by any wait reports "no activity" for every region. Profiling
collects only while the debugger is in control between an explicit continue
and the next breakpoint; each one-shot `hatari-debug` command enters and
leaves the debugger, which resets the buffers ("Freed previous CPU profile
buffers" appears on every command). Even a pure wall-clock sleep with no
debugger contact collected nothing. Use breakpoints and `--trace` instead --
`b pc > $dfffff :trace :lock` answered the "does it execute ROM" question in
one run.

**`memdump`, `find` and friends want a dash, not a space.** `m w $7616 $76b6`
answers `Invalid count 0!`; the syntax is `m w $7616-$76b6`.

**A breakpoint cannot be used to *stop* at an instant.** Arming
`b pc = $8198 :trace` and then sending `hatari-stop` lands wherever the
emulator is some milliseconds later -- measured as SR=$2309/IM=3 instead of
the $2404/IM=4 that holds at the VBL handler entry, i.e. already several
instructions into the handler. To capture state AT an instant, use the
breakpoint's `:file` action, which runs debugger commands at the hit. That is
how `Hatari.seed()` gets a frame-exact RAM image and register set.

## Musashi

**`m68k_end_timeslice()` does not abort the current instruction.** It zeroes
the cycle budget, which is tested at the top of the execute loop, so the
instruction that was about to run still runs. Stopping from the instruction
hook therefore lands one instruction late.

**`PC == $8198` is not observable from outside `m68k_execute()`.** The
interrupt dispatch and the handler's first instruction happen inside a single
call, so an external `if (PC == target)` loop stepping with `m68k_execute(1)`
always sees `$819c`. Both of these showed up identically -- as `$6ab4`
advancing by 2 per frame instead of 1 -- and both are fixed by *sampling* from
inside the instruction hook (which does fire pre-execution) rather than trying
to stop there.

## Emulating the IKBD

**The ACIA must not deassert its interrupt on acknowledge.** It stays asserted
for as long as a byte is waiting in the receive register, and the handler
clears it by reading `$FFFC02`. The game's decoder is a two-interrupt state
machine -- `$FF` re-points vector `$118` to `$83b2`, and the *next* interrupt
reads the joystick state byte -- so clearing on acknowledge means the second
interrupt never happens and `$6c58` never changes.

**Packets do not arrive on the frame boundary, and the offset is now
measured.** The IKBD is a 7812.5-baud serial device with no relationship to
the VBL. Two measurements:

* ACIA handler entry (`$8370`) is **uniform across the frame** -- 24 samples
  spread evenly from FrameCycles 15960 to 153184, deciles at roughly even
  spacing.
* The game **consumed `$6c58` at ~23200 cycles (scanline ~45)** in the run
  first measured (the read moves with the load: median 20,700, p99 89,508 under
  ST timing, `reports/main-loop-pacing.md` §8.4). Found by
  bisecting `--ikbd-delay` against the Hatari reference: frames of exact
  agreement step from 61 to 364 between 23125 and 23312, and the high plateau
  extends to at least 159000.

Queuing at the frame boundary therefore makes the player react one frame early
-- `$6cae` = `$14` (walking) while the reference still shows `0` -- even though
`$6c58` itself matches, which is a confusing way for the bug to present. The
default delay is half a frame (80128), in the middle of the measured plateau.

**The residual is a genuine nondeterminism, not a modelling gap.** Arrivals
are uniform, so about **one real change in six is consumed an iteration apart**
from any fixed delay's, half a frame being the best of them (§8.4). A script
line can carry the measured arrival cycle instead
(`scripts/oracle_captures.py`); without it, disc-oracle trades the coin flip
for reproducibility deliberately.

Neither of these is visible with an idle input script. Both appeared on the
first frame of the first scripted joystick run.

## Method

**Disassembling a handler's hot path is not disassembling the handler.**
Phase 0 read Timer A's 12-instruction loop, saw only PSG writes, and concluded
the timer could be skipped. Its exit path -- eight bytes further on, taken once
per sample -- clears two bytes below $8000. The differential phase found it
immediately. Read to the `rte`, on every branch.


---

# Part 8 additions

## The validated-window law (a permanent property, not a bug)

Agreement length between disc-oracle and Hatari falls as input density rises,
and always ends the same way: the video double-buffer pointers desync one
frame before everything else.

| programme | joystick changes | frames of tier-1 agreement |
|---|---|---|
| idle, from the original CHALLENGE seed | 0 | 275 |
| `leftright` | 4 | 256 (zero divergences; the run ended) |
| `rightpause` | 4 | 109 |
| `sweep` | 8 | ~364 |
| `rightfire` | 83 | 116 |
| idle, from the relayed `rally_f100` seed | 0 | 30 |

**It is input density that costs window, not scene activity.** The "quiet
seed" theory -- fewer live discs buys a longer window -- did not survive
measurement: live-disc counts inside every validated prefix show the quietest
stretch is always the *beginning*, because discs accumulate, so "quiet and
late" does not exist. Meanwhile `leftright` with four joystick changes held
256 frames while `rightfire` with 83 collapsed to 116. Keep programmes sparse.

## Realigning after a dropped frame does not work

Tempting and wrong. At a divergence the oracle really is one frame ahead --
shifting it back leaves exactly 4 differing bytes, all of them per-frame
counters (`$6ab4`, `$6ab6`, `$6c81`) off by exactly one. But the alignment
holds for a single frame and then collapses (64, 59, 116, 32 stray bytes on
the following frames). Once the game's own timing counters differ, the two
runs take different paths rather than the same path offset in time.
`oracle_diff.py --tier2` implements the realignment with a counter-confirming
guard and prints that evidence table when it refuses. It has never accepted a
realignment, and no result in this repo rests on one.

## Seeds must not be minted mid-press

A seed frozen while a key is held bakes `$6c58 = $80` into the image. A
reference trace then decodes the release a few frames later while a replay
running a different script never does, and verification fails on the joystick
byte for a reason that has nothing to do with emulation. `seed_relay.py` waits
for the decoded byte to settle, `seed()` records it as `joystick_6c58`, and
relay refuses to mint with input held.

## A nested key can shadow the one you are checking

A relayed seed records its parent's hash, so its JSON contains two `"sha256"`
keys. disc-oracle matched the first one it found -- the parent's -- and
rejected a perfectly good seed. The nested key is now `parent_sha256`, and the
check scans every occurrence rather than the first.


## Seed relay has a structural failure rate

Minting costs a 1 MB `savebin`, which takes about five emulated frames, and the
reference trace can only start afterwards. If Hatari drops a frame inside that
gap -- which it does, being the busier emulator -- the seed and the reference
start one frame apart and the oracle can never match from it. `quiet_f100`
failed exactly this way: oracle frame 4 matches the reference's frame 0 to
within the per-frame counters, frame 5 differs in 70 bytes.

There is no fix with the current capture path, so relay is best-effort: mint,
verify, and expect to discard some. `seeds/MANIFEST.md` records rejected seeds
rather than dropping them silently, because a rejected seed's **Hatari
reference is still ground truth** even though the seed is useless to the
oracle.

## Phase 0's "no FDC during a match" needs a qualifier

It was measured over 30 frames early in a round and is true there. Run long
enough for the round to *end* and the game does touch the FDC: disc-oracle
aborted on an unstubbed `write.w $ff8606` (DMA mode/status) at PC `$000162`
during a 400-frame `leftright` run. The abort-by-default rule caught it instead
of returning 0 and producing a plausible-but-wrong trace. Keep oracle runs
inside the round, or stub the FDC before extending them past it.

# main-loop-pacing additions (the opponent inside the simulation)

## How many draws a spinning blind throw makes is CPU time (`$da0e`)

The opponent's blind throw draws until it gets a usable stick value. With the
generator's low nibble in C..F and a stride that is a multiple of 16 it never
does, and the ST spins until the VBL adds one to `$6ab4`. disc-core does the
same: the stick (0) and the generator's low nibble follow, the stride stays
bumped for the rest of the frame, and the frame is lost (no iteration starts in
the next one).

What it cannot compute is the number of draws before the VBL, and so the
generator's high nibble. A draw costs 80 cycles; recorded counts run from 985
to 2,008 (the same opponent at the same row, four input scripts: 1,657, 1,698,
1,698, 1,705). With a stride of `$20` the result depends on that count modulo 8,
so an error of a few hundred cycles changes it, while the oracle itself matches
Hatari only to -280..+352 cycles an iteration (`oracle/README.md`).

* In a game with no recording the VBL lands after 256 draws (`SPIN_DRAWS`).
  The value is not a measurement of the ST.
* A replay declares the recorded count (`GameState::declare_vbl`,
  `<trace>.vbl.json`) and reproduces the generator exactly.
* The lost frame is charged under own pacing only where the VBL was not
  declared; declared timing says itself which frames start an iteration.

---

# Front-end captures (match-hud-and-screens 3)

**`hatari-event keydown 1` presses the 1 key, not Escape.** Hatari reads a
one-character argument as that character. Send `0x01`.
`scripts/screens_hatari.py` does; `collect.py`'s `stkey("Escape")` still sends
`1` (no caller uses it).

**Breakpoint conditions take no parentheses.** `(d3 & $ffff) = 5` is refused
with "Unrecognized number prefix"; write `d3 & $ffff = 5`. The refusal is only
text in the log: check for "added", or the breakpoint is silently absent.

**A joystick press in fast forward can vanish.** Press and release can reach
Hatari between two polls. Turn `--fast-forward` off around the press.

**Credits and menus listen only when they are drawn.** A key sent while a file
loads is lost; tap until the next screen's breakpoint hits.
