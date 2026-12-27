# music_events.ndjson, music_ym.ndjson -- the opening music, recorded on Hatari

openspec `original-audio` task 5.1 (bd discr-1e1.6.1.5). Hatari only: the
opening loads from the floppy, where disc-oracle stops, and disc-oracle has no
sound chip. No audio is committed; nothing was listened to.

    python3 scripts/music_hatari.py --work <scratch dir>

- Hatari 2.6.1, `hatari.cfg` of this repository, `--machine st --memsize 1`,
  from power-on (no seed), `--fastfdc on`, floppy write-protected
- disk `Disc (1990)(Loriciel)[cr Exo-7].st`, sha256
  `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
- TOS `etos512us.img` (EmuTOS 1.4, US), sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- every PSG write traced (`--trace psg_write,video_vbl`, through a pipe);
  WAV by Hatari's recorder with SDL's `dummy` audio driver, 44100 Hz

The run: boot, logo, title until the tune's pattern has started twice, 500 VBLs
more, Space, menus, a CHALLENGE match, fire once.

## VBL numbers

Hatari's VBL counter. With this US TOS the launcher's screens run at **60 Hz**
(`$ff820a` = 0) and `PROGRAM.HA` (credits, menus, match) at 50 Hz (`$ff820a`
= 2): `video_sync_ff820a` holds the byte at the two pattern starts, the menu
and the match. The music is timed by MFP timers and does not depend on it.

## music_events.ndjson

- `event`, `vbl`: `logo` (first LORI.NSQ frame), `logo_end`, `player_start`
  (`$1766`), `pattern` (`$165a`, twice: the loop), `title` (first 50.NSQ frame),
  `player_stop` (`$195a`), `credits`, `menu`, `match`, `sample` (first `$83d2`).
- `player`: the player's variables while it plays; `mfp_fffa19_22` holds TACR
  (byte 0), TBCR (2), TADR (6) and TBDR (8). `$fa1f` = 128 and `$fa21` = 161
  with prescalers /4 and /200: 4800 Hz and 76.32 Hz from 2457600.
- `between`: sound chip writes between two events (VBLs): `mixer_writes` by the
  music's Timer A handler, `other_writes` by every other code, keyed by the page
  of the writing instruction (`$8300` = the match's sample streamer, `$500` =
  drive select), with the highest value written to a volume register.
- `score_check`, `file_track`: the script fails unless the notes played are
  exactly the notes of the four tracks of `DISC.ALL` (all 360 of the first play,
  and the start of the second).
- `wav`: length and RMS of each second (offset removed), power-on to the end.
  Seconds 39-170 are the music; after it only short blips until the match.
- `note`: `[vbl, tick, channel, note, velocity, voice]`, one per voice start
  (`$1992`), tick = the sequencer's counter `$2f90`.

## music_ym.ndjson

One whole play of the pattern.

- `[vbl, samples, mean_a, mean_b, mean_c]`: VBL since the pattern started, the
  mixer samples written in it (one value for each of registers 8, 9, 10) and
  their mean.
- `{chunk, samples, sha}`: sha256 (12 hex digits) of the A,B,C bytes of each
  tenth of a second (960 samples) for the first 4 s.

## What repeats between runs, and what does not

Six runs, each a cold boot:

- the note list of the first play is identical;
- the first 39383 samples (4.1 s) are identical in all, and the 40 chunk hashes
  matched in all six; after that the runs differ by a sample here and there in
  where a note falls (two runs agreed for 15.7 s), and about 4-9 % of the bytes
  differ position by position;
- the per-VBL means therefore differ: by a median of about 0.3 volume steps, at
  most 2.6 (compared over three runs);
- VBL numbers move by some tens (floppy), and the second play is cut where Space
  happened to land.

So a test of a port cannot compare samples with this run's by position. It
compares notes with these files and samples with `music_ticks.ndjson`, which
records where each write fell (`music_ticks.provenance.md`).
