# disc-oracle

Runs the Disc (Loriciel, 1990) game code under [Musashi] as a headless,
deterministic 68000 trace generator. Hatari remains the reference; this
exists so traces are cheap enough for a test suite.

    mise run oracle        # or: make -C oracle
    ./disc-oracle --seed ../seeds/match_challenge.seed \
                  --script script.txt --frames 300 \
                  --window 0x6a00 0x76c0 --trace out.ndjson

## Vendored Musashi

    https://github.com/kstenerud/Musashi
    commit 313ebf1bd9f4d0d93341eb5ce21fd8a119e9dbdd

Local changes are confined to `musashi/m68kconf.h`: the 010/020/040 cores are
switched off (the game is a plain 68000 ST, proven in Phase 0), and the
int-ack callback and instruction hook are pointed at `disc_int_ack` and
`disc_instr_hook`.

## The machine it emulates

Exactly what `reports/oracle-scope.md` measured the game to need:

* 1 MB of RAM as raw big-endian bytes — the same layout Hatari's `savebin`
  writes, so hashes and byte ranges are comparable by construction.
* Level-4 VBL once per frame, vectoring to `$8198`.
* An IKBD ACIA at `$FFFC00`/`$FFFC02` that emits joystick packets **on state
  change only** (`$FF`,joy1 / `$FE`,joy0) and raw key scancodes.
* Write-only stubs for the PSG (`$FF8800`-`$FF8807`), palette
  (`$FF8240`-`$FF825F`) and screen base (`$FF8201`/`$FF8203`), and read/write
  storage for the four MFP timer registers.

Anything else in `$FF8000`-`$FFFFFF` **aborts the run**, printing the address
and PC. `--permissive` downgrades that to a logged warning; a permissive run
that "passes" is still auditable because every forgiven access is on stderr.

Timer A **is** emulated (MFP source 13, vector `$4d`): it plays samples, and
its exit path writes below `$8000`, which an earlier version of this file
got wrong. A measured run enters its handler about 99 times a frame while a
sample plays (`scripts/sound_log.py`). Timer B **is** emulated too, in
event-count mode: it counts display lines and its two handlers (vector at
`$120`) write the lower palette bands of a match.

## CPU time: `--timing st|legacy`

**Why there are two.** `st` (the default) counts ST cycles, as below, and its
main loop drops video frames where Hatari's does. `legacy` is the oracle as it
was before that: Musashi's counts, no bus rounding or wait states, no Timer B
interrupt, a Timer A served from the next timeslice, a VBL raised one period
after the previous sample point. It is kept, cycle for cycle, because every
recording committed until then was made with it and has to stay reproducible:
they are still the original's code running, with the original's rules; only the
schedule of long iterations is not a real ST's. The scripts that make or check
those recordings pass `--timing legacy` (`scripts/oracle_timing.py`); compare
with Hatari, and make new recordings, with `st`. Under `legacy` the probes'
`cyc` is Musashi's cycles since the seed, and `--palette-out` runs the Timer B
handlers on the side, at no cost. See `reports/main-loop-pacing.md` §7.

The rest of this section is `st`.


Musashi counts 68000 cycles, not ST cycles. The oracle adds what the ST adds,
because whether an iteration fits in one video frame (160,256 cycles) depends
on it:

* every bus access waits for the next slot of 4 cycles, instructions with idle
  cycles included (`dbf`, shifts, indexed operands);
* an MFP interrupt and the VBL cost about 56 cycles to enter;
* MFP, PSG and ACIA registers have wait states.

Checked against Hatari per loop iteration (`scripts/cycles_hatari.py`,
`reports/main-loop-pacing.md` §7): the same frame and span for every iteration
of the idle match, work within −280 .. +352 cycles. It is not cycle-exact. The
wait-state figures are calibrated from Hatari's profiler, and the model covers
the instructions this game runs.

## The sampling-point contract

    state(N) = memory as it stands at entry to the VBL handler for frame N,
               with PC == $8198, BEFORE that instruction executes.

This is not observable from outside `m68k_execute()`: the interrupt dispatch
and the handler's first instruction happen inside one call, so an external
PC test always sees `$819c` and samples a frame late. The frame is therefore
emitted from inside Musashi's instruction hook, which does fire
pre-execution.

## Script format

    # comment
    j <frame> <joy1 hex> <joy0 hex>    joystick state at the start of <frame>
    k <frame> <scancode> <0|1>         key break(0) / make(1)

Both take an optional fifth column, decimal: the cycle of the frame at which
its packets arrive, in place of `--ikbd-delay` (the last line of a frame wins).

Joystick bits: `$01` up, `$02` down, `$04` left, `$08` right, `$80` fire.

[Musashi]: https://github.com/kstenerud/Musashi

## The joystick bytes of a pass

`pass_joy` (`$6c58`), `pass_joy2` (`$6c59`) and `pass_ai` are read at `$96c6`,
after the player dispatcher. A joystick report is an interrupt and can land
while the dispatcher runs, after a player read the byte. A frame in which that
happened has one more key, `pass_read`: `[$6c58, $6c59]` of each pass as the
dispatcher first read them. A replay takes it instead.

## Object columns

Each trace line ends, before `state_sha256`, with `barrier_6e17` (the mid-court
barrier: 255 while out, then 2 and 1 while its last drawings are erased, 0
absent), `pos_6e36` (the barrier's x, a multiple of 16; or the bonus tile's
position 0..7) and `life_6e38` (gate calls the barrier or tile still has).
Traces recorded before them lack the keys.

## Investigation flags (Part 10)

Two flags exist for reverse engineering rather than for validation, and both
answer questions that used to cost a Hatari debugger session each.

    --watch LO HI     report every write into [LO, HI) with the PC that made it
    --disasm ADDR N   disassemble N instructions from ADDR in the seeded RAM

`--watch` is the more useful of the two. "Who writes this address" is the
question this project asks most often, and one run answers it for a whole range
at once:

    ./oracle/disc-oracle --seed seeds/diff.seed --frames 215 \
        --trace /dev/null --watch 0x7596 0x7696

    watch frame  69  pc $00a34c  write.w $007648 = $0000
    watch frame  69  pc $00a354  write.w $007646 = $0000
    watch frame 118  pc $014bb8  write.w $007686 = $0000
    watch frame 169  pc $00a34c  write.w $007650 = $0001
    watch frame 207  pc $00a34c  write.w $007658 = $0001

Five writes into both tile banks across 215 frames, and the one at `$14bb8` is
the writer bd discr-b4q had been open on since Part 8. Reports go to stderr, so
`--trace` still works alongside; the report cap is 4000 lines.

`--disasm` runs Musashi's own disassembler over the seeded image and exits
without simulating. It is for addresses `scripts/ghidra/` has not reached --
a raw 1 MB image is mostly unreachable from any set of seeded entry points, and
re-importing to read twenty instructions costs ninety seconds.

## Recording one routine (Part 15)

Per-frame traces cannot check a routine that runs zero, one or two times a
frame and reads a PRNG. Two flags record a routine call by call instead.

    --probe PC LO HI     each time execution reaches PC, write one NDJSON line
                         {pc, frame, cyc, regs[16], lo, mem} with the bytes
                         of [LO, HI); `cyc` is the ST clock in cycles.
    --probe-out FILE     where those lines go

Probing a routine's entry and its caller's return address gives the state
before and after every call in ordinary play.

    --call ADDR IN OUT   run the routine at ADDR once per record of IN, each
                         from the pristine seed, and write the results to OUT
    --call-window LO HI  the memory a record replaces on the way in and
                         returns on the way out. Up to four.

A record of IN is the windows' bytes back to back. Interrupts stay masked and
the routine returns to a sentinel at `$ffff0`. A record of OUT is the same
windows after the call, then a status byte: 1 means it did not return within
2,000,000 cycles. `scripts/ai_calls.py` drives both flags.

## Colours (`--palette-out`)

The palette registers are write-only, so they are recorded only when asked:

    --palette-out FILE   one line per complete video frame:
                         {"frame":N,"colours":[16],"changes":[[line,reg,value]]}

`colours` is what display line 0 shows; `changes` are the later writes with the
display line each happened on. The VBL handler's writes (the top band, the
fades) are in `colours`. The two lower bands of a match are written by the
Timer B handlers at lines 40 and 125; a Timer A interrupt that delays one
moves its write to the next line.
Before the first write the registers hold the table at ($6c4e) of the seed (an
assumption: the seed records no palette). `scripts/oracle_palette.py` reads the
file.

The fades read the registers back. Under `--timing st` a read returns the
register's value whether or not the flag is given, so the flag only adds a file.
Under `--timing legacy` the registers can be read only with the flag: without it
such a read is unstubbed (it aborts, or with `--permissive` returns 0 and the
fade never ends), so a legacy trace of a run with a fade in it differs between
the two, and the one with the flag is the game's.

`--palette-black` (`--timing st` only) starts the sixteen registers at zero
instead of the table: what a match set-up is entered with, the exit before it
having cleared them (`$9802`). A run resumed at set-up takes it
(`scripts/match_probes.py`, `from_setup`).
