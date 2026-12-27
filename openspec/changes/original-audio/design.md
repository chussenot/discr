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

## Open Questions

- What the opening music data is and where (`DISC.ALL` is the likely source), and
  whether it really is audible; not run.
- Which surfaces reach `$a6c2`.
- Owner: port the music player, render it offline from the image, or ship without?
