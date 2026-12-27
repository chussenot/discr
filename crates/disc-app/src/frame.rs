//! The picture as the original has it: 320x200 colour indices and the sixteen
//! colours of each line. No GPU and no window, so a frame drawn here can be
//! compared in a test with the original's own.
//!
//! The reference is the original's screen buffer at `$9700`, just before the
//! buffer swap, and the colours its two interrupt handlers give each line
//! (`scripts/capture_frames.py`, `tests/fixtures/frames.provenance.md`).

#[cfg(test)]
pub mod fixtures;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;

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
    pub fn new() -> Self {
        Self {
            pixels: vec![0; WIDTH * HEIGHT],
            palette: [[0; 16]; HEIGHT],
        }
    }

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

/// An inclusive rectangle of pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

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
