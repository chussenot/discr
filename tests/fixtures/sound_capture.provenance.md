# Sound capture: converted samples against Hatari's output

openspec `original-audio` task 2.2 (bd discr-1e1.6.1.2). No fixture file: the
captures are audio of the original game and are not committed. Only the script
and the numbers are. Nothing was listened to.

    python3 scripts/sound_capture.py --workdir <scratch dir> \
        --ram seeds/match_challenge.seed

Hatari 2.6.1, EmuTOS 1.4, `--machine st`, 44100 Hz, SDL's `dummy` audio driver
(no sound device), its own WAV recorder, `YmVolumeMixing = 2` (the three-voice
table measured on a real ST). A match is resumed from a savestate and fire is
pressed once. RAM image sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`. The match
is not deterministic from one savestate to the next, so two runs hear different
sounds. The converted sample is compared with the capture after both have a
10 ms moving average removed.

| capture | sample | heard | waveform r | 10 ms envelope r |
|---|---|---|---|---|
| 1 | LAUNCH | 0.240 s, cut by TOUCHDEF | 0.968 | 0.9989 |
| 1 | TOUCHDEF | whole, 0.804 s | 0.973 | 0.9996 |
| 2 | VITRE15K | 0.160 s, cut | 0.954 | 0.9110 |
| 2 | IMPACT | 0.164 s, cut | 0.967 | 0.9861 |
| 2 | LAUNCH | 0.355 s, cut | 0.969 | 0.9986 |
| 2 | DESDALLE | whole, 1.305 s | 0.963 | 0.9927 |

* **Duration and rate.** Every 50 ms window that matches well (r > 0.9) is
  within 0.00 ms (less than one 44100 Hz sample) of where 4954.8 values per
  second puts it: up to 1.10 s into DESDALLE and 0.50 s into TOUCHDEF. Later
  windows are quiet tails in which Hatari's offset filter dominates.
* **One voice.** Each new sample cuts the one playing; both are priority 1 in
  the cut cases above.
* **The volume curve.** The bytes read as plain signed PCM correlate at
  -0.977 to -0.989: the table inverts polarity and is close to linear. That is
  *nearer* to Hatari than the curve sum (0.954 to 0.973), because Hatari mixes
  the three voices through a measured 16x16x16 table and the app adds three
  single-voice levels (`original-audio` design, "Decisions"). The envelope does
  not tell the two apart. Curve source: `crates/disc-app/src/audio/mixer.rs`,
  `CURVE`.
