## Why

The playable front end cannot be run faithfully from the repository:

- Tiles and sprites come from a gitignored memory dump; a fresh clone shows rectangles.
- Every sound plays the wrong bytes. For directory entries with flag 1, the bytes at the
  declared offset are decoys; `assets/original/` and `dscfs` hold and read those decoys.

The real data is in the tracked disk image `assets/disch/DSC`, at declared offset + 404480,
either raw or in an `Ice!` container. Today only a Python script can read it.

## What Changes

- A Rust loader reads the disk image and returns each file's true contents, expanding
  `Ice!` containers.
- It builds the game's memory layout from `PROGRAM.HA` (a segmented executable) and places
  the graphics and samples where the original holds them, so decoders that address by ST
  address keep working.
- The front end loads tiles, sprites, animation data and samples through it. The memory
  dump path and `DISCR_RAM_IMAGE` are removed.
- Sounds play the true samples.
- `dscfs` and `scripts/loriciel_depack.py --extract` stop producing decoys or wrong data.
- Results are checked byte for byte against hashes made without the Rust code.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `asset-formats`: adds requirements for what the playable game loads: true file contents,
  match with the original, program segments, and the disk image as only source. The
  extraction and depacking rules already in the capability are unchanged.

## Impact

- New crate `crates/disc-assets` (no dependencies; SHA-256 as a dev-dependency only).
- `crates/disc-app` (`gfx.rs`, `audio.rs`, `main.rs`), `crates/disc-tools` (`dscfs`),
  `scripts/loriciel_depack.py`, `mise.toml` (the crate joins `core-check`), docs.
- Prerequisite for `faithful-arena-rendering`, `match-hud-and-screens` and `original-audio`.
