//! The original's perspective projection: from a world position (x, height,
//! depth) to a point of the 320x200 screen, through the game's own tables.
//!
//! The same instructions stand before every projection: the discs' (`$a668`,
//! whose result `$a6b2` stores) and each player draw hook's (`$12d44`,
//! `$14082`). Per depth, `$7abe` and `$7b5e` name a row of two byte tables,
//! `CONVERTX.DAT` at `$59952` (distance from the screen's middle column, x 80
//! of the world) and `CONVERTY.DAT` at `$5B252` (the screen line, for heights
//! from 60 up). The game fills `$7abe` and `$7b5e` at its start with 80 and 40
//! times the depth (`$11592`); the image on the disk has them empty, so the
//! rows are computed here.
//!
//! Each table gives one byte, which the original moves into the low half of
//! the register that held its index. The high half stays: a height below 60
//! comes out as a negative line. Kept.

use std::rc::Rc;

/// Bytes of a row of the x table per depth (`$7abe`).
const X_ROW: i16 = 80;
/// The same of the y table (`$7b5e`).
const Y_ROW: i16 = 40;
/// `CONVERTX.DAT`.
const X_TABLE: usize = 0x59952;
/// `CONVERTY.DAT`.
const Y_TABLE: usize = 0x5B252;
/// The court's depths, 0 (near wall) to 79 (far wall).
const DEPTHS: i16 = 80;
/// The screen column of the court's middle.
const CENTRE: i16 = 160;
/// The world x that projects to it.
const MIDDLE_X: i16 = 80;
/// The height `$a69a` takes off before it indexes the y table.
const LOWEST: i16 = 60;

/// The projection tables, read from the resident image. Cheap to clone.
/// [`Projection::default`] (nothing projects) is for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct Projection {
    memory: Rc<[u8]>,
}

impl Projection {
    /// Keep the part of `memory`, the image's resident memory, that the
    /// tables lie in.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        // A signed word indexes both tables, so this holds every access.
        let memory = memory
            .get(..Y_TABLE + 0x8000)
            .ok_or("projection: memory is too short for the tables")?;
        Ok(Self {
            memory: memory.into(),
        })
    }

    fn byte(&self, table: usize, index: i16) -> Option<u8> {
        self.memory
            .get(table.checked_add_signed(isize::from(index))?)
            .copied()
    }

    /// The screen point of (`x`, `height`, `depth`). `None` for a depth
    /// outside the court, or with no tables.
    #[must_use]
    pub fn project(&self, x: i16, height: i16, depth: i16) -> Option<(i16, i16)> {
        if !(0..DEPTHS).contains(&depth) {
            return None;
        }
        let row = X_ROW * depth;
        let screen_x = if x < MIDDLE_X {
            let index = row.wrapping_add(MIDDLE_X - 1).wrapping_sub(x);
            let offset = high(x) | i16::from(self.byte(X_TABLE, index)?);
            CENTRE.wrapping_sub(offset)
        } else {
            let past = x.wrapping_sub(MIDDLE_X);
            let index = past.wrapping_add(row);
            let offset = high(past) | i16::from(self.byte(X_TABLE, index)?);
            CENTRE.wrapping_add(offset)
        };
        let above = height.wrapping_sub(LOWEST);
        let index = (Y_ROW * depth).wrapping_add(above);
        let screen_y = high(above) | i16::from(self.byte(Y_TABLE, index)?);
        Some((screen_x, screen_y))
    }
}

/// The half of a register a byte move leaves.
const fn high(word: i16) -> i16 {
    word & !0xFF
}

#[cfg(test)]
pub(crate) mod tests {
    use disc_assets::DiskImage;

    use super::*;
    use crate::frame::fixtures::records_of;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/players.ndjson");

    #[test]
    fn every_recorded_point_projects_as_in_the_original() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        let memory = DiskImage::open(path)
            .expect("the tracked disk image")
            .resident_image()
            .unwrap();
        let projection = Projection::load(&memory).unwrap();
        let mut counts = std::collections::BTreeMap::new();
        for r in records_of(FIXTURE) {
            if r.field("kind") != "proj" {
                continue;
            }
            let n = |key| r.field(key).parse::<i16>().expect("a word");
            assert_eq!(
                projection.project(n("x"), n("y"), n("z")),
                Some((n("sx"), n("sy"))),
                "{} at ({}, {}, {})",
                r.field("of"),
                n("x"),
                n("y"),
                n("z")
            );
            *counts.entry(r.field("of").to_owned()).or_insert(0) += 1;
        }
        assert_eq!(counts.len(), 3, "{counts:?}");
        assert!(counts.values().all(|&n| n > 100), "{counts:?}");
    }

    #[test]
    fn a_depth_off_the_court_has_no_point() {
        let projection = Projection::load(&vec![0; 1 << 20]).unwrap();
        assert_eq!(projection.project(80, 99, 80), None);
        assert_eq!(projection.project(80, 99, -1), None);
        assert_eq!(Projection::default().project(80, 99, 0), None);
    }
}
