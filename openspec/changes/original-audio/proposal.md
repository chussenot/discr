## Why

Every sound the app plays is the wrong bytes, at a guessed 8000 Hz, on cues the app
invented; `Block` never fires. The original's streamer, volume table, replay rate and
all 29 places that start a sample have now been read, so nothing here needs guessing.

## What Changes

- The true samples, converted through the original's three-voice volume table, at
  4955 Hz.
- One voice with the original's priorities.
- Sounds started by the simulation where the original starts them; the app's cue policy
  is removed.
- The opening sequence's music: the program that shows it has a multi-voice player.
  Record it, then reproduce it. No music was found in menus or matches.

## Capabilities

### New Capabilities
- `audio`: what is heard, at what rate, when, and which sound wins.

### Modified Capabilities

None.

## Impact

- `disc-core`: sound events (no playback). `disc-app/src/audio.rs`, `main.rs`
  (`cue_core_events`, `cue_state_edges`).
- `oracle/disc-oracle.c`: log of PSG writes and sample starts.
- Sample extraction comes from `offline-asset-pipeline`.
