## 1. Record what the original starts and when

Implements: audio / "Replay rate"; audio / "Disc sounds"; audio / "Rebound sound"; audio / "One voice with priority"
Depends on: none
Validation: `mise run oracle`; fixture regenerates byte-identical

- [x] 1.1 Record every sound start with `scripts/sound_log.py` (it probes each start site and watches the timer's control register, which replaced the planned `--sound-out` flag) and fix the README's Timer A statement; commit logs for the recorded scenarios with provenance
- [x] 1.2 Probe `$a6c2` over a long match to list which rebounds ring; revise "Disc sounds"

Four of the 29 start sites were not reached and stay code-read: `$bf5e`,
`$c01a`, `$c42a` (opponent falls) and `$10bea` (player one falls).

## 2. True samples at the true rate

Implements: audio / "Sample conversion"; audio / "Replay rate"
Depends on: offline-asset-pipeline#4
Validation: `mise run app-check`

- [x] 2.1 Convert through the table read from the image; tests on length, rate and table levels for several bytes
- [x] 2.2 Capture one Hatari WAV of a serve and compare envelope and duration; record the volume curve's source (`scripts/sound_capture.py`, `tests/fixtures/sound_capture.provenance.md`)

## 3. One voice with priority

Implements: audio / "One voice with priority"
Depends on: 2
Validation: `mise run app-check`

- [x] 3.1 Single playing slot with priority and end time; test replace, drop and expiry

## 4. Sounds from the simulation

Implements: audio / "Disc sounds"; audio / "Tile sounds"; audio / "Player struck and bonus sounds"; audio / "Fall sound"; audio / "End of round sounds"; audio / "Time up sound"
Depends on: 1, 3; player-one-offense; falling-and-floor-loss; bonus-system; round-rules#4
Validation: `mise run core-check`; `mise run app-check`

- [ ] 4.1 Emit sound events at the modelled sites; compare with 1.1 logs frame by frame
- [ ] 4.2 Delete `cue_state_edges` and the app's mapping; each of the listed changes' mechanics has a cue test

## 5. Opening music

Implements: audio / "Music"
Depends on: offline-asset-pipeline#2; match-hud-and-screens#4
Validation: `mise run app-check`

- [ ] 5.1 Record power-on to menu in Hatari (sound registers and WAV); commit provenance; revise "Music"
- [ ] 5.2 Implement the option the owner picks; silence in menus and matches is tested
