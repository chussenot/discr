//! The picture behind the court, and the colours of the match it belongs to.
//!
//! The loader `$154dc` picks the files by the opponent number `$6c60`: the
//! table at `$67a6` points to a list of (file name, address) pairs, the first
//! of which is the backdrop, loaded at `$156fc` as sixteen colour words and a
//! 32000 byte screen. `tests/fixtures/backdrops.ndjson` holds what the
//! original loaded for each number.

use disc_assets::DiskImage;

use crate::frame::{Frame, HEIGHT, LineColours, SCREEN_BYTES, match_palette};

/// The table of file lists, one long per `$6c60` value.
const LISTS: usize = 0x67A6;
/// Colour words before the screen in a backdrop file.
const TABLE_BYTES: usize = 32;
/// What `$11618` writes to colour 15 of the table (`$1571a`) once it has kept
/// the picture's own for the court band (`$6c54`).
const LOWER_COLOUR_15: u16 = 0x0200;

/// One match's backdrop.
#[derive(Clone)]
pub struct Backdrop {
    /// The picture's colour indices, without floors and walls.
    picture: Vec<u8>,
    /// The sixteen words at `$156fc` during the match.
    pub table: LineColours,
    /// Colour 15 of the court band, `$6c54`.
    court_colour_15: u16,
    /// The colours of a two-player match, as it starts and exchanged.
    series: [LineColours; 2],
}

/// `$11644` and `$11664`: see [`Backdrop::series_frame`].
const SERIES_COLOURS: [usize; 2] = [0x11644, 0x11664];

impl Backdrop {
    /// The backdrop of a match against `opponent` (1-18). `memory` is the
    /// image's resident memory, which holds the game's table.
    ///
    /// Number 0, the front screens' `DECOR00.DAT`, is refused: it is no match's
    /// backdrop, and the colour changes made here are a match's.
    pub fn load(image: &DiskImage, memory: &[u8], opponent: u8) -> Result<Self, String> {
        if !(1..=18).contains(&opponent) {
            return Err(format!("no match backdrop for opponent {opponent}"));
        }
        let name = file_name(memory, opponent)
            .ok_or_else(|| format!("opponent {opponent}: no backdrop in the game's table"))?;
        let file = image.file(name).map_err(|e| e.to_string())?;
        let (words, screen) = file
            .split_at_checked(TABLE_BYTES)
            .ok_or_else(|| format!("{name}: too short"))?;
        let screen: &[u8; SCREEN_BYTES] = screen
            .try_into()
            .map_err(|_| format!("{name}: not a screen"))?;
        let mut table: LineColours =
            std::array::from_fn(|i| u16::from_be_bytes([words[2 * i], words[2 * i + 1]]));
        let court_colour_15 = std::mem::replace(&mut table[15], LOWER_COLOUR_15);
        let picture = Frame::from_screen(screen, [[0; 16]; HEIGHT]).pixels;
        let mut series = [[0; 16]; 2];
        for (colours, at) in series.iter_mut().zip(SERIES_COLOURS) {
            let words = memory
                .get(at..at + TABLE_BYTES)
                .ok_or_else(|| format!("${at:X} is outside memory"))?;
            *colours =
                std::array::from_fn(|i| u16::from_be_bytes([words[2 * i], words[2 * i + 1]]));
        }
        Ok(Self {
            picture,
            table,
            court_colour_15,
            series,
        })
    }

    /// A new frame of the match: the picture, with the colours of each line.
    pub fn frame(&self) -> Frame {
        Frame {
            pixels: self.picture.clone(),
            palette: match_palette(self.table, self.court_colour_15),
        }
    }

    /// A new frame of a two-player match (`$11622`): the picture, with the
    /// game's own sixteen colours in place of the file's, by whether the
    /// players have exchanged sides.
    pub fn series_frame(&self, exchanged: bool) -> Frame {
        let mut table = self.series[usize::from(exchanged)];
        let court_colour_15 = std::mem::replace(&mut table[15], LOWER_COLOUR_15);
        Frame {
            pixels: self.picture.clone(),
            palette: match_palette(table, court_colour_15),
        }
    }
}

/// The first name of `opponent`'s list.
fn file_name(memory: &[u8], opponent: u8) -> Option<&str> {
    let long = |at: usize| {
        let bytes = memory.get(at..at + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
    };
    let name = long(long(LISTS + 4 * usize::from(opponent))?)?;
    let rest = memory.get(name..)?;
    std::str::from_utf8(&rest[..rest.iter().position(|&b| b == 0)?]).ok()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::frame::WIDTH;
    use crate::frame::fixtures::{records, sha256};

    const BACKDROPS: &str = include_str!("../../../tests/fixtures/backdrops.ndjson");

    fn image() -> DiskImage {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        DiskImage::open(std::path::Path::new(path)).expect("the tracked disk image")
    }

    /// Hatari's `$156fc` in the first and second match of a two-player
    /// series (`screens_two_palette.ndjson`).
    #[test]
    fn a_two_player_match_has_the_original_s_colours() {
        const SERIES: &str = include_str!("../../../tests/fixtures/screens_two_palette.ndjson");
        let backdrop = challenge();
        for (tag, exchanged) in [("m1", false), ("m2", true)] {
            let line = SERIES
                .lines()
                .find(|l| l.contains(&format!("\"tag\":\"{tag}\"")))
                .expect("the record");
            let at = line.find("\"palette\":\"").expect("a palette") + 11;
            let words: LineColours = std::array::from_fn(|i| {
                u16::from_str_radix(&line[at + 4 * i..at + 4 * i + 4], 16).expect("a colour")
            });
            // The lower band shows `$156fc` itself.
            let drawn = backdrop.series_frame(exchanged);
            assert_eq!(drawn.palette[HEIGHT - 1], words, "{tag}");
        }
    }

    /// The file each number selects holds what Hatari found at `$156fc` after
    /// the original's own loader ran.
    #[test]
    fn every_opponent_gets_the_file_the_original_loads() {
        let image = image();
        let memory = image.resident_image().unwrap();
        let mut checked = 0;
        for line in BACKDROPS.lines() {
            let value = |key: &str| {
                let at = line.find(key).expect("field") + key.len();
                line[at..].split(['"', ',', '}']).next().expect("value")
            };
            let opponent: u8 = value("\"opponent_6c60\":").parse().unwrap();
            let name = file_name(&memory, opponent).expect("a name");
            let file = image.file(name).unwrap();
            assert_eq!(sha256(&file), value("\"sha256\":\""), "{opponent} {name}");
            // Number 0 is the front screens: its file, but not a match.
            assert_eq!(
                Backdrop::load(&image, &memory, opponent).is_ok(),
                opponent != 0
            );
            checked += 1;
        }
        assert_eq!(checked, 19);
        assert!(Backdrop::load(&image, &memory, 19).is_err());
    }

    fn challenge() -> Backdrop {
        let image = image();
        let memory = image.resident_image().unwrap();
        Backdrop::load(&image, &memory, 15).unwrap()
    }

    /// All 200 lines of sixteen colours, against every reference frame.
    #[test]
    fn the_palette_lines_are_the_original_s() {
        let frame = challenge().frame();
        for r in records() {
            assert_eq!(
                sha256(&frame.palette_bytes()),
                r.field("palette_sha256"),
                "{}",
                r.name
            );
        }
    }

    /// No cycling: at every frame of the recorded runs the palette's sources
    /// are the ones the backdrop gives.
    #[test]
    fn the_colours_hold_still_from_frame_to_frame() {
        const SEQUENCE: &str = include_str!("../../../tests/fixtures/palette_sequence.ndjson");
        let backdrop = challenge();
        let table: String = backdrop.table.iter().map(|c| format!("{c:04x}")).collect();
        assert!(!SEQUENCE.is_empty());
        for line in SEQUENCE.lines() {
            // Match flag set, no fade, target `$156fc`, court colour 15.
            let flags = format!("\"flags_6c4a\":\"ffff0000000156fc0002{:04x}\"", 0x0201);
            assert!(line.contains(&flags), "{line}");
            assert!(
                line.contains(&format!("\"table_156fc\":\"{table}\"")),
                "{line}"
            );
            assert_eq!(backdrop.court_colour_15, 0x0201);
        }
    }

    /// `(left, top, right, bottom)`, inclusive.
    type Rect = (usize, usize, usize, usize);

    /// What the original draws over the backdrop in every frame: the names and
    /// meters, the clock's colon, and the tiles (`$121d0`, group 4).
    const ALWAYS_COVERED: [Rect; 8] = [
        (1, 2, 69, 30),
        (136, 2, 181, 17),
        (208, 2, 317, 30),
        (159, 13, 159, 13),
        (159, 17, 159, 17),
        (96, 75, 223, 107),
        (82, 111, 236, 123),
        (0, 157, 319, 197),
    ];

    /// What else each reference frame has on it: players, discs, effects and
    /// their shadows, where they reach outside the rectangles above.
    fn moving(name: &str) -> &'static [Rect] {
        match name {
            "seed" => &[
                (162, 108, 170, 110),
                (211, 124, 226, 156),
                (81, 154, 158, 156),
            ],
            "idle_001" => &[
                (160, 108, 168, 110),
                (211, 124, 226, 156),
                (81, 154, 158, 156),
            ],
            "idle_160" => &[
                (241, 93, 318, 151),
                (179, 108, 184, 110),
                (212, 124, 229, 156),
            ],
            "idle_300" => &[
                (139, 108, 145, 110),
                (211, 124, 226, 156),
                (180, 137, 196, 142),
            ],
            "idle_400" => &[
                (107, 108, 117, 110),
                (96, 124, 124, 138),
                (211, 124, 226, 156),
                (196, 155, 204, 156),
            ],
            "idle_700" => &[
                (138, 108, 149, 110),
                (177, 108, 183, 110),
                (128, 124, 156, 138),
                (216, 136, 222, 156),
            ],
            "play_070" => &[
                (155, 108, 163, 110),
                (111, 124, 128, 156),
                (224, 124, 228, 124),
            ],
            "play_230" => &[
                (102, 108, 111, 110),
                (88, 110, 96, 110),
                (252, 120, 267, 156),
            ],
            _ => panic!("no rectangles for {name}"),
        }
    }

    fn covered(rects: &[Rect], at: usize) -> bool {
        let (x, y) = (at % WIDTH, at / WIDTH);
        rects
            .iter()
            .any(|&(l, t, r, b)| (l..=r).contains(&x) && (t..=b).contains(&y))
    }

    /// Outside what the original draws over it, every pixel of the backdrop is
    /// the reference frame's.
    #[test]
    fn the_backdrop_region_is_the_original_s() {
        let drawn = challenge().frame();
        for r in records() {
            let Some(original) = r.reference() else {
                continue;
            };
            let rects = [&ALWAYS_COVERED[..], moving(r.name)].concat();
            let open: Vec<usize> = (0..drawn.pixels.len())
                .filter(|&at| !covered(&rects, at))
                .collect();
            let wrong = open
                .iter()
                .filter(|&&at| drawn.pixels[at] != original.pixels[at])
                .count();
            assert_eq!(wrong, 0, "{}", r.name);
            // More than half the screen is compared in every frame.
            assert!(open.len() > 32_000, "{}: {} pixels", r.name, open.len());
        }
    }

    /// The seed's restore buffer (`$1571c`) is the backdrop with the tiles
    /// drawn in: nothing else may differ.
    #[test]
    fn the_seed_s_restore_buffer_differs_only_in_the_tiles() {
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
                writeln!(std::io::stderr(), "SKIPPED: restore buffer, {path}: {e}")
                    .expect("stderr");
                return;
            }
        };
        let buffer = ram[0x1571C..0x1571C + SCREEN_BYTES]
            .try_into()
            .expect("a screen");
        let theirs = Frame::from_screen(buffer, [[0; 16]; HEIGHT]);
        let drawn = challenge().frame();
        let wrong: Vec<usize> = (0..drawn.pixels.len())
            .filter(|&at| drawn.pixels[at] != theirs.pixels[at])
            .collect();
        assert!(!wrong.is_empty(), "the tiles are in the buffer");
        assert!(
            wrong.iter().all(|&at| covered(&ALWAYS_COVERED[5..], at)),
            "differences outside the tiles"
        );
    }
}
