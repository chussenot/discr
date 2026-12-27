## Context

Directory: 34 entries at `$200` of DSC (`docs/loriciel-formats.md` §3). Ice! codec:
`depack_ice` in `scripts/loriciel_depack.py`, proven on four live captures.

Confirmed for this design (Python, compared with `seeds/match_challenge.seed`):

- True contents of these files are found **whole and byte-identical** in the RAM of a running
  match: CONVERTX `$59952`, CONVERTY `$5B252`, DISC01 `$5BED2`, IMPACT01 `$5D9D2`, BONUS01
  `$61692`, DALLES01 `$1D41C`, PLAYER01 `$24FCC`, ENEMY01 `$4A2F4`, and all 11 samples,
  including the five with no `Ice!` header (DESDALLE, GONG, TOUCHDEF, VITRE15K, DIC13),
  which were unconfirmed until now.
- `PROGRAM.HA` is `HABS`, not packed. At +16: segment count 3; each segment is length, load
  address, data (bit 31 of the length means zero fill, no data): `$D6FC` at `$8000`
  (99.99% equal to the seed), `$6AC20` zero at `$156FC`, `$62AC` at `$800` (96.69%; the
  rest is run-time state). The list ends exactly at the file's size.
- Not found whole in that RAM, so checked only against the Python decoder: DECOR00-04, VIC,
  DISC, GENERIC, OPTIONS, HEADS. (DECOR03's palette and 88 of its rows are at `$156FC`.)

`scripts/loriciel_depack.py --extract` adds 404480 for every entry, which is wrong for the
four flag-0 files.

## Goals / Non-Goals

Goals: true bytes, in Rust, from the tracked image; byte-exact tests; no dump.
Non-goals: reading the raw `.st` image (interleaved, not needed); decoding graphic formats
not yet examined (rendering); NSQ playback (game-ui); sample rate and triggers (audio).

## Decisions

1. **New crate `crates/disc-assets`**, no dependencies, in `default-members`. It holds the
   directory parser, Ice! decoder, HABS segment loader and `resident_image()`.
   Why not `disc-core`: that crate is game rules and must not know about disks. Why not
   `disc-app`: it is outside `core-check`, and `dscfs` needs the same parser. Why not
   `disc-tools`: the app would pull in clap, serde and the trace tooling.
2. **Runtime decoding, no extraction step**, so no derived art is written to disk.
3. **`resident_image()`** returns a 1 MB buffer: program segments plus each asset at its
   measured address above. `gfx::frame_block_addr_for_cursor`, `decode_sprite_frame` and
   `TileAtlas` keep their ST addresses; only their byte source changes. Placement is a
   fixed table, not an emulation of the original loader.
4. **Image path**: `assets/disch/DSC`, overridable with `DISCR_DSC`.
5. **Reference hashes**: a committed text file of name, length, SHA-256 per file, produced by
   the Python decoder (independent of the Rust code). Entries matching seed RAM are marked.
6. `dscfs extract` and `samples` use true contents. `assets/original/` is left as is and
   documented as declared-offset bytes (see Open Questions).

Validation: `cargo test -p disc-assets` against the hash file; an optional test, skipped
when the seed is absent, compares each asset and the `$8000` code with seed RAM.

## Risks / Trade-offs

- PP's image is an adaptation of the floppy. The 19 whole-file RAM matches bound the risk;
  the unmatched files rest on the `Ice!` length checks and the Python decoder.
- A fixed address table could be wrong for another release: hashes catch that.

## Open Questions

- Owner: the original game files under `assets/` are tracked in git, which conflicts with
  "do not commit copyrighted images". If they are removed, the player supplies `DSC`
  through `DISCR_DSC`; tests that need it must then skip.
- Owner: replace the decoy files in `assets/original/` with true contents, or delete them?
- `disc.zip` / `.st` support for users without the adaptation: wanted?

## Findings (group 1)

- All 23 `Ice!` containers end with the output full and the stream consumed exactly down to the
  12-byte header. `disc-assets` requires that, which is stricter than the original: without it a
  depacked size raised by 2 in a header yields wrong bytes and no error.
- **Retracted** (discr-1e1.3.1.9): "none of the 23 sets the trailing bit for the bitplane
  rearrangement (`$344`)". `DECOR00.DAT` does. The game leaves the token loop only at `$3b4`,
  after a literal run; 20 of the 23 fill the output with a match, and there both decoders
  stopped early and took the empty run's flag (0) for the bit `$33e` tests. The game's own
  depacker, run on the oracle's CPU over the 23 containers, gives the fixed decoders' bytes
  for all of them; `$344` is reached for `DECOR00.DAT` and changes 14572 of its bytes. The
  consumption check above passed both ways.
- The reference hashes are in `crates/disc-assets/tests/reference_hashes.txt`; the 19 files found
  whole in seed RAM carry their address.


## Findings (group 2)

Compared with `seeds/match_challenge.seed` (`crates/disc-assets/tests/resident.rs`):

- All 19 assets are byte-identical at their addresses; none overlaps another or the program's
  data.
- `$8000` segment: 8 of 55,036 bytes differ (`$8164-5`, `$83AA-D`, `$1556E-F`). Which code
  writes them was not traced.
- `$800` segment: 835 of 25,260 bytes differ, all explained by the match setup code (`$cd54`,
  also `$ce3c`; read from disassembly): it copies `+$0C..+$13` (the hit box) of each of player
  1's frame blocks (from `$161E`) over the opponent's (`$3032..$42EE`). Applying that copy to
  the resident image gives RAM's bytes exactly. So the opponent's hit boxes in
  `resident_image()` are the file's, not the ones a match plays with: a consumer that reads
  hit boxes from it must apply the copy (a match rule, not part of loading).
- Zero-filled area: 62,068 of 122,634 bytes outside the assets are non-zero in RAM (the
  game's work memory). Not compared for equality.

## Findings (group 4)

- **Nothing was listened to** (task 4.2 is open). A person has to run the app and check each
  cue, or play the WAV files `dscfs samples` writes. `DIC13` and `VITRE15K` have no cue.
- All 11 files have exactly one zero byte, the last one.
- Lag-1 autocorrelation as signed 8-bit does **not** separate the true samples from the
  declared-offset bytes: true -0.26 to 0.59, declared-offset 0.57 to 0.91. So it is no
  evidence either way; the identity of the true bytes rests on the RAM match and the
  hashes. In eighths of each file, the mean level of most true samples decays towards the
  end, as a struck or spoken sound does (MORT rises then falls, PARADE stays level).
- Peak levels 82 to 128; durations at 4955 Hz from 0.38 s (PARADE) to 2.96 s (GONG).
- The app's rate changed from 8000 to 4955, the figure `original-audio` records
  (2457600 / 4 / 124, requirement "Replay rate"). The volume table, priority and trigger
  points are not applied.
- The app already exits, naming the path, when the image cannot be read for the samples
  (part of task 3.2; the graphics side of group 3 is separate).

## Findings (group 5)

- `dscfs extract --all` and `loriciel_depack.py --extract` both give all 34 reference hashes.
- `assets/original/` is unchanged and still tracked. The app and the tools' outputs no longer
  depend on it; one `dscfs` test still compares it with the declared-offset bytes. The owner
  question above stays open.

## Findings (group 3)

- **The window was not opened or screenshotted**: the build machine has no sound device and the
  app panics in the audio thread there. Checked by tests instead: all 144 animation cells of
  `disc_core::player::ANIMS` and the six wall icons decode from the tracked image, equal to the
  same decode of seed RAM (optional test), and the idle frame has the 453 opaque pixels matched
  against Hatari in `reports/part14-psprites.md`. A person still has to look at the running game.
- `disc_core` can leave `anim_cursor` one cell past a finished sequence: player 1 after the turn
  (`$2f7e`, cursor `$2f84`, state 2), about 2% of player-ticks under a random joystick. The app
  draws the last shown cell (`anim_shown`), which is what `$6ce4` holds by the animation tail
  (`$f1ca`). Whether the original reaches that state at all was not measured.
  **Superseded at merge:** this was the left turn's cells being used for the right turn. With
  the right turn transcribed (live-opponent-animation, group 1) the same 20,000-tick run leaves
  no cursor outside its sequence, and the test now asserts that. The fallback stays as a guard.
- The palette is still the captured constant `gfx::TRAINING_PALETTE`; where the disk holds it
  was not traced.
- The arena, floor, discs and HUD are drawn as shapes and text: no original picture for them is
  decoded by this change so far.
- The image is read and decoded before the window opens, so a bad image ends the process without
  one (`crates/disc-app/tests/missing_image.rs`).

## Findings (task 4.2, the owner at play)

2026-12-27: the project owner ran `disc-app` on their own machine with the
disk-image art and sound, won one match and lost one, and reported: picture
correct, sounds correct, keys fine, pace very good, and that the title is
silent where the original has music (`original-audio` task 5.2, now decided:
the original music is wanted). This is the first run on a machine with a
display and audio. It is a confirmation at play, not a cue-by-cue comparison
with the original; rate and triggers stay with `original-audio`.

## Findings (misc8, bd discr-zg4): how PROGRAM.HA is loaded

Settled. It is stored raw on the floppy (a plain `HABS` segment list, no `Ice!`
container). `LAUNCHER.HA` has the disk's loader execute it at `$40000`
(`$2e68`-`$2e7e`, `ExFl`), and the loader's copy loop (`$2f8`-`$314`) moves the
two data segments to `$8000` and `$800` (nothing is written for the zero
fill, `$308`). `$42506`, where
reports part13 saw the bytes, is that staging buffer: the file's `$2506`. So
there is no depacker to find. `tests/fixtures/program_load_hatari.ndjson`
(Hatari) and `disc-assets` `the_floppy_loads_this_program_raw`.

**Retraction**: `tests/resident.rs` said the running game had written the eight
code bytes that differ from a match's RAM. The floppy's file already has them;
it is the hard disk copy in `assets/disch/DSC` that differs (`$8164` `bra`
instead of setting 50 Hz, `$83aa` `jmp $6b0.w` instead of clearing `$6c56`,
`$1556e` `rts`). The 68000 code is not run by the Rust game, so nothing it does
depends on them; a reading of the code must take these three places from a seed.

