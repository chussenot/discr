# music_ticks.ndjson -- every write of the player to the sound chip, placed

openspec `original-audio` task 5.2 (bd discr-1e1.6.1.5). Hatari only, the same
run setup as `music.provenance.md` (same disk, TOS and configuration; no WAV):

    python3 scripts/music_hatari.py --work <scratch dir> --no-wav \
        --events <scratch> --ym <scratch>

Numbers and hashes only; no sample or volume value is committed.

9600 lines, one a sequencer tick: the whole first pass (9216) and two bars of
the second. 1207524 register triples (A, B, C) are hashed.

`[pairs, sha, writes]`

- `pairs`: mixer interrupts since the player started, when the sequencer looks
  for samples that have run out (`$1bea`). Read from the mixer's own counter,
  `($258c).w / 2`, unwrapped.
- `sha`: sha256 (8 hex digits) of the register values written for the samples
  from the previous line's `pairs` to this one's. Interrupt n writes the second
  sample of pair n-1 and the first of pair n.
- `writes`: four characters for each place the sequencer touched a voice since
  the previous line: a letter (`b` table `$1a4c`, `c` position `$1352`, `d`
  step `$1356`, `e` sample `$135a`, `f` note off table `$1a6a`, `g` note off
  step `$1a72`, `h` position read `$1c00`, `i` `$1c0a`, `j` `$1c1a`, `k`
  `$1c22`), the voice (0-3), and in two hex digits how many interrupts before
  `pairs` the write landed. The breakpoint stops before the writing
  instruction.

## Why the writes are placed

The mixer's interrupt takes more than half the processor, and it nests in the
sequencer's (`SR` `$2500`): a tick's work is spread over several pairs, and a
note's four fields land one at a time. The test
(`crates/disc-app/src/audio/music.rs`,
`the_registers_are_the_recording_s_sample_for_sample`) puts each of the port's
writes where the recording has it; the values, the voice and which samples have
run out are the port's. The port alone applies a tick at once; it ends each
tick 2 to 17 pairs (0.2 to 1.8 ms) before the original has finished it.

## What varies between runs

The floppy's timing moves where the interrupts fall, so the file differs from
run to run. The run committed here matches the port in every sample. One
earlier run of the same script (a longer one, not kept) matched in all but 10
of 1547006 samples: 5 pairs, each at a note's start where the count put a
mixer interrupt between the write of the volume table and that of the
position, and the chip's value was that of the new position and step. Why the
count and the value disagree there is not known.

The breakpoints carry `($1ac8).l = $53790000` (the player is in memory):
`PROGRAM.HA` runs code at the same addresses, where a breakpoint fires for ever.
