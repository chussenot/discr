## Context

The streamer at `$83d2` (Timer A, `TACR=1`, `TADR=124`) reads a byte at USP; zero stops
the timer and clears `$6c5b`/`$6c5c`; otherwise `byte*8` indexes `$8410`, giving
register/value pairs for volume registers 8, 9 and 10. Reset at `$8108` turns tone and
noise off. So a sample is signed PCM fed through a volume table (loudness falls as the
value rises: inverted polarity). The audits' "not plain PCM" is noise-like material at
a low rate.

Load addresses (lists `$681a`, `$687e`): CHUTE `$63312`, DESDALLE `$64d08`, IMPACT
`$6664c`, LAUNCH `$66f16`, PARADE `$68272`, VICTOIRE `$689ca`, MORT `$80000`, GONG
`$82710`, TOUCHDEF `$861a8`, DIC13 `$87530`, VITRE15K `$89c40`.

Confirmed for this change: disassembly of the streamer, the loaders and all 29 start
sites; the depacked files (`loriciel_depack.py --extract`) against seed RAM; the table
found in `LAUNCHER.HA` at offset `$d18`; the oracle does emulate Timer A (its README
says otherwise). Nothing was listened to.

`$88.w` non-zero (large memory) selects the extra set: TOUCHDEF instead of IMPACT for
strikes and bonus hits, VITRE15K instead of IMPACT for rebounds, plus MORT and GONG.
DIC13 is loaded and never started.

## Goals / Non-Goals

**Goals:** original samples, rate, priorities and triggers; the opening music.

**Non-Goals:** emulating the YM chip in general; new sounds; volume settings; screen
timing of the opening (`match-hud-and-screens`).

## Decisions

- Reproduce the large-memory sound set (the seeds run it). So "hit sample" is TOUCHDEF
  and "glass sample" is VITRE15K.
- Convert at load time: byte, three table entries, sum of a measured 4-bit volume curve,
  resample from 4954.8 Hz with sample-and-hold. The curve is a named constant with its
  source; it is the one part not taken from the game.
- `disc-core` emits `Event::Sound(Cue)` at each start site, because which sound starts
  is decided by game rules. The front end arbitrates priority and duration (the latch
  `$6c5c` is not game state for any rule found). Existing `DiscServed`/`TileDamaged`
  events stay.
- Triggers are validated against an oracle log: add `--sound-out`, one line per write of
  USP by a start site (frame, PC, address). Recorded matches give fixtures; sites not
  reached are tested by `--call` or stay code-read.
- The volume table is read from the disk image, not transcribed.

## Risks / Trade-offs

- Volume curve choice changes timbre. Compare one sample with a Hatari WAV capture.
- Cues for mechanics not simulated yet stay silent until those changes land.
- The opening player may be a large piece of work; it is last and can be rendered once
  to samples by the pipeline instead of ported (owner decision).

## Findings (task group 1, oracle only)

Evidence: `tests/fixtures/sound_starts.ndjson` and `sound_rebounds.ndjson`,
made by `scripts/sound_log.py`; the tables are in their provenance files.

- Timer A runs in the oracle. Every timer start and stop in the recorded runs
  is accounted for by the 29 sites and the streamer's exit. 25 sites were
  reached (some only with patched RAM); `$bf5e`, `$c01a`, `$c42a` and `$10bea`
  stay code-read.
- Each sample ends after the number of frames its length gives at 4955 Hz.
- Rebounds: the side walls always ring. The near (z = 0) and far (z = 79) walls
  ring unless a tile takes the hit, in which case only the tile's sample is
  tried. There is no floor or ceiling bounce in `$a4ea`.
- Tile hits are IMPACT at both memory sizes; `$88` selects only rebound,
  struck, bonus, death and gong sounds. Confirmed with `$88` patched to 0.
- When player one is knocked out, the opponent's victory sample is dropped, not
  queued: it is never heard.
- `$a894` is player one's throw, `$a972` the opponent's.
- Not done: `--sound-out`. The group was limited to new files and this change's
  design and tasks, so the log comes from `--probe` and `--watch` instead, and
  `oracle/README.md` still says Timer A is not emulated. It is.
- Done at merge: the spec carries this wording in place of the rebound clause
  of "Disc sounds" and of its "Which surfaces ring" scenario:
  "a disc bouncing off a side wall, or off a near or far wall where no tile
  takes the hit, SHALL start the glass sample" / "WHEN a disc bounces off a
  back wall tile that is still there THEN the tile sample is tried and the
  glass sample is not". "End of round sounds" should add that the winner's
  sample is dropped while player one's death sample plays.

## Findings (task group 2)

Evidence: `tests/fixtures/sound_capture.provenance.md` (Hatari WAV against the
converted samples).

- Duration and rate agree: matching windows of the capture sit where 4954.8
  values per second puts them, and the 10 ms envelope correlates at 0.91 to
  0.9996.
- The table byte index is unsigned (`moveq #0,d0; move.b (a0)+,d0; lsl.w #3`).
- The curve sum is a slightly worse model than the bytes themselves. Plain
  signed PCM, inverted, correlates with the capture at 0.977-0.989 and the
  curve sum at 0.954-0.973: the table undoes the chip's non-linear mixing,
  which adding three single-voice levels does not. A closer model would use a
  measured three-voice table (Hatari's `ym2149_fixed_vol.h`) in place of the
  sum. Not done: the decision above stands until the owner changes it.

## Findings (task group 3)

- The voice is a slot in the front end counting simulation ticks
  (`crates/disc-app/src/audio/mixer.rs`, `Slot`): a sample holds it for its
  length at the replay rate, within one tick of the measured frames.
- Until group 4 the app cues what it can see: tile hit and destruction, fall
  (events), throw, hit on a player (energy lost or knocked down), player one's
  knock-out and the winner of a round. The victory cue comes on the tick the
  round ends; the original starts it when the winner is next idle, two frames
  or more later (`sound_starts.ndjson`, `patch_two*`).
- Not cued, for group 4: rebounds off walls; the bonus mark; the parry
  (`Event::DiscReflected` is never emitted in play); a hit that neither costs
  energy nor knocks down; time up (the app has no clock).
- `Event::TileDestroyed` comes twice per tile, the second time when the
  collapse ends, naming cell + 8. Only the first has a sound.

## Findings (task group 4)

Evidence: `tests/fixtures/sound_events.provenance.md` (oracle only).

- `disc-core` reports `Event::Sound(Cue)` at each start site, started or not;
  the priority test is the front end's. 904 of the 904 starts that the replay
  of the 39 recorded programmes reaches are reported on their frame, and
  nothing else is. 56 records lie past older state divergences.
- **Retracted**: `$9baa` / `$9c1c` are not the bonus mark. They are the
  barrier's two arms (`$9b3e`). The claim of a marked tile goes on to the
  tile's IMPACT, or to the wall's ring if the cell is gone.
- The near wall's destroy path falls into `$a3ba`, so it asks for IMPACT right
  after DESDALLE (**ST bug**, dropped by priority). The far wall's returns.
- A throw sounds before the search for a free slot (`$a894`).
- A knock upward from row 25 (player one, `$105a4`) or 50 (the opponent,
  `$bea0`) is a fall. `disc-core` only added the row; it now falls, which the
  sound needed. This also removes the divergences of `rand6` (row 62),
  `rand11` (273), `rand12` (306) and three two-player runs.
- The gong rings once (`$6c9c`): `MatchRecord::gong_rung`.
- Not reached by a recording, so code-read: `$bf5e`, `$c01a`, `$c42a`,
  `$10bea`.

## Findings (task group 5, Hatari only)

Evidence: `tests/fixtures/music.provenance.md` (`scripts/music_hatari.py`).
Nothing was listened to. Addresses are `LAUNCHER.HA`'s (loaded at `$1000`).

**When.** Silent logo (`LORI.NSQ`), then the floppy loads `DISC.ALL`, then the
player starts (`$1766`, called at `$2d8c`), about 2 s before the first title
frame. It loops while the title waits. Fire or Space leaves the title and calls
`$195a` (volumes 0, timers stopped). `PROGRAM.HA` has no player: from there to
the menu and in a match the only sound chip writes are a volume reset at
`$8108`, the drive select and the match's sample streamer.

**How.** Samples only: every tone and noise generator is off (mixer register 7
= `$ff`, table `$1382`), no envelope; the three volume registers are written as
one 3-voice DAC, as in the match. Four software voices.

- Timer A, 4800 Hz, vector `$25c2`: two output samples an interrupt (9600 Hz).
  Each voice steps a 16.16 position through a signed 8-bit sample and scales it
  by one of 32 volume tables; the four are summed, an echo buffer is added (its
  volume is 0 in this tune), the sum is clipped to 256 values, and each value is
  8 bytes of register/value pairs (`$1cfc`, in the program file).
- Timer B, `$fa21` = 161 at /200 = 76.32 Hz, vector `$1ac0`: the sequencer. It
  counts a tick, starts and stops voices whose track event is due, and reads
  the next song command when every track has ended.

**Data.** `LAUNCHER.HA`'s third segment (300 bytes at `$7dd7c`): the 31 volume
factors, the instruments (key zones), the pattern list and the song at
`$7de76`: `fe 0b ff 00 60 82 02 83 03 84 04 81 01 01 80` = mixer mode 11,
tempo 96, instruments 2, 3, 4, 1 for variables 2, 3, 4, 1, pattern 1, loop. The
program also holds the pitch tables (`$13a0`-`$1650`) and the output table
(`$1cfc`, 2048 bytes). `DISC.ALL` (316786 bytes, not packed): four tracks of
4-byte events `{tick.w, note, velocity}` ended by `$ffff` (720 events, 360
notes) and 20 samples (309749 bytes). A pattern names four channels, each a
track and an instrument. All of it is on the disk image; `disc-assets` already
lists both files.

**Length.** 9216 ticks = 48 bars of 192 = 120.75 s; the second play began
7249-7250 VBLs (at 60 Hz) after the first.

**Size of the player.** About 750 68000 instructions, 2.5 KB, from
`$12ac`-`$1378`, `$165a`-`$1cfc` and `$25c2`-`$27ec`: sequencer 114, mixer
interrupt 103, the rest set-up, tables and voice start/stop. Only mode 11 has a
handler in the mode table, so there is one mixer to port. Not decoded byte by
byte yet: the instrument records, the pitch table construction (`$12de`-`$133e`)
and the fields `D6`, `D7` of a pattern channel.

**60 Hz.** Under the US EmuTOS these captures use, `LAUNCHER.HA`'s screens run
at 60 Hz (`$ff820a` = 0) and `PROGRAM.HA` at 50 Hz. The VBL counts of the logo
and title in `screens_opening` are therefore 60 Hz frames; what a European TOS
gives was not measured.

## Findings (task 5.2: the player, ported)

Owner: the original music is wanted. The player is ported
(`crates/disc-assets/src/music.rs`, `crates/disc-app/src/audio/music.rs`).
Evidence: code-read of `LAUNCHER.HA`; measured,
`tests/fixtures/music_ticks.provenance.md`.

**Data.** `DISC.ALL`: a word `$0012`, where the sample records start; four long
offsets, the tracks; 20 records `{offset.l, length.w}`; then track and sample
bytes. Samples are signed 8 bit. `LAUNCHER.HA`:

| Address | What |
|---|---|
| `$7dd7c` | 31 volume factors, long, 16.16 |
| `$7ddfc` | instrument pointers: `{n, n x {lowest note, sample, root note}, volume}` |
| `$7de58` | pattern pointers: `{n.w, n x {voices.w, variable, volume, shift, track}}` |
| `$7de76` | song: `ff tempo.w`, `fe mode`, `8n v` variable n, `01`-`7f` pattern, `80` loop |
| `$13a0` | volume for velocity / 2 |
| `$13e0`, `$1560` | 96 semitone steps (16.16), 15 sixteenth-semitone factors |
| `$1cfc` | 256 x 8 bytes of register/value pairs, the shape of `$8410` |
| `$2f2e`, `$2f30` | clip divisor 128, tempo 96 |

**Volume.** `$1c4c` builds 32 tables of 256: table 0 silent, table i = sample x
2 x factor i, rounded. A voice's table is `velocity curve + pattern volume +
instrument volume - $3e`, held to 0..31.

**Pitch.** A note is `(note + shift) * 16 + quarter * 4` sixteenths of a
semitone; the step is that of its distance from the zone's root, 16.16:
`(base + ((base * fraction >> 16) + 8 >> 4)) >> 4` (`$12de`).

**Mixing.** Each voice adds its step before each of the two samples; the sample
index is the integer part as a **signed** word (**ST bug**: a sample longer
than 32767 would be read before its start). The sum of four is doubled, held to
-128..127 and used as the output byte. The echo's delay and volume are 0.

**Sequencer.** A tick: at a bar (192 ticks) with nothing pending, read the song
to its next pattern; advance the tick; each channel's due events (a note takes
a free voice of its mask, or its last); then stop every voice whose position is
past `length - (100 * step >> 16)`.

**Loop.** At tick 9216 the song jumps to its start, restarting both timers.
The port's second pass equals its first byte for byte, so the front end renders
one pass (579600 pairs, 120.75 s) and plays it round.

**Proof.** 1207524 register triples, a whole pass and two bars, equal Hatari's;
every recorded note starts at its tick on its voice. The recording supplies
only when each write landed: the sequencer shares the processor with the mixer,
so a tick's changes spread over some pairs (27 for the first tick, 2 to 17
otherwise). The front end applies a tick at once; that is the one difference,
under 2 ms except at the very start (about 4 ms). An earlier run had 10 samples
of 1547006 that did not place (provenance file).

**Timing.** Timer A 4 x 128, Timer B 200 x 161 MFP cycles, independent of the
video rate. Hatari's Timer B runs about 2 parts in a million slow against
Timer A; the port uses the MFP's exact ratio.

**In the front end.** The original's music starts 115 frames at 60 Hz before
the first title frame, the last logo frame still up while it loads. The
rewrite, which loads nothing there, holds that frame 96 VBLs more so that the
music leads the title as it did. The requirement's "logo" is the animation.

## Open Questions

None for this group.
