## 1. Disk directory and Ice! decoder

Implements: asset-formats / "Loaded content matches the original"; asset-formats / "Game plays true file contents"
Depends on: none
Validation: `cargo test -p disc-assets && mise run core-check`

- [x] 1.1 Commit the reference hash file made with the Python decoder for all 34 files, marking those equal to seed RAM
- [x] 1.2 Create `crates/disc-assets`: directory parser and true-location rule; tests cover a flag-0 and a flag-1 entry and a truncated image
- [x] 1.3 Port the Ice! decoder; all packed files match their hashes; a cut container returns an error naming the file

## 2. Program segments and resident image

Implements: asset-formats / "Game program segments"
Depends on: 1
Validation: `cargo test -p disc-assets`

- [x] 2.1 Parse the HABS segment list; test count, addresses, zero fill and exact end of file
- [x] 2.2 Build `resident_image()` with the asset address table; with a local seed, test each asset and the `$8000` segment against seed RAM (report skipped when absent)

## 3. Front end draws from the disk image

Implements: asset-formats / "Disk image is the only asset source"
Depends on: 2
Validation: `mise run app-check`; run the app on a clean clone and screenshot it under Xvfb

- [x] 3.1 Feed `TileAtlas` and `SpriteAtlas` from `resident_image()`; remove the dump path and `DISCR_RAM_IMAGE`
- [x] 3.2 Missing or unparsable image exits with the path tried; test it
- [x] 3.3 Update the module docs and README
  The Xvfb screenshot in this group's validation line was not taken (see design.md, "Findings (group 3)")

## 4. Front end plays the true samples

Implements: asset-formats / "Game plays true file contents"; asset-formats / "Disk image is the only asset source"
Depends on: 1
Validation: `mise run app-check`

- [x] 4.1 `audio.rs` loads samples through `disc-assets` as signed 8-bit PCM; test that each loaded length and hash match the reference
- [ ] 4.2 Listen to each cue once and record the result in the change notes (rate and triggers stay with `original-audio`)
  Not done: needs a person to listen (see design.md, "Findings (group 4)")

## 5. Tools and documentation

Implements: asset-formats / "Game plays true file contents"
Depends on: 1
Validation: `mise run core-check`; `dscfs extract` output compared with the hash file

- [x] 5.1 `dscfs extract` and `samples` use `disc-assets`
- [x] 5.2 `loriciel_depack.py --extract` uses the declared offset for flag-0 files
- [x] 5.3 Note in `docs/loriciel-formats.md` which files are confirmed against RAM and that `assets/original/` holds declared-offset bytes
