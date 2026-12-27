# Disc (Loriciel, 1990) — Archive & File Format Reference

Analysis of `disc.zip` (AtariMania preservation dump) and `DISCH.ZIP`
(Peter Putnik hard-disk adaptation, 2010–2012). All offsets verified
against the uploaded binaries. 68000 conventions: big-endian throughout.

---

## 1. disc.zip — preservation dump (one physical disk, four representations)

| File | Format | Role |
|---|---|---|
| `Disc - Loriciel/track*.{0,1}.hxcstream` | HxC stream (`CHKH` chunks, embedded metadata) | Raw flux capture, 83 cylinders × 2 sides, source of truth |
| `Disc - Loriciel.scp` | SuperCard Pro v0.9, disktype 0x15, 3 revolutions, tracks 0–165, flags 0x83 (index-synced, 96 tpi, footer) | Flux archive converted from the stream files |
| `Disc - Loriciel.hfe` | HXCPICFE rev 0, 83 trk × 2 sides, ISO/IBM MFM, 251 kbit/s | Decoded bitstream for Gotek/HxC hardware emulators |
| `Disc - Loriciel.stx` | Pasti `RSY\0` v3, tool 0x00AF, 166 track records, rev 2 | Sector-level image with protection metadata — the one Hatari reads |
| `Disc - Loriciel.png` | libhxcfe v2.15.6.1 track view | Side 0: 860 sectors, **70 bad** (protection). Side 1: 790 sectors, 0 bad |

Pipeline: `hxcstream (capture) → scp (flux archive) → hfe (bitstream) + stx (sector image)`.
The 70 "bad" sectors concentrated on side 0 are the Loriciel protection
scheme; only STX preserves their fuzzy/timing behavior for software emulation.

## 2. DISCH.ZIP — PP hard-disk adaptation

| File | Format | Role |
|---|---|---|
| `RUNME.TOS` | GEMDOS PRG (magic `0x601A`), text=230 dat=6448 bss=71750; contains a Pack-Ice (`Ice!`) packed payload and references `DISHA3.TOS` | Launcher: installs HAGA, loads DSC, patches, jumps to game |
| `HAGA` | Raw data; jump/offset table + code | PP's "HArddisk Gaming Atari" runtime library (12 functions: disk I/O redirection, exit-to-desktop, gamestate snapshots) |
| `DISC.PCH` | Depacked Photochrome picture (per LOG.TXT: TGA → PCS → PCH). 102,470 B ≈ 2 fields × (32,000 screen + 19,200 per-scanline palette) + 70 B header | Cover/title picture shown by the loader |
| `FILES/D15H5.FIC` | Loriciel container, magic `C3`; BE dwords at +2: 0x981F, 0xDD5E, 0x611C; name field `D15H5` at +16 | Auxiliary Loriciel data file (packed; 38,975 B on disk, size fields suggest ~56 KB unpacked) |
| `FILES/DSC` | Flattened image of the original floppy's **custom Loriciel filesystem** (see §3) | The entire original game: bootstrap + directory + 34 files |
| `README.TXT`, `LOG.TXT`, `INSTRUCT.TXT` | ASCII | PP's notes (toolchain, HAGA design) + full gameplay manual |

`DSC` begins with raw supervisor-mode 68000 code (`46FC 2700` = `move #$2700,SR`)
— the boot/bootstrap sector — not a GEMDOS executable. Load as raw binary
in Ghidra.

## 3. Loriciel on-disk filesystem (inside DSC, and on the original floppy)

- Geometry: **10 sectors/track, 512 B/sector, sectors 1-based**,
  logical track = cylinder×2 + side. Files are contiguous.
- Directory at sector offset `0x200` (track 0, sector 2). 34 entries.
- Record layout, 32 bytes, big-endian:

```
+0x00  char name[14]   ASCII, NUL-padded (8.3 names)
+0x0E  u8   pad
+0x0F  u8   flag        0 = LAUNCHER.HA, DISC.ALL, *.NSQ; 1 = everything else
+0x10  u16  start_track
+0x12  u16  start_sector   (1-based)
+0x14  u16  sector_count
+0x16  u32  byte_size
+0x1A  u8   pad[6]
```

- Linear byte offset of a file: `((start_track * 10) + (start_sector - 1)) * 512`.
- Verified: consecutive entries are exactly contiguous under this formula
  (e.g. LAUNCHER.HA ends where DISC.ALL begins; DISC.ALL ends where 50.NSQ begins).

**Flag byte, bounded (2026-08-31, discr-rxx.6).** The `flag=0` class
(LAUNCHER.HA, DISC.ALL, `*.NSQ`) is loaded through a mechanism proven,
address-by-address, to never consult this directory at all: the 512-byte
physical boot sector (`DSC` offset `0`) loads its second stage via
hardcoded, literal sector counts with no name/flag reference (full
`capstone` disassembly, `$0`-`$1fe`), LAUNCHER.HA sits at the fixed
track1/sector1 position that bootstrap seeks to, and LAUNCHER.HA's own
resident code plays `*.NSQ` by walking the `.NSQ` file's *own* embedded
offset table (§4) — a different structure from this directory. `flag=0`
files are therefore the disc's bootstrap dependencies, loaded by hardcoded
position before any named-resource lookup exists; `flag=1` covers every
other (ordinary, presumably name/index-looked-up) resource. The specific
instruction that reads a record's `+0x0F` byte and branches on it was not
located — not in LAUNCHER.HA's full disassembly, not in either disk image's
boot region (PP's `DSC` zeroes that span; the `.st` crack release's
equivalent span is the crack group's own greeting-text loader, not
Loriciel's code). The remaining candidate is PROGRAM.HA, which has not been
searched for it. (This said PROGRAM.HA was "packed and not statically
disassemblable"; that is withdrawn, see the retraction in §4.) Full evidence
chain: `reports/part13-formats.md` §3.

## 4. Embedded file formats (34 files, all extracted)

| Pattern | Format | Notes |
|---|---|---|
| `LAUNCHER.HA` | `HABS` header: magic(4) + u32×6 = 28 B; load addr `0x1000`, code len `0x1F72`; entry `BRA.W` at +0x1C | Loriciel absolute executable |
| `PROGRAM.HA` | `HABS` segmented executable, not packed: magic(4), 12 bytes not read, `u32` segment count (3) at `+$10`, then per segment `u32` length (bit 31 set: zero fill, no data), `u32` load address, data; all big-endian | Main game program (80,340 B, which the list consumes exactly): `$D6FC` bytes at `$8000`, `$6AC20` zero bytes at `$156FC`, `$62AC` bytes at `$800` (`crates/disc-assets/src/habs.rs`) |
| `*.NSQ` | `NSEQ` + u8 count (`50.NSQ`: count=0x32=50; `LORI.NSQ`: count=0x24=36) + offset table | Loriciel animation sequence (intro/logo). Fully decoded, see below |
| `*.SPL` | Headerless signed 8-bit PCM, 11 files; CHUTE, IMPACT, LAUNCH, MORT, PARADE and VICTOIRE are `Ice!` containers, the other five are stored as they are | Sound samples; French names map to game events (CHUTE=fall, DESDALLE=tile destroyed, MORT=death, PARADE=block, VICTOIRE, GONG…) |
| `CONVERTX.DAT` | `Ice!`, 2094 → 6400 B: 80 rows of 80 unsigned bytes. At `$59952` | Screen X: the row is the depth (table `$7abe`), the column is world X less 80, or 79 less world X left of the centre; the byte is added to 160, or taken from it (`$a668`-`$a696`) |
| `CONVERTY.DAT` | `Ice!`, 1071 → 3200 B: 80 rows of 40 bytes. At `$5B252` | Screen Y: the row is the depth (table `$7b5e`), the column the height less 60; the byte is the screen line (`$a696`-`$a6ae`) |
| `HEADS.DAT` | 256 B, not packed: 8 records of 32 bytes: name (8, padded with spaces), points word, `u32` portrait record, `u32` name plate record; the rest zero | The player characters (MACDO, YEYE, ZAPPY, PILI, MAX, MORLO, ZOOM, GORGO), loaded at `$79be` (list `$6872`). The addresses are those `$9810` sets (see "The front screens" in `docs/disc-notes.md`) |
| `DECOR00`-`DECOR04.DAT`, `VIC.DAT` | `Ice!`, 32032 B each: 16 colour words and a 320x200 screen of 4 interleaved bit planes. `DECOR00` alone is stored as packed 4-bit pixels, which the depacker turns into planes (`$344`, asked for by a bit at the end of its stream) | Full pictures, loaded at `$156fc`: the backdrops (`$67a6`, 0 is `DECOR00`) and the victory picture (`$154ac`) |
| `DALLES01.DAT`, `PLAYER01.DAT`, `ENEMY01.DAT` | `Ice!`, 31664 / 152360 / 63070 B, at `$1D41C` / `$24FCC` / `$4A2F4` | Tile and animation frame planes (`crates/disc-app/src/tiles.rs`, `gfx.rs`) |
| `DISC01.DAT` | `Ice!`, 6912 B, at `$5BED2` | Disc pictures: 4 depth bands x 3 (disc, newer trail, older trail) x 16 shifts x 36 B. A picture is 3 rows of 2 groups of (data word, mask word, mask word). Table `$4a46`, `$c0` bytes a band (`crates/disc-app/src/discs.rs`) |
| `IMPACT01.DAT` | `Ice!`, 15552 B, at `$5D9D2` | Wall marks. Lists `$4eb6` (far), `$4f00` (side), `$4f4a` (near) of 5 x 14-byte entries: table of 4 shift pictures, rows, dx, dy, width flag (0: 2 groups, else 3), byte, hold (3). Same 6-byte groups (`effects.rs`) |
| `BONUS01.DAT` | `Ice!`, 7296 B, at `$61692` | The barrier's pictures, reached by the list `$4f94` of 32 entries (`tiles.rs`). The bonus **icon** is not here: it is in `DALLES01.DAT` (`$1e41c`/`$1e51c`, 32x16, 4 planes; masks `$1d51c`, 8 of `$40` B; table `$5028`) |
| `DISC.DAT` | `Ice!`, 4288 B, loaded at `$6ae80` for the credit cards (list `$67fa`) | The title logo: one picture of 67 rows of 8 groups of 4 plane words (128x67), colour 0 clear. `$11f1a` draws it over the backdrop at screen offset `$e90` (x 96, line 23) |
| `GENERIC.DAT` | `Ice!`, 2812 B, loaded at `$6bf40` (same list) | The text of the seven credit cards: seven one-plane pictures, drawn in colour 1. Records of 10 bytes at `$5f10`-`$5f4c`: `u32` address, `u16` screen offset, `u16` words a row less 1, `u16` rows less 1. They lie end to end and fill the file |
| `OPTIONS.DAT` | `Ice!`, 37260 B, loaded at `$6ae80` for the front screens | Four-plane pictures in 16 pixel groups, no header: rank plates, VERSUS, buttons and titles, the pointer's frames (a fifth word a group, the mask), 23 portraits each followed by its one plane "lit" picture, 23 name plates and three frames. Found through the tables of `PROGRAM.HA` `$5f56`-`$62a0` (`docs/disc-notes.md`, "The front screens, decoded"; `crates/disc-app/src/front.rs`) |
| `DISC.ALL` | u16 field + 4×u32 header, then nested 0xFFFF-terminated sub-tables (see below) | Master index over its own packed-payload region — not a flat index of the 29 aliased files (mechanically tested and rejected, see below) |

**The credit cards** (`$9536`, outside a match; no routine of a match reads
`DISC.DAT` or `GENERIC.DAT`, and `$115fa` reuses `$6ae80` for the floor mask).
`$9552` draws the backdrop and the logo (`$11f1a`), then `$11fa0` dissolves a
card in: eight steps of one VBL each, every word of the card ANDed with the
next of 16 mask words, a new 16 for each step (table `$ee6`). The card is held
for 200 passes of a VBL wait,
`$12024` restores its rectangle from the backdrop, and `A5` steps 10 bytes,
from `$5f4c` back to `$5f10`, until a key or fire. Evidence: the code; the seven
record sizes `2 * words * rows` add up to 2812 and the logo's to 4288; both
files, depacked, decode to the logo and to legible credits.

**Retraction** (2026-12-27): this table said that `$5f10` points into both
files and that its reader was not identified.

The sizes above are those of the true contents (see "The TRUE Ice! containers"
below); `Ice!` sizes are packed → depacked.

**Retraction** (2026-12-27). Rows of this table described the decoy bytes at
the declared offsets: `CONVERTX/Y.DAT` as "signed-byte LUTs, 2094 / 1071 B"
with "X ≈ 2× Y", `HEADS.DAT` as "periodic signed 8-byte rows", likely hotspot
offsets, and the graphics as "signed-byte / delta-looking data" whose decoder
"lives in PROGRAM.HA / bootstrap". 2094 and 1071 are the packed sizes, and the
decoder is the `Ice!` depacker (`$31a`, `crates/disc-assets/src/ice.rs`).

**Retraction.** This table used to say of `PROGRAM.HA` "No HABS magic;
high-entropy signed bytes ... packed or encrypted". That described the decoy
bytes at its declared offset. Its true contents, `404480` bytes further on
(below), are the plain `HABS` file of the row above.

Directory total: 758,847 B of file data in a 773,120 B (0xBCC00 = 1,510
sectors = 151 logical tracks) container; the difference is boot/directory
area plus sector-rounding slack.

### `*.NSQ` animation-sequence format, decoded end-to-end (discr-rxx.6)

`NSEQ` magic (4 B) + `u8 count` at `+4` (real per-frame entry count — no
scaling) + a table of `count` 3-byte, byte-swapped entries starting at `+8`:
`off = (b0<<16) | (b2<<8) | b1` for bytes `(b0,b1,b2)` of each entry (the
same "high byte, then a byte-swapped 16-bit word" idiom used throughout this
format). Confirmed against `LAUNCHER.HA`'s disassembly (`$1048`-`$1072`,
`mulu.w #$3,d0` fixes the stride).

Per frame index, `off` points at a 32-byte record. If the record's first
16-bit word (byte-swapped) masked with `$f800` equals `$f800`, the record is
skipped structurally (no descrambling) and the frame's row-offset table
starts *at* `off` itself; otherwise the 32 bytes are bit-unscrambled via
`LAUNCHER.HA`'s `$126a` into the caller's palette buffer (see below) and the
row-offset table starts at
`off + 0x20`. From there, 16-bit words (same byte-swap) are scanned until a
literal `0xFFFF` terminator; if the very first word already *is* `0xFFFF`,
the frame is legitimately empty (a "hold" frame — `LAUNCHER.HA`'s `$10ac`/
`$10b2`, a clean early return, not an error).

**What those words are, and what follows (discr-lul, supersedes the earlier
reading).** The words before the `0xFFFF` are not a skipped prefix: they are
the frame's **screen-blit list**, walked by `LAUNCHER.HA`'s `$1170`-`$125c`
*after* the stream that follows the terminator has been decoded. One frame is
two passes:

1. *Tile bank* (`$10c4`-`$116c`, reads the bytes after the `0xFFFF`): control
   words `W = src[i+1]<<8 | src[i]`; `W == 0` is the **end of this stream**
   (`$10d0`/`$10d2`, `d3 == 0`) and falls into pass 2 — nothing more is read
   from it. `tile = (W & $7ff0) >> 4`, `nib = W & 15`. `W & $8000 == 0`: copy
   `(nib+1)*32` raw bytes to bank tile `tile`. `W & $8000 != 0`: produce
   exactly `(nib+1)*16` words as runs — a control byte `c`: `c & $80 == 0` →
   `c` copies of the next word; `c & $80 != 0` → `c & $7f` literal words
   (**no `+1` on either**, `$10fc`-`$1108`, `$110e`-`$1116`; the count must hit
   zero exactly, `$111a`/`$111c`).
2. *Blits* (`$1170`-`$125c`, reads the row table, ends at its `0xFFFF`): a word
   with `(w & $f800) == $f800` is a position (`cell = w & $7ff`, cell grid
   40x25 of 8x8-pixel cells, `row,col = divmod(cell, 40)`) followed by one
   more word; every other word is itself a record continuing at the next
   cell. Record: `tile = w & $7ff`, `reps = ((w & $7800) >> 11) + 1`, `w &
   $8000` → tile index advances per cell (else the same tile repeated). Each
   cell is 8 rows, `movep.l`-written one byte per plane.

The first 32-byte record (non-`$f800` case) is the frame's palette (16 ST
words), bit-descrambled by `$126a`; the caller copies it to `$ff8240`.

`scripts/loriciel_depack.py` implements both passes (`nsq_decode_frame`,
`nsq_blit_list`, `decode_nsq_control_stream`) and renders recognisable
pictures (the DISC title over the arena for `50.NSQ`; the Loriciel panther
logo and "PRESENTS" for `LORI.NSQ`). Strict accounting
(`loriciel_depack.py --nsq-check assets/disch/DSC`; each file read as
exactly its own `byte_size`): **50/50** `50.NSQ` frames and **36/36**
`LORI.NSQ` frames (27 decoded + 9 empty) satisfy all of: stream ends at
`W==0` inside the file with every run block landing on zero, the blit list
ends on the same `0xFFFF` the scan found, every blitted tile was written by an
earlier-or-same frame, and each frame's data ends (rounded up to even)
exactly where the next entry begins — the last frame of each file ending
exactly at its `byte_size`. Full evidence: `reports/part14-nsq.md`.

**Retraction.** The earlier text here claimed several `50.NSQ` control
streams "read a few dozen to ~340 bytes past `50.NSQ`'s own declared end,
into `LORI.NSQ`'s header" (`reports/part13-formats.md` §1, the "10th
offset"). That was an artifact of a decoder whose run lengths were one too
long (`ctrl+1` and `(ctrl&$7f)+1`): it overshot every RLE block and only
looked clean because it ran on to some later zero word. With the real counts
no stream leaves its own file. The earlier "50/50 + 36/36" was therefore not
evidence of a correct decoder; the number that is — see above — happens to
read the same but now means something.

### `DISC.ALL`'s internal header (discr-rxx.6)

The "u16 count + u32 table indexes the 29 aliased files" hypothesis from §6
is **rejected**, tested mechanically: none of the header's values (plain,
byte-swapped, absolute-`DSC`, or `DISC.ALL`-relative) land on any of the 29
aliased files' start offsets. What the header *does* encode: `u16` field at
`+0`, then 4×`u32` at `+2..+18` — three of those four (`764`, `918`, `1648`)
are each the file offset immediately following a literal `0xFFFF` word (the
same terminator convention `*.NSQ`'s row table uses); the fourth (`138`) is
exactly where a fixed 20-entry, 6-byte-stride sub-table starting at `+18`
ends (`18 + 20*6 = 138`) — that sub-table's `u32` half is a strictly
descending, always-in-bounds sequence of offsets into `DISC.ALL` itself,
with several deltas repeating exactly (paired chunk boundaries, not random
data). Reads as `DISC.ALL`'s own internal packed-payload index, not a
directory of the 29 aliased files. A descending offset table is also
exactly the shape a *backward*-processing decompressor would need — a
concrete new lead for `reports/part13-depack.md`'s still-unproven
Pack-Ice-class decoder (Finding 3), not chased further this wave. Full
evidence chain: `reports/part13-formats.md` §2.

### The TRUE Ice! containers: a constant offset from the declared directory (discr-6by)

`docs/loriciel-formats.md` ss6 and `reports/part13-codec.md` established that
the directory's own `((start_track*10)+(start_sector-1))*512` formula points
at **decoy** bytes for the packed (flag=1) file class — the live Ice!
depacker's real input was only found by live-capturing RAM and searching the
disk image for the captured header. This wave (discr-6by) found the general
rule, byte-scanning `assets/disch/DSC` (773,120 B) for every `"Ice!"` magic
occurrence and cross-referencing against the directory:

```
true_offset = declared_offset + 404480        # 404480 B = 790 sectors, DSC only
```

Verified against **all 23** of the directory's flag=1 entries that carry an
`"Ice!"` header at this computed position (every one: header `P` == the
directory's own `byte_size` field, exactly) — and independently confirmed
bit-exact against all four live-Hatari ground-truth proof pairs
(`reports/part13-codec.md`'s DALLES01/PLAYER01/ENEMY01 sha256 table; its
DECOR00 value was taken before the bit-plane pass and is withdrawn there),
reproduced fully offline via `scripts/loriciel_depack.py`'s new
`extract_container()` + `depack_ice()`. Newly decoded this pass, never
before observed loading in any live session: **DECOR01/02/03/04.DAT**, all
four to a valid `32,032`-byte (`32` B palette + `320x200x4bpp` = `32,000` B
screen) ST low-res picture — see `reports/part14-containers.md`.

The 790-sector delta is not arbitrary: `docs/loriciel-formats.md` ss1's own
independently-measured disc geometry is "side 0: 860 sectors, **70 bad**" —
`860 - 70 = 790`. The true-container region begins immediately after all of
side 0's *good* sectors in this flattened image, consistent with PP's
hard-disk conversion having already resolved the bad-sector protection this
disc uses (ss1).

**Entries that don't carry an `"Ice!"` header at the predicted position**
(`PROGRAM.HA`, `DESDALLE.SPL`, `GONG.SPL`, `TOUCHDEF.SPL`, `VITRE15K.SPL`,
`DIC13.SPL`, `HEADS.DAT`) still land on real, structured content there —
not noise. Notably: **`PROGRAM.HA`'s true position** (`DSC $68000`) carries
a proper `HABS` header (magic + `u32`x6: load addr `$8000`, code len
`$D6FC`) with real 68000 code immediately following (`46FC 2700` = `move
#$2700,SR`, the same supervisor-mode-entry idiom `LAUNCHER.HA` and the boot
sector use) — a world away from the decoy bytes at `PROGRAM.HA`'s own
*declared* directory position (the bytes ss4 once described as the program;
see the retraction there). See `reports/part14-containers.md` for the
discr-zg4 angle this opens (not independently live-confirmed this pass).

**The bigger repo-root `.st` image (819,200 B)** carries the SAME
containers (all four proof-pair headers found there too, at the exact
addresses `reports/part13-codec.md` cites, e.g. `$75600` for DALLES01.DAT)
but at a **per-file variable** delta, not a constant one — because `.st` is
the raw physical floppy dump (protection intact) and DSC is PP's flattened,
already-de-protected conversion. Measured directly: reading a `.st`
container linearly reproduces the DSC ground truth for the first 5,120
bytes (10 sectors = exactly one track, ss3's "10 sectors/track" geometry) of
every 10-sector run, then a 10-sector (5,120 B) gap of foreign bytes
intervenes before the next 10-sector run resumes cleanly — repeating for
the whole container. This is the disc's own documented cylinder-major side
interleave (ss3: "logical track = cylinder×2 + side"): the true containers
live entirely on one side's tracks, and `.st`'s raw physical byte order
alternates that side's 10-sector tracks with the *other* side's 10-sector
tracks in between. `extract_container()` implements the DSC constant-delta
form only; `.st` needs this track-degapping pass, not implemented (DSC
alone already round-trips every proof pair, so no consumer needs it yet).

## 5. Gameplay facts from INSTRUCT.TXT relevant to disc-core

- Arena: per player, 2×4 floor tiles + 2×4 back-wall tiles, wall tile N
  destroys floor tile N.
- Wall tiles carry a hit-count rendered as a shape cycle:
  pentagon(5) → square(4) → triangle(3) → equals(2) → circle(1) → gone.
  Higher levels start deeper in the cycle.
- Lemniscate ("sideways 8") tiles are indestructible.
- Win conditions: drain life meter, or destroy all standable tiles.

These independently corroborate the reverse-engineered tile-HP model
(per-tile HP byte, per-disc damage at record +0x16, writer $A34C).

---

## 6. In-repo placement and verification (2026-08-31, this repository)

The files live in the repository:

- `assets/original/` — the bytes of the 34 entries at their **declared**
  offsets in `DSC`. Only the four flag=0 files there are the real file; the
  30 flag=1 files are decoys (see "True contents" below).
- `assets/disch/` — the PP adaptation: `DSC` itself, `HAGA`, `RUNME.TOS`,
  `DISC.PCH`, `D15H5.FIC`, and PP's `README.TXT`/`LOG.TXT`/`INSTRUCT.TXT`.

Verified in this repository against the primary bytes:

- The §3 directory layout reproduces **all 34 files of `assets/original/`
  byte-identical** from `assets/disch/DSC` (parse at `0x200`, offset formula
  as documented). That checks the directory reading, not that those bytes are
  what the game loads.
- `LAUNCHER.HA`'s `HABS` header reads exactly as §4 says: load `0x1000`,
  code len `0x1F72`, entry `BRA.W` (`6000 1BEC`) at `+0x1C`.
- `50.NSQ` begins `NSEQ` + `0x32` (= 50), as documented.
- **Correction to §3's contiguity claim**: the filesystem is NOT disjoint.
  `PROGRAM.HA` (`trk 4 sec 3` → `0x5400`–`0x18E00`) lies entirely INSIDE
  `DISC.ALL`'s span (`trk 2 sec 8`, 619 sectors → `0x3600`–`0x50C00`).
  `DISC.ALL` is an aliasing master entry covering other files' regions —
  consistent with its name and its own internal u32 table (§4). Neighbour
  contiguity holds for the verified examples (`LAUNCHER.HA`→`DISC.ALL`→
  `50.NSQ` by span end), but a general verifier must model overlap as
  legal, not an error. Owned by the `dscfs` tool's `verify` subcommand.

- **The aliasing is wider than one pair.** `dscfs verify`'s all-pairs check
  (run against `assets/disch/DSC`) finds `DISC.ALL`'s span containing or
  overlapping 29 of the intervening entries, not just `PROGRAM.HA` — every
  file between `PROGRAM.HA` and `ENEMY01.DAT` sits inside or across its
  `0x3600`–`0x50B72` span, and `50.NSQ` in turn overlaps the tail of
  `ENEMY01.DAT` and all of `VIC.DAT`. `DISC.ALL` reads as a master index
  over the whole packed-data region, not a special case around one file.
  Full span map in `reports/part13-dscfs.md`.
- **Tool**: `cargo run -p disc-tools --bin dscfs -- {ls,extract,verify,samples} <DSC>`
  parses this directory, extracts each file's true contents, bounds-checks +
  reports the declared span map above, and decodes `*.SPL` to WAV.
  `crates/disc-tools/src/bin/dscfs.rs`.

### True contents, and what `assets/original/` is

The game loads a flag=1 file from `declared offset + 404480` (§4, "The TRUE
Ice! containers"), raw or in an `Ice!` container, and a flag=0 file from its
declared offset. `crates/disc-assets`, `dscfs extract`/`samples`,
`loriciel_depack.py --extract` and the front end's graphics and sounds all follow
that rule.

`assets/original/` does not: it holds the declared-offset bytes, which for
every flag=1 file are decoys. Nothing that plays or draws the game may read it.
The files are kept as they are (whether to replace or remove them is the
project owner's decision).

Compared with the original (`crates/disc-assets/tests/reference_hashes.txt`
and its provenance):

| files | how confirmed |
|---|---|
| CONVERTX, CONVERTY, DISC01, IMPACT01, BONUS01, DALLES01, PLAYER01, ENEMY01 `.DAT` and all 11 `.SPL` | found whole and byte-identical in the RAM of a running match (`seeds/match_challenge.seed`) |
| DALLES01, PLAYER01, ENEMY01 | also equal to live Hatari captures at the depacker's exit (`reports/part13-codec.md`) |
| DECOR00-04 `.DAT` | equal to what the game's loader leaves at `$156fc` in Hatari (`tests/fixtures/backdrops.provenance.md`) |
| the other 10 (LAUNCHER.HA, DISC.ALL, `*.NSQ`, PROGRAM.HA, DISC, GENERIC, OPTIONS, HEADS, VIC) | not found whole in that RAM. DISC, GENERIC, OPTIONS and VIC equal the output of the game's own depacker run on the oracle's CPU (`reference_hashes.provenance.md`); the rest rest on the Python decoder. PROGRAM.HA's segments are compared in part (`openspec/changes/archive/2026-12-27-offline-asset-pipeline/design.md`) |
