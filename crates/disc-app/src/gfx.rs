//! Original ST graphics: the pixel-format decoders, the DALLES01 wall-icon
//! tiles and the PLAYER01/ENEMY01 animation frames, all drawn from the disk
//! image.
//!
//! # The pixel format
//!
//! Standard Atari ST low-resolution bitmap: `planes` contiguous interleaved
//! bitplanes per 16px word-group (word-column-major, MSB-first bit order --
//! bit 15 of each plane word is that group's leftmost pixel), plane 0
//! contributing index bit 0 up to plane N-1 contributing index bit N-1. No
//! mask channel, no chunky/nibble packing -- the depack routine's own
//! "chunky-to-planar" bit-scatter accumulator (`reports/part13-depack2.md`
//! Finding, `$344`-`$36a`) already produces this exact hardware-native
//! layout as its output, so the RAM copy needs no further transform.
//!
//! [`decode_planar`] is generic over width/height/plane-count and is
//! validated against a hand-built synthetic image in `tests` (the same
//! self-check method `reports/part13-art.md` used) before being trusted
//! against real data.
//!
//! # DALLES01: the wall icons
//!
//! [`decode_planar`] at `width_words=2` (32px), 4 planes, applied to
//! DALLES01's bytes starting at its own resident address (`$1D41C`, 31664
//! bytes), reproduces the manual's own six-shape wall-icon damage cycle:
//! equals, triangle, square, pentagon, circle, lemniscate, each a crisp
//! 32x16 icon starting at row 48 of the decode and repeating every 16 rows --
//! see [`TileShape`] and `reports/part13-sprites.md` for the row math and
//! rendered proof images.
//!
//! # PLAYER01/ENEMY01: the blitter's own format, disassembled live
//!
//! Searching the sprite files for a plausible layout failed
//! (`reports/part13-sprites.md` §2), so the game's own sprite blitter was
//! read instead. The frame blocks (in the program's segments) and the pixel
//! bytes of PLAYER01/ENEMY01 are one address space; `scripts/ghidra/q.sh`
//! over a RAM image of it found the routine that reads a frame block's pointer
//! and writes screen RAM directly: `sh scripts/ghidra/q.sh scan 6ce4` names every site
//! that copies a frame block's first long out to `$6ce4` (the animation
//! tail, `$f1ca`, matches `docs/disc-notes.md`'s "Part 12" section
//! byte-for-byte); one of those sites, at `$12dcc`/`$12f7c`, is not the
//! metadata copy -- it is the actual blit, decompiled from that code:
//!
//! ```text
//! $12dcc  A0 = ($6ce4).l           ; the frame block's OWN first long is a
//!                                  ; full 32-bit ABSOLUTE pointer to pixel
//!                                  ; data (not "category:offset" -- an
//!                                  ; earlier pass's byte-arithmetic guess
//!                                  ; at this field, reports/part13-
//!                                  ; sprites.md, was consistent with this,
//!                                  ; just not literally a raw pointer)
//! $12dd0  D7 = ($6cd6).w - 1       ; row counter, from frame block +$04
//! $12dda  tst.b ($6cb5).w ; bne $12f7c   ; frame block +$15 selects format
//! -- $12dec (cb5==0): 4 colour planes + 1 mask word, 16px wide, 10 B/row
//! -- $12f7c (cb5!=0): 3 colour planes + 1 mask word, 32px wide, 16 B/row
//! ```
//! Per 16px word-group: `planes` data words then one mask word (mask LAST,
//! not first), MSB-first, `and.w mask,(dest)` then `or.w data,(dest)+` per
//! plane -- opaque wherever the mask bit is 0, background preserved where
//! it's 1. [`decode_sprite_frame`] implements exactly this, generic over
//! the two widths/plane-counts the disassembly shows (the code also carries
//! a `ror.l`/`lsr.l` sub-pixel horizontal-shift path and three row-stride
//! variants selected by frame block +$14 -- both are the blitter's own
//! runtime screen-positioning machinery, irrelevant to decoding a frame's
//! pixels in isolation, so this decoder fixes the shift at 0 and ignores
//! that byte).
//!
//! **Proven, not guessed**: decoding player 1's idle/struck-down/dead/walk
//! frames and player 2's idle/struck-down frames (`disc_core::player`'s own
//! `ANIMS` table addresses) all produce a crisp, immediately recognisable
//! humanoid sprite in the right pose -- the idle frame is pixel-for-pixel
//! the same art as a live Hatari screenshot of the same standing pose
//! (`reports/part14-psprites.md` has the side-by-side and the disassembly
//! transcript in full; a template-match score against that screenshot's own
//! palette-index ground truth, aligned by search, moved from the prior
//! pass's ~27% (chance level) to a 100% exact index match on all 453 of the
//! idle frame's own opaque pixels). Player 2's frame-block pointers land inside
//! ENEMY01's own resident span (confirmed: `$4ac2c` for player 2's idle
//! cell 0 sits in `[$4A2F4, $59952)`) -- so in this 1-vs-1 game, "player 2"
//! and "the enemy" are the same on-screen character, drawn from ENEMY01's
//! data through the `cb5==0` (16px, 4-plane) path.
//!
//! # Where the bytes come from
//!
//! [`Art::decode`] reads everything from the disk image through
//! `disc_assets::DiskImage::resident_image`: the program's segments and each
//! asset at the ST address the original holds it, so frame blocks, animation
//! cells and pixel pointers are followed as they are. No RAM capture, seed or
//! emulator is involved, and nothing decoded is written to disk. Anything
//! that does not decode is an error: there is no substitute art.
//!
//! The image holds the files as loaded, before the game runs. The one
//! difference known in the data segment is the opponent's hit boxes (see
//! `disc_assets::resident`); no pixel field is affected.

use std::collections::HashMap;
use std::ops::Range;

use disc_assets::{DiskImage, asset_address};
use disc_core::Player;

/// Decode one Atari ST 9-bit `0RGB` palette register (3 bits/channel) to
/// 8-bit-per-channel RGB. `word`'s top 4 bits (rarely used, sometimes a
/// shadow/priority flag on later STE hardware) are ignored.
pub fn st_color_to_rgb(word: u16) -> [u8; 3] {
    let r = (word >> 8) & 7;
    let g = (word >> 4) & 7;
    let b = word & 7;
    [
        (u32::from(r) * 255 / 7) as u8,
        (u32::from(g) * 255 / 7) as u8,
        (u32::from(b) * 255 / 7) as u8,
    ]
}

/// The live 16-colour palette this crate renders original graphics with,
/// captured off real hardware registers (`$FF8240`..`$FF825E`, 16 words) via
/// `scripts/collect.py`'s `Hatari.dbg_capture("savebin ... $ff8240 $20")`
/// during a resumed `tmp/match_training.sav` session (`reports/part13-
/// sprites.md`). A palette is 32 bytes of ground truth, not derived pixel
/// data, so -- unlike a rendered atlas -- it is fine to carry as a constant
/// the same way `player.rs`'s frame tables already are.
pub const TRAINING_PALETTE: [u16; 16] = [
    0x0000, 0x0777, 0x0411, 0x0311, 0x0752, 0x0752, 0x0752, 0x0752, 0x0547, 0x0426, 0x0314, 0x0213,
    0x0752, 0x0752, 0x0752, 0x0752,
];

/// Decode a standard Atari ST low-res bitmap out of `bytes`. `width_words`
/// 16px word-groups wide, `height` rows tall, `planes` contiguous
/// interleaved bitplane words per group (`1..=4` for this game's 16-colour
/// mode). Returns one palette index (`0..(1<<planes)`) per pixel,
/// row-major, or `None` if `bytes` is shorter than `width_words * planes *
/// 2 * height`.
pub fn decode_planar(
    bytes: &[u8],
    width_words: usize,
    height: usize,
    planes: usize,
) -> Option<Vec<u8>> {
    assert!(
        planes <= 8,
        "decode_planar: at most 8 bitplanes are representable in a u8 index"
    );
    let stride = width_words * planes * 2;
    if width_words == 0 || height == 0 || bytes.len() < stride * height {
        return None;
    }
    let width = width_words * 16;
    let mut out = vec![0u8; width * height];
    let mut pos = 0usize;
    for y in 0..height {
        for c in 0..width_words {
            let mut words = [0u16; 8];
            for w in words.iter_mut().take(planes) {
                *w = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]);
                pos += 2;
            }
            for bit in 0..16 {
                let bmask = 1u16 << (15 - bit);
                let mut v = 0u8;
                for (p, &word) in words.iter().enumerate().take(planes) {
                    if word & bmask != 0 {
                        v |= 1 << p;
                    }
                }
                out[y * width + c * 16 + bit] = v;
            }
        }
    }
    Some(out)
}

const TILE_WIDTH_WORDS: usize = 2; // 32px
const TILE_HEIGHT: usize = 16;
const TILE_BYTES_PER_ROW: usize = TILE_WIDTH_WORDS * 4 * 2; // 16
const TILE_SHAPE_ROW0: usize = 48; // first shape-cycle tile's row index

/// `TILE_WIDTH_WORDS * 16`, exposed for callers building a texture/atlas.
pub const TILE_WIDTH: usize = TILE_WIDTH_WORDS * 16;
pub const TILE_HEIGHT_PX: usize = TILE_HEIGHT;

/// The wall-icon damage-cycle shapes DALLES01 carries, in the order they
/// appear in the depacked data (row `48 + 16*index`, `reports/part13-
/// sprites.md`). The manual describes a wear cycle across these six shapes;
/// this crate does not claim to have decoded the ST's own `hp`-to-shape
/// selection formula (see `main.rs`'s `tile_shape_for_hp` doc for the
/// display heuristic used instead) -- only that these six images exist,
/// decode cleanly, and match the manual's own shape names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileShape {
    Equals,
    Triangle,
    Square,
    Pentagon,
    Circle,
    Lemniscate,
}

impl TileShape {
    pub const ALL: [TileShape; 6] = [
        TileShape::Equals,
        TileShape::Triangle,
        TileShape::Square,
        TileShape::Pentagon,
        TileShape::Circle,
        TileShape::Lemniscate,
    ];

    fn index(self) -> usize {
        match self {
            TileShape::Equals => 0,
            TileShape::Triangle => 1,
            TileShape::Square => 2,
            TileShape::Pentagon => 3,
            TileShape::Circle => 4,
            TileShape::Lemniscate => 5,
        }
    }
}

/// Decode one shape's `TILE_WIDTH x TILE_HEIGHT_PX` palette-index grid out
/// of already-depacked DALLES01 bytes.
pub fn tile_shape_indices(dalles01: &[u8], shape: TileShape) -> Option<Vec<u8>> {
    let row0 = TILE_SHAPE_ROW0 + shape.index() * TILE_HEIGHT;
    let byte_off = row0 * TILE_BYTES_PER_ROW;
    let slice = dalles01.get(byte_off..)?;
    decode_planar(slice, TILE_WIDTH_WORDS, TILE_HEIGHT, 4)
}

/// Sentinel palette index meaning "transparent" -- the blitter's mask word
/// had a 1 bit here, so the background shows through rather than any
/// colour-plane bit. Not a valid palette entry (the ST only has 16), so it
/// can't collide with a real decoded pixel.
pub const SPRITE_TRANSPARENT: u8 = 0xff;

/// Decode one player/enemy animation frame straight out of `ram`, per the
/// blitter format the module doc's "PLAYER01/ENEMY01" section disassembles.
///
/// `frame_block_addr` is a 6-byte animation cell's own first four bytes,
/// dereferenced (`disc_core::player::Anim`'s cursor rule: `base + 6*cell`
/// names the CELL; the cell's own first longword, read out of `ram`, is the
/// frame block this function wants). `ram` must be ST memory from address 0
/// (the resident image) -- both the frame block's own fields and the
/// pixel data its first field points to are plain ST addresses into it.
///
/// Returns `(width, height, indices)`, row-major, one palette index per
/// pixel (`SPRITE_TRANSPARENT` where the mask hid it). `None` if `ram` is
/// too short to hold the frame block or the pixel span its own height
/// claims -- never panics on truncated or bogus memory.
pub fn decode_sprite_frame(ram: &[u8], frame_block_addr: u32) -> Option<(usize, usize, Vec<u8>)> {
    let fb = usize::try_from(frame_block_addr).ok()?;
    let hdr = ram.get(fb..fb + 22)?;
    let ptr = u32::from_be_bytes(hdr[0..4].try_into().ok()?);
    let height = i16::from_be_bytes(hdr[4..6].try_into().ok()?);
    if height <= 0 {
        return None;
    }
    let height = height as usize;
    // Frame block +$15 (`$6cb5` in the blitter): nonzero selects the
    // 32px/3-plane path ($12f7c), zero the 16px/4-plane one ($12dec).
    let masked3 = hdr[21] != 0;
    let (width, planes): (usize, usize) = if masked3 { (32, 3) } else { (16, 4) };
    let groups = width / 16;
    let row_bytes = groups * (planes + 1) * 2;
    let start = usize::try_from(ptr).ok()?;
    let need = row_bytes.checked_mul(height)?;
    let src = ram.get(start..start.checked_add(need)?)?;

    let mut out = vec![SPRITE_TRANSPARENT; width * height];
    let mut pos = 0usize;
    for y in 0..height {
        for g in 0..groups {
            let mut words = [0u16; 4];
            for w in words.iter_mut().take(planes) {
                *w = u16::from_be_bytes([src[pos], src[pos + 1]]);
                pos += 2;
            }
            let mask = u16::from_be_bytes([src[pos], src[pos + 1]]);
            pos += 2;
            for bit in 0..16 {
                let b = 15 - bit;
                if (mask >> b) & 1 != 0 {
                    continue; // transparent: leave the SPRITE_TRANSPARENT fill
                }
                let mut idx = 0u8;
                for (p, &w) in words.iter().enumerate().take(planes) {
                    if (w >> b) & 1 != 0 {
                        idx |= 1 << p;
                    }
                }
                out[y * width + g * 16 + bit] = idx;
            }
        }
    }
    Some((width, height, out))
}

/// Resolve an `anim_cursor` (`disc_core::types::Player::anim_cursor`, always
/// `anim_base + 6*anim_cell` -- one catalogued animation cell's own ST
/// address) to the frame block it points at: the cell's first four bytes.
pub fn frame_block_addr_for_cursor(ram: &[u8], cursor: u32) -> Option<u32> {
    let c = usize::try_from(cursor).ok()?;
    let b = ram.get(c..c + 4)?;
    Some(u32::from_be_bytes(b.try_into().ok()?))
}

/// One decoded picture, RGBA, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

impl Picture {
    /// Colour palette indices with [`TRAINING_PALETTE`];
    /// [`SPRITE_TRANSPARENT`] gets alpha 0.
    fn from_indices(width: usize, height: usize, indices: &[u8]) -> Self {
        let mut rgba = Vec::with_capacity(indices.len() * 4);
        for &i in indices {
            if i == SPRITE_TRANSPARENT {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let [r, g, b] = st_color_to_rgb(TRAINING_PALETTE[usize::from(i & 0xf)]);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        Self {
            width: width as u16,
            height: height as u16,
            rgba,
        }
    }

    fn texture(&self) -> macroquad::texture::Texture2D {
        let image = macroquad::texture::Image {
            width: self.width,
            height: self.height,
            bytes: self.rgba.clone(),
        };
        let texture = macroquad::texture::Texture2D::from_image(&image);
        texture.set_filter(macroquad::texture::FilterMode::Nearest);
        texture
    }
}

/// Every picture the front end draws, decoded but not yet on the GPU, so it
/// can be built (and tested) without a window.
#[derive(Debug)]
pub struct Art {
    /// The wall icons, in [`TileShape::ALL`] order.
    pub tiles: [Picture; 6],
    /// One frame per animation cell of `disc_core::player::ANIMS`, keyed by
    /// the cell's ST address (`Player::anim_cursor`).
    pub sprites: HashMap<u32, Picture>,
}

/// The sheets a frame block's pixel pointer may point into.
const SPRITE_SHEETS: [&str; 2] = ["PLAYER01.DAT", "ENEMY01.DAT"];
const TILE_SHEET: &str = "DALLES01.DAT";

/// Where `name` lies in the resident image.
fn resident_span(image: &DiskImage, name: &str) -> Result<Range<usize>, String> {
    let start = asset_address(name).ok_or_else(|| format!("{name}: no load address"))? as usize;
    let len = image.file(name).map_err(|e| e.to_string())?.len();
    Ok(start..start + len)
}

impl Art {
    /// Decode all the pictures from the disk image. Fails, saying what did
    /// not decode, rather than leaving a picture out.
    pub fn decode(image: &DiskImage) -> Result<Self, String> {
        let memory = image.resident_image().map_err(|e| e.to_string())?;

        let dalles = memory
            .get(resident_span(image, TILE_SHEET)?)
            .ok_or_else(|| format!("{TILE_SHEET}: outside memory"))?;
        let mut tiles = Vec::with_capacity(TileShape::ALL.len());
        for shape in TileShape::ALL {
            let indices = tile_shape_indices(dalles, shape)
                .ok_or_else(|| format!("{TILE_SHEET}: too short for the {shape:?} icon"))?;
            tiles.push(Picture::from_indices(TILE_WIDTH, TILE_HEIGHT_PX, &indices));
        }
        let tiles = tiles.try_into().map_err(|_| "six wall icons".to_string())?;

        let mut sheets = Vec::with_capacity(SPRITE_SHEETS.len());
        for name in SPRITE_SHEETS {
            sheets.push(resident_span(image, name)?);
        }
        let mut sprites = HashMap::new();
        for anim in disc_core::player::ANIMS {
            for cell in 0..anim.holds.len() as u32 {
                let cursor = anim.start + 6 * cell;
                if sprites.contains_key(&cursor) {
                    continue;
                }
                let picture = sprite_picture(&memory, &sheets, cursor).ok_or_else(|| {
                    format!("animation cell ${cursor:X}: no frame in the sprite files")
                })?;
                sprites.insert(cursor, picture);
            }
        }
        Ok(Self { tiles, sprites })
    }
}

/// The frame of the animation cell at `cursor`, if its pixels lie in one of
/// `sheets`.
fn sprite_picture(memory: &[u8], sheets: &[Range<usize>], cursor: u32) -> Option<Picture> {
    let block = frame_block_addr_for_cursor(memory, cursor)?;
    let pixels = frame_block_addr_for_cursor(memory, block)? as usize;
    if !sheets.iter().any(|s| s.contains(&pixels)) {
        return None;
    }
    let (width, height, indices) = decode_sprite_frame(memory, block)?;
    Some(Picture::from_indices(width, height, &indices))
}

/// The animation cell to draw for `player`, `known` saying which cells have
/// a picture. Normally `anim_cursor`. When a sequence has run out and no
/// handler has loaded another, the cursor stands one past the last cell
/// (seen after player 1's turn, `$2f7e`); the original goes on blitting the
/// frame block it last copied (`$6ce4`), which is the last shown cell's.
pub fn drawn_cell(player: &Player, known: impl Fn(u32) -> bool) -> u32 {
    if known(player.anim_cursor) {
        player.anim_cursor
    } else {
        player.anim_base + 6 * u32::from(player.anim_shown)
    }
}

/// Player/enemy sprite textures, one per animation cell -- built once, up
/// front, exactly like [`TileAtlas`], so drawing stays a read-only lookup
/// (`draw_match` takes `&MatchState`, not `&mut`). Empty
/// ([`SpriteAtlas::default`]) only in `#[cfg(test)]`, where there is no
/// graphics context; the game always has [`SpriteAtlas::load`]'s.
#[derive(Clone, Default)]
pub struct SpriteAtlas {
    frames: HashMap<u32, (macroquad::texture::Texture2D, u16, u16)>,
}

impl SpriteAtlas {
    /// Upload `art`'s frames. Needs a graphics context.
    pub fn load(art: &Art) -> Self {
        let frames = art
            .sprites
            .iter()
            .map(|(&cursor, p)| (cursor, (p.texture(), p.width, p.height)))
            .collect();
        Self { frames }
    }

    /// The texture and its pixel size for `player`'s [`drawn_cell`]. `None`
    /// for an empty atlas, or a player in no catalogued sequence.
    pub fn texture(&self, player: &Player) -> Option<(&macroquad::texture::Texture2D, u16, u16)> {
        let cell = drawn_cell(player, |c| self.frames.contains_key(&c));
        self.frames.get(&cell).map(|(t, w, h)| (t, *w, *h))
    }
}

/// The six [`TileShape`] icons, built once into GPU textures. Cheap to clone
/// into a `MatchState` -- `macroquad::texture::Texture2D` is `Arc`-backed
/// internally, same reasoning `audio::Sfx`'s doc gives for `Sound`.
/// [`TileAtlas::default`] (no textures) is for `#[cfg(test)]` only.
#[derive(Clone, Default)]
pub struct TileAtlas {
    textures: Option<[macroquad::texture::Texture2D; 6]>,
}

impl TileAtlas {
    /// Upload `art`'s icons. Needs a graphics context.
    pub fn load(art: &Art) -> Self {
        Self {
            textures: Some(art.tiles.each_ref().map(Picture::texture)),
        }
    }

    /// The texture for `shape`, if the atlas loaded.
    pub fn texture(&self, shape: TileShape) -> Option<&macroquad::texture::Texture2D> {
        self.textures.as_ref().map(|t| &t[shape.index()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The self-check `reports/part13-art.md` used before trusting a decode
    /// against real data: a hand-built image, round-tripped by hand into the
    /// exact byte layout `decode_planar` consumes, must come back pixel for
    /// pixel identical to what was encoded.
    #[test]
    fn decode_planar_round_trips_a_synthetic_image() {
        // 32x3 image (2 word-groups, 4 planes), index = (x + y) % 16, encoded
        // by hand into 4-bitplane-interleaved bytes.
        let width_words = 2;
        let height = 3;
        let planes = 4;
        let width = width_words * 16;
        let mut expected = vec![0u8; width * height];
        for y in 0..height {
            for x in 0..width {
                expected[y * width + x] = ((x + y) % 16) as u8;
            }
        }
        let mut bytes = Vec::new();
        for y in 0..height {
            for c in 0..width_words {
                let mut plane_words = [0u16; 4];
                for bit in 0..16 {
                    let x = c * 16 + bit;
                    let v = expected[y * width + x];
                    for (p, word) in plane_words.iter_mut().enumerate().take(planes) {
                        if v & (1 << p) != 0 {
                            *word |= 1 << (15 - bit);
                        }
                    }
                }
                for w in plane_words {
                    bytes.extend_from_slice(&w.to_be_bytes());
                }
            }
        }
        let decoded = decode_planar(&bytes, width_words, height, planes).unwrap();
        assert_eq!(decoded, expected);
    }

    #[test]
    fn decode_planar_rejects_short_input() {
        assert_eq!(decode_planar(&[0, 0, 0, 0], 2, 3, 4), None);
        assert_eq!(decode_planar(&[], 1, 1, 1), None);
    }

    #[test]
    fn decode_planar_handles_single_plane() {
        // 16x1, 1 plane: MSB set means index 1, else 0.
        let bytes = 0b1010_0000_0000_0000u16.to_be_bytes();
        let decoded = decode_planar(&bytes, 1, 1, 1).unwrap();
        assert_eq!(
            decoded,
            vec![1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn st_color_to_rgb_matches_known_values() {
        assert_eq!(st_color_to_rgb(0x0000), [0, 0, 0]);
        assert_eq!(st_color_to_rgb(0x0777), [255, 255, 255]);
        // 4 -> 4*255/7 = 145 (integer division)
        assert_eq!(st_color_to_rgb(0x0411), [145, 36, 36]);
    }

    #[test]
    fn tile_shape_indices_needs_the_shape_cycle_span() {
        // A buffer too short to reach TileShape::Lemniscate's row must fail
        // closed (None), not panic or silently truncate.
        let short = vec![0u8; TILE_SHAPE_ROW0 * TILE_BYTES_PER_ROW];
        assert_eq!(tile_shape_indices(&short, TileShape::Equals), None);

        let enough = vec![0u8; (TILE_SHAPE_ROW0 + 6 * TILE_HEIGHT) * TILE_BYTES_PER_ROW];
        let decoded = tile_shape_indices(&enough, TileShape::Lemniscate).unwrap();
        assert_eq!(decoded.len(), TILE_WIDTH * TILE_HEIGHT_PX);
    }

    #[test]
    fn tile_shape_all_covers_six_distinct_indices() {
        let idxs: std::collections::HashSet<usize> =
            TileShape::ALL.iter().map(|s| s.index()).collect();
        assert_eq!(idxs.len(), 6);
    }

    /// Hand-build a tiny "RAM image" with a frame block at address 0x100
    /// pointing at pixel data at 0x200, masked-3-plane (32px) format, and
    /// check the decode against pixels chosen by hand -- the same
    /// round-trip self-check `decode_planar`'s own test uses, before this
    /// decoder is trusted against the game's own data.
    #[test]
    fn decode_sprite_frame_round_trips_masked_3plane() {
        let width = 32;
        let height = 2;
        let ptr: u32 = 0x200;
        let mut ram = vec![0u8; 0x200 + width * height]; // grown below
        ram.resize(0x300, 0);
        // Frame block at 0x100: ptr(4) height(2) w3(2) w4(2) xdelta(2)
        // hitbox(8) cb4(1) cb5(1) = 22 bytes.
        let fb = 0x100usize;
        ram[fb..fb + 4].copy_from_slice(&ptr.to_be_bytes());
        ram[fb + 4..fb + 6].copy_from_slice(&(height as i16).to_be_bytes());
        ram[fb + 20] = 0; // cb4
        ram[fb + 21] = 1; // cb5 != 0 -> 32px, 3 planes

        // Row 0: leftmost pixel of group 0 = index 5 (0b101, planes 0+2 set),
        // opaque; second pixel transparent (mask bit 1). Rest 0 and opaque.
        // Row 1: group 1's leftmost pixel = index 2, opaque.
        let row_bytes = 16usize; // 2 groups * (3 planes + mask) * 2 bytes
        let mut pixels = vec![(0u8, true); width * height];
        pixels[0] = (5, true);
        pixels[1] = (0, false); // transparent
        pixels[width + 16] = (2, true); // row 1, group 1, bit 0

        let mut src = vec![0u8; row_bytes * height];
        for y in 0..height {
            for g in 0..2 {
                let mut words = [0u16; 3];
                let mut mask = 0u16;
                for bit in 0..16 {
                    let (idx, opaque) = pixels[y * width + g * 16 + bit];
                    let b = 15 - bit;
                    if !opaque {
                        mask |= 1 << b;
                        continue;
                    }
                    for (p, word) in words.iter_mut().enumerate() {
                        if idx & (1 << p) != 0 {
                            *word |= 1 << b;
                        }
                    }
                }
                let base = y * row_bytes + g * 8;
                for (p, w) in words.iter().enumerate() {
                    src[base + p * 2..base + p * 2 + 2].copy_from_slice(&w.to_be_bytes());
                }
                src[base + 6..base + 8].copy_from_slice(&mask.to_be_bytes());
            }
        }
        ram[ptr as usize..ptr as usize + src.len()].copy_from_slice(&src);

        let (w, h, decoded) = decode_sprite_frame(&ram, fb as u32).unwrap();
        assert_eq!((w, h), (width, height));
        assert_eq!(decoded[0], 5);
        assert_eq!(decoded[1], SPRITE_TRANSPARENT);
        assert_eq!(decoded[width + 16], 2);
    }

    #[test]
    fn decode_sprite_frame_rejects_short_ram() {
        assert_eq!(decode_sprite_frame(&[0u8; 4], 0x100), None);
        // A frame block claiming a huge height must fail closed, not panic.
        let mut ram = vec![0u8; 64];
        ram[0..4].copy_from_slice(&0u32.to_be_bytes());
        ram[4..6].copy_from_slice(&30000i16.to_be_bytes());
        assert_eq!(decode_sprite_frame(&ram, 0), None);
    }

    #[test]
    fn decode_sprite_frame_rejects_nonpositive_height() {
        let mut ram = vec![0u8; 64];
        ram[4..6].copy_from_slice(&0i16.to_be_bytes());
        assert_eq!(decode_sprite_frame(&ram, 0), None);
    }

    #[test]
    fn frame_block_addr_for_cursor_reads_the_cells_own_pointer() {
        let mut ram = vec![0u8; 64];
        ram[16..20].copy_from_slice(&0x1234u32.to_be_bytes());
        assert_eq!(frame_block_addr_for_cursor(&ram, 16), Some(0x1234));
        assert_eq!(frame_block_addr_for_cursor(&ram, 61), None); // truncated
    }

    #[test]
    fn sprite_atlas_default_has_no_textures() {
        assert_eq!(SpriteAtlas::default().texture(&Player::default()), None);
    }

    fn tracked_image() -> DiskImage {
        DiskImage::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("the tracked image parses")
    }

    /// The idle frame of player 1 is 48 rows high and has 453 opaque pixels:
    /// the pixels that matched a Hatari screenshot exactly
    /// (`reports/part14-psprites.md`).
    #[test]
    fn the_tracked_image_alone_gives_the_art() {
        let art = Art::decode(&tracked_image()).expect("every picture decodes");
        let idle = &art.sprites[&0x2c78];
        assert_eq!((idle.width, idle.height), (32, 48));
        assert_eq!(idle.rgba.chunks(4).filter(|p| p[3] != 0).count(), 453);
        assert_eq!(art.tiles.len(), 6);
    }

    /// Whatever player 1 does, there is a picture to draw: no tick of a
    /// long run with a wandering joystick falls back to a rectangle.
    #[test]
    fn a_wandering_player_always_has_a_picture() {
        use disc_core::{DirBits, Input};
        let art = Art::decode(&tracked_image()).expect("every picture decodes");
        let mut state = crate::round::Match::fresh_round_state();
        let mut random = 1u64;
        let mut dir = DirBits::NONE;
        let mut past_the_end = 0;
        for tick in 0..20_000 {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            if tick % 25 == 0 {
                dir = [
                    DirBits::NONE,
                    DirBits::UP,
                    DirBits::DOWN,
                    DirBits::LEFT,
                    DirBits::RIGHT,
                ][(random >> 40) as usize % 5];
            }
            let p1 = Input {
                dir,
                ..Input::default()
            };
            state.tick([p1, Input::default()]);
            for p in &state.players {
                let known = |c| art.sprites.contains_key(&c);
                past_the_end += u32::from(!known(p.anim_cursor));
                assert!(known(drawn_cell(p, known)), "tick {tick}: {p:?}");
            }
        }
        // Before player 1's right turn was transcribed (it used the left
        // turn's cells), about 2% of these ticks left the cursor one past a
        // finished sequence. `drawn_cell` still covers that case; the run
        // no longer reaches it.
        assert_eq!(past_the_end, 0, "a cursor left its sequence");
    }

    /// Every picture decoded from the disk image equals the one decoded from
    /// the RAM of a running match. Needs `seeds/match_challenge.seed` (never
    /// committed; `DISCR_SEED` names it elsewhere); says `SKIPPED` without.
    #[test]
    fn the_art_equals_the_art_in_a_running_match() {
        use std::io::Write;
        let path = std::env::var("DISCR_SEED").unwrap_or_else(|_| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../seeds/match_challenge.seed"
            )
            .into()
        });
        let ram = match std::fs::read(&path) {
            Ok(ram) => ram,
            Err(e) => {
                writeln!(
                    std::io::stderr(),
                    "SKIPPED: seed RAM comparison, {path}: {e}"
                )
                .expect("stderr");
                return;
            }
        };
        let image = tracked_image();
        let art = Art::decode(&image).expect("every picture decodes");
        let dalles = resident_span(&image, TILE_SHEET).unwrap();
        for (shape, tile) in TileShape::ALL.into_iter().zip(&art.tiles) {
            let indices = tile_shape_indices(&ram[dalles.clone()], shape).unwrap();
            let theirs = Picture::from_indices(TILE_WIDTH, TILE_HEIGHT_PX, &indices);
            assert_eq!(*tile, theirs, "{shape:?}");
        }
        let sheets: Vec<_> = SPRITE_SHEETS
            .iter()
            .map(|n| resident_span(&image, n).unwrap())
            .collect();
        for (&cursor, picture) in &art.sprites {
            let theirs = sprite_picture(&ram, &sheets, cursor);
            assert_eq!(Some(picture), theirs.as_ref(), "cell ${cursor:X}");
        }
    }
}
