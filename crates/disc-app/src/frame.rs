//! The picture as the original has it: 320x200 colour indices and the sixteen
//! colours of each line. No GPU and no window, so a frame drawn here can be
//! compared in a test with the original's own.
//!
//! The reference is the original's screen buffer at `$9700`, just before the
//! buffer swap, and the colours its two interrupt handlers give each line
//! (`scripts/capture_frames.py`, `tests/fixtures/frames.provenance.md`).

#[cfg(test)]
pub mod fixtures;

use crate::gfx::{SPRITE_OR, SPRITE_TRANSPARENT, st_color_to_rgb};

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;

#[cfg_attr(not(test), allow(dead_code))]
/// Bytes of an ST low-resolution screen: 160 per line.
pub const SCREEN_BYTES: usize = 160 * HEIGHT;

/// The bits of an ST colour word the machine keeps (`0RGB`, three per gun).
const COLOUR_BITS: u16 = 0x0777;

/// The sixteen ST colour words of one line.
pub type LineColours = [u16; 16];

/// The first line of the court band: Timer B counts `$28` lines (`$81a6`).
const COURT_LINE: usize = 40;
/// The first line of the last band: `$55` lines more (`$8350`).
const LOWER_LINE: usize = COURT_LINE + 85;
/// What the VBL handler writes to colours 4-7 and 12-15 (`$81c0`-`$81d4`).
const TOP_COLOUR: u16 = 0x0752;

/// The colours of each line of a match frame, with no fade running.
///
/// `table` is the sixteen words at `$156FC` and `court_colour_15` the word at
/// `$6c54`. On the ST the handler's last write, colour 15, lands a few pixels
/// into line 40; here a line has one palette, the new one.
pub fn match_palette(table: LineColours, court_colour_15: u16) -> [LineColours; HEIGHT] {
    let mut top = table;
    for i in [4, 5, 6, 7, 12, 13, 14, 15] {
        top[i] = TOP_COLOUR;
    }
    let mut court = table;
    court[15] = court_colour_15;
    std::array::from_fn(|line| match line {
        0..COURT_LINE => top,
        COURT_LINE..LOWER_LINE => court,
        _ => table,
    })
}

/// The sixteen colours being faded by the VBL handler (`$8250`-`$82f2`,
/// flags `$6c4c` in and `$6c4d` out, counter `$6c52`). Every third VBL each of
/// the three guns of each colour moves one level: towards the target table
/// while fading in, towards black while fading out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fade {
    pub colours: LineColours,
    pub fading_in: bool,
    pub fading_out: bool,
    pub counter: u16,
}

impl Fade {
    /// A fade in from black, as at a match's opening (`$12142`).
    pub fn from_black() -> Self {
        Self {
            colours: [0; 16],
            fading_in: true,
            fading_out: false,
            counter: 0,
        }
    }

    /// Whether the handler still has a fade to run.
    pub fn running(&self) -> bool {
        self.fading_in || self.fading_out
    }

    /// One VBL. A flag stays set by any step that moved a gun, so a fade ends
    /// one step after it arrives.
    pub fn vbl(&mut self, target: &LineColours) {
        if self.fading_in && self.count_down() {
            self.fading_in = false;
            for (colour, &to) in self.colours.iter_mut().zip(target) {
                let mut next = 0;
                for gun in [0, 4, 8] {
                    let (mask, mut level) = (7 << gun, *colour & (7 << gun));
                    // Guns above the target stay: the fade in only adds.
                    if to & mask > level {
                        level += 1 << gun;
                        self.fading_in = true;
                    }
                    next |= level;
                }
                *colour = next;
            }
        }
        if self.fading_out && self.count_down() {
            self.fading_out = false;
            for colour in &mut self.colours {
                let mut next = 0;
                for gun in [0, 4, 8] {
                    let mut level = *colour & (7 << gun);
                    if level != 0 {
                        level -= 1 << gun;
                        self.fading_out = true;
                    }
                    next |= level;
                }
                *colour = next;
            }
        }
    }

    /// `subq.w #1,$6c52; bpl`: true, reloading 2, when the counter runs under.
    fn count_down(&mut self) -> bool {
        self.counter = self.counter.wrapping_sub(1);
        let under = self.counter & 0x8000 != 0;
        if under {
            self.counter = 2;
        }
        under
    }
}

/// One complete picture.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    /// Colour indices `0..16`, row by row: `WIDTH * HEIGHT` of them.
    pub pixels: Vec<u8>,
    /// The colours of each of the `HEIGHT` lines.
    pub palette: [LineColours; HEIGHT],
}

impl Frame {
    /// Colour 0 everywhere, every colour black.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new() -> Self {
        Self {
            pixels: vec![0; WIDTH * HEIGHT],
            palette: [[0; 16]; HEIGHT],
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// Decodes an ST low-resolution screen: per 16 pixels four big-endian
    /// words, one per bit plane, leftmost pixel in bit 15.
    pub fn from_screen(screen: &[u8; SCREEN_BYTES], palette: [LineColours; HEIGHT]) -> Self {
        let mut pixels = Vec::with_capacity(WIDTH * HEIGHT);
        for group in screen.as_chunks::<8>().0 {
            let plane = |p: usize| u16::from_be_bytes([group[2 * p], group[2 * p + 1]]);
            for bit in (0..16).rev() {
                let index = (0..4).fold(0, |v, p| v | (((plane(p) >> bit) & 1) as u8) << p);
                pixels.push(index);
            }
        }
        Self { pixels, palette }
    }

    /// Draws a `width` wide picture of colour indices with its top left
    /// corner at (`x`, `y`), clipped to the screen. An index with
    /// [`SPRITE_OR`] ORs its low bits into the pixel there, as the original's
    /// blitter does where a mask bit and a data bit are both set;
    /// [`SPRITE_TRANSPARENT`] leaves the pixel.
    pub fn blit(&mut self, x: i32, y: i32, width: u16, indices: &[u8]) {
        let width = usize::from(width.max(1));
        for (i, &index) in indices.iter().enumerate() {
            let (column, row) = (x + (i % width) as i32, y + (i / width) as i32);
            if index == SPRITE_TRANSPARENT
                || !(0..WIDTH as i32).contains(&column)
                || !(0..HEIGHT as i32).contains(&row)
            {
                continue;
            }
            let pixel = &mut self.pixels[row as usize * WIDTH + column as usize];
            *pixel = if index & SPRITE_OR != 0 {
                *pixel | (index & 0x0F)
            } else {
                index
            };
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// Fills a rectangle, clipped to the screen.
    pub fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, index: u8) {
        let span = |from: i32, len: i32, limit: usize| {
            from.clamp(0, limit as i32) as usize..(from + len).clamp(0, limit as i32) as usize
        };
        for row in span(y, height, HEIGHT) {
            for column in span(x, width, WIDTH) {
                self.pixels[row * WIDTH + column] = index;
            }
        }
    }

    /// The picture as 8-bit RGBA, `WIDTH * HEIGHT` pixels, for the screen.
    pub fn rgba(&self) -> Vec<u8> {
        self.pixels
            .chunks(WIDTH)
            .zip(&self.palette)
            .flat_map(|(line, colours)| {
                line.iter().flat_map(|&i| {
                    let [r, g, b] = st_color_to_rgb(colours[usize::from(i & 0xf)]);
                    [r, g, b, 255]
                })
            })
            .collect()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// The palette as bytes: 200 lines of 16 big-endian colour words, unused
    /// bits cleared.
    pub fn palette_bytes(&self) -> Vec<u8> {
        self.palette
            .iter()
            .flatten()
            .flat_map(|c| (c & COLOUR_BITS).to_be_bytes())
            .collect()
    }
}

#[cfg_attr(not(test), allow(dead_code))]
/// An inclusive rectangle of pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

#[cfg_attr(not(test), allow(dead_code))]
/// How two frames differ. There is no tolerance: one pixel or one colour of
/// one line is a difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    /// Pixels whose colour index differs.
    pub pixels: usize,
    /// The smallest rectangle holding them; `None` if there are none.
    pub bounds: Option<Bounds>,
    /// Lines whose sixteen colours differ.
    pub palette_lines: usize,
    /// The first of those lines.
    pub first_palette_line: Option<usize>,
}

#[cfg_attr(not(test), allow(dead_code))]
/// `None` if the two frames are the same picture.
pub fn compare(a: &Frame, b: &Frame) -> Option<Difference> {
    assert_eq!(a.pixels.len(), WIDTH * HEIGHT);
    assert_eq!(b.pixels.len(), WIDTH * HEIGHT);
    let mut pixels = 0;
    let mut bounds: Option<Bounds> = None;
    for (at, _) in (a.pixels.iter().zip(&b.pixels))
        .enumerate()
        .filter(|(_, (p, q))| p != q)
    {
        let (x, y) = (at % WIDTH, at / WIDTH);
        pixels += 1;
        let r = bounds.get_or_insert(Bounds {
            left: x,
            top: y,
            right: x,
            bottom: y,
        });
        r.left = r.left.min(x);
        r.right = r.right.max(x);
        r.bottom = y;
    }
    let mut lines = (0..HEIGHT).filter(|&y| {
        let kept = |line: &LineColours| line.map(|c| c & COLOUR_BITS);
        kept(&a.palette[y]) != kept(&b.palette[y])
    });
    let first_palette_line = lines.next();
    let palette_lines = first_palette_line.map_or(0, |_| 1 + lines.count());
    (pixels > 0 || palette_lines > 0).then_some(Difference {
        pixels,
        bounds,
        palette_lines,
        first_palette_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_decodes_plane_by_plane() {
        let mut screen = [0; SCREEN_BYTES];
        // Line 1, second group of 16: plane 0 has the leftmost pixel, plane 2
        // the two outermost.
        let at = 160 + 8;
        screen[at] = 0x80;
        screen[at + 4] = 0x80;
        screen[at + 5] = 0x01;
        let frame = Frame::from_screen(&screen, [[0; 16]; HEIGHT]);
        assert_eq!(frame.pixels.len(), WIDTH * HEIGHT);
        assert_eq!(frame.pixels[WIDTH + 16], 0b0101);
        assert_eq!(frame.pixels[WIDTH + 31], 0b0100);
        assert_eq!(frame.pixels.iter().filter(|&&p| p != 0).count(), 2);
    }

    #[test]
    fn comparison_counts_pixels_and_bounds_them() {
        let a = Frame::new();
        assert_eq!(compare(&a, &a.clone()), None);
        let mut b = a.clone();
        for (x, y) in [(300, 10), (7, 20), (8, 150)] {
            b.pixels[y * WIDTH + x] = 1;
        }
        assert_eq!(
            compare(&a, &b),
            Some(Difference {
                pixels: 3,
                bounds: Some(Bounds {
                    left: 7,
                    top: 10,
                    right: 300,
                    bottom: 150
                }),
                palette_lines: 0,
                first_palette_line: None,
            })
        );
    }

    /// Every call of the original's fade routine in
    /// `tests/fixtures/palette_fade.ndjson`.
    #[test]
    fn the_fade_equals_the_original_s_call_for_call() {
        const FIXTURE: &str = include_str!("../../../tests/fixtures/palette_fade.ndjson");
        let field = |line: &'static str, key: &str| -> Option<&'static str> {
            let at = line.find(&format!("\"{key}\":"))? + key.len() + 3;
            let rest = &line[at..];
            match rest.strip_prefix('"') {
                Some(text) => text.split('"').next(),
                None => rest.split([',', '}']).next(),
            }
        };
        let colours = |text: &str| -> LineColours {
            std::array::from_fn(|i| u16::from_str_radix(&text[4 * i..4 * i + 4], 16).unwrap())
        };
        let (mut fade, mut target) = (Fade::from_black(), [0; 16]);
        let mut calls = 0;
        for line in FIXTURE.lines() {
            let get = |key| field(line, key).expect("field");
            let theirs = Fade {
                colours: colours(get("palette")),
                fading_in: get("fade_in") == "true",
                fading_out: get("fade_out") == "true",
                counter: get("counter").parse().unwrap(),
            };
            if get("call") == "0" {
                (fade, target) = (theirs, colours(get("target")));
                continue;
            }
            fade.vbl(&target);
            assert_eq!(fade, theirs, "{line}");
            calls += 1;
        }
        assert_eq!(calls, 180);
    }

    #[test]
    fn a_line_colours_its_own_indices() {
        let mut frame = Frame::new();
        frame.palette[1][5] = 0x0700;
        frame.fill(-3, 0, 4, 2, 5);
        frame.blit(319, 1, 2, &[5, 5, 0xff, 5]);
        let rgba = frame.rgba();
        assert_eq!(rgba.len(), 4 * WIDTH * HEIGHT);
        assert_eq!(rgba[..4], [0, 0, 0, 255]);
        assert_eq!(rgba[4 * WIDTH..4 * WIDTH + 4], [255, 0, 0, 255]);
        assert_eq!(frame.pixels.iter().filter(|&&i| i == 5).count(), 3);
    }

    #[test]
    fn comparison_sees_a_colour_of_one_line() {
        let a = Frame::new();
        let mut b = a.clone();
        b.palette[40][15] = 0x0200;
        b.palette[199][0] = 0x0001;
        let d = compare(&a, &b).expect("the palettes differ");
        assert_eq!((d.pixels, d.bounds), (0, None));
        assert_eq!((d.palette_lines, d.first_palette_line), (2, Some(40)));
        // A bit the machine does not keep is no difference.
        let mut c = a.clone();
        c.palette[0][0] = 0x0800;
        assert_eq!(compare(&a, &c), None);
    }
}
