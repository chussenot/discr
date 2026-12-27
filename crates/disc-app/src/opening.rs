//! What plays before the first menu: the publisher's logo (`LORI.NSQ`), then
//! the title animation (`50.NSQ`), as `LAUNCHER.HA` plays them
//! (`$2d9e`-`$2e44`; `docs/disc-notes.md`, "Opening").
//!
//! Nothing shortens the logo. The title goes round until Space or fire, which
//! the original looks at once a frame, after drawing it: a key up again by then
//! is missed.
//!
//! The durations are those the original's frames stay on screen with the video
//! at 50 Hz (`tests/fixtures/screens_opening_flips.ndjson`). They are the time
//! the ST
//! takes to decode them, so two runs can differ by a VBL. Its pause on the
//! last logo frame while it reads `50.NSQ` from the floppy is not kept, except
//! for its end: the music starts there, and the title [`MUSIC_LEAD_VBLS`]
//! later, as in the original.
//!
//! The logo is silent. [`Show::music`] says when the tune plays: from that
//! start until the title is left.

use disc_assets::{DiskImage, nsq};

use crate::frame::{Frame, HEIGHT, LineColours, SCREEN_BYTES};

/// VBLs the first logo frame stays on screen.
const FIRST_LOGO_VBLS: u16 = 10;
/// VBLs every other logo frame stays on screen.
const LOGO_VBLS: u16 = 6;
/// VBLs from the music's start to the first title frame, the last logo frame
/// still up: 115 frames at the launcher's 60 Hz, 1.92 s
/// (`tests/fixtures/music_events.ndjson`, `player_start` to `title`).
const MUSIC_LEAD_VBLS: u16 = 96;
/// VBLs each title frame stays on screen. The first and the last are long:
/// the first is a whole new picture to decode.
const TITLE_VBLS: [u16; 50] = [
    51, 7, 7, 7, 7, 5, 3, 5, 7, 7, 7, 7, 6, 5, 6, 6, 6, 5, 6, 7, //
    6, 6, 6, 7, 7, 6, 5, 6, 7, 8, 8, 7, 7, 6, 6, 7, 8, 7, 7, 7, //
    7, 7, 7, 6, 5, 5, 6, 6, 4, 49,
];
/// The program that plays the animations, and its load address.
const LAUNCHER: &str = "LAUNCHER.HA";
/// Its sixteen colour words for the title, which it never takes from the file
/// (`$2d90`).
const TITLE_COLOURS: u32 = 0x2F32;

/// The two animations, ready to draw.
pub struct Movie {
    logo: Vec<Frame>,
    title: Vec<Frame>,
}

impl Movie {
    pub fn load(image: &DiskImage) -> Result<Self, String> {
        let colours = title_colours(image)?;
        Ok(Self {
            logo: animation(image, "LORI.NSQ", 36, None)?,
            title: animation(image, "50.NSQ", TITLE_VBLS.len(), Some(colours))?,
        })
    }

    /// Frame `n` of `part`.
    pub fn frame(&self, part: Part, n: usize) -> Option<&Frame> {
        match part {
            Part::Logo => self.logo.get(n),
            Part::Title => self.title.get(n),
        }
    }
}

/// The frames of `name`, each in the colours it sets or those before it, or
/// all in `fixed`.
fn animation(
    image: &DiskImage,
    name: &str,
    count: usize,
    fixed: Option<LineColours>,
) -> Result<Vec<Frame>, String> {
    let file = image.file(name).map_err(|e| e.to_string())?;
    let frames = nsq::decode(&file).map_err(|e| format!("{name}: {e}"))?;
    if frames.len() != count {
        return Err(format!("{name}: {} frames, not {count}", frames.len()));
    }
    let mut colours = [0; 16];
    frames
        .into_iter()
        .map(|frame| {
            colours = fixed.or(frame.palette).unwrap_or(colours);
            let screen: &[u8; SCREEN_BYTES] = frame
                .screen
                .as_slice()
                .try_into()
                .map_err(|_| format!("{name}: not a screen"))?;
            Ok(Frame::from_screen(screen, [colours; HEIGHT]))
        })
        .collect()
}

fn title_colours(image: &DiskImage) -> Result<LineColours, String> {
    let program = image.file(LAUNCHER).map_err(|e| e.to_string())?;
    let segments = disc_assets::parse_program(&program).map_err(|e| format!("{LAUNCHER}: {e}"))?;
    let bytes = segments
        .iter()
        .find_map(|s| {
            let at = TITLE_COLOURS.checked_sub(s.address)? as usize;
            s.data?.get(at..at + 32)
        })
        .ok_or_else(|| format!("{LAUNCHER}: no title colours"))?;
    Ok(std::array::from_fn(|i| {
        u16::from_be_bytes([bytes[2 * i], bytes[2 * i + 1]])
    }))
}

/// Which animation is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Logo,
    Title,
}

/// Where the opening has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    part: Part,
    frame: usize,
    /// VBLs the frame has been on screen.
    shown: u16,
}

impl Show {
    pub const fn new() -> Self {
        Self {
            part: Part::Logo,
            frame: 0,
            shown: 0,
        }
    }

    /// The picture on screen.
    pub fn picture<'a>(&self, movie: &'a Movie) -> &'a Frame {
        // `vbl` keeps the number inside the animation.
        movie
            .frame(self.part, self.frame)
            .expect("a frame of the animation")
    }

    /// The last logo frame.
    const LAST_LOGO: usize = 35;

    /// Whether the tune plays: under the last logo frame once its own time is
    /// over, and under the title.
    pub fn music(&self) -> bool {
        match self.part {
            Part::Logo => self.frame == Self::LAST_LOGO && self.shown >= LOGO_VBLS,
            Part::Title => true,
        }
    }

    fn duration(&self) -> u16 {
        match self.part {
            Part::Logo if self.frame == 0 => FIRST_LOGO_VBLS,
            Part::Logo if self.frame == Self::LAST_LOGO => LOGO_VBLS + MUSIC_LEAD_VBLS,
            Part::Logo => LOGO_VBLS,
            Part::Title => TITLE_VBLS[self.frame],
        }
    }

    /// One VBL, with whether Space or fire is held. True when the title has
    /// been left, and the opening is over.
    pub fn vbl(&mut self, movie: &Movie, skip: bool) -> bool {
        self.shown += 1;
        if self.shown < self.duration() {
            return false;
        }
        if self.part == Part::Title && skip {
            return true;
        }
        self.shown = 0;
        self.frame += 1;
        if movie.frame(self.part, self.frame).is_none() {
            self.part = Part::Title;
            self.frame = 0;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::fixtures::{Record, records_of, screen_sha256};

    const SCREENS: &str = include_str!("../../../tests/fixtures/screens_opening.ndjson");
    const FLIPS: &str = include_str!("../../../tests/fixtures/screens_opening_flips.ndjson");

    fn movie() -> Movie {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        Movie::load(&DiskImage::open(path).expect("the tracked disk image")).unwrap()
    }

    fn record<'a>(records: &'a [Record], tag: &str) -> &'a Record {
        records
            .iter()
            .find(|r| r.field("tag") == tag)
            .unwrap_or_else(|| panic!("{tag} was not recorded"))
    }

    /// The durations the original showed `tag` for, over two runs.
    fn measured(tag: &str) -> Vec<u16> {
        let start = format!("{{\"tag\":\"{tag}\",\"vbls\":[");
        let line = FLIPS
            .lines()
            .find_map(|l| l.strip_prefix(&start))
            .unwrap_or_else(|| panic!("{tag} was not timed"));
        line.trim_end_matches("]}")
            .split(',')
            .map(|n| n.parse().unwrap())
            .collect()
    }

    /// The colour words of `frame`'s first line, as the fixture writes them.
    fn colours(frame: &Frame) -> String {
        assert!(frame.palette.iter().all(|l| *l == frame.palette[0]));
        frame.palette[0]
            .iter()
            .map(|w| format!("{w:04x}"))
            .collect()
    }

    /// game-ui / "Nothing pressed": the frames, the pictures and their
    /// durations.
    #[test]
    fn the_logo_and_the_title_play_with_the_original_s_timing() {
        let movie = movie();
        let screens = records_of(SCREENS);
        let mut show = Show::new();
        // The logo, then two turns of the title.
        let tags = (0..36)
            .map(|n| (Part::Logo, n))
            .chain((0..100).map(|n| (Part::Title, n % 50)));
        for (part, n) in tags {
            let name = if part == Part::Logo { "logo" } else { "title" };
            let tag = format!("{name}{n:02}");
            assert_eq!((show.part, show.frame), (part, n));
            // The buffer the original shows, after its flip: each frame goes
            // into both of its screens, so there is no other picture.
            assert_eq!(
                screen_sha256(&show.picture(&movie).pixels),
                record(&screens, &tag).field("screen"),
                "{tag}"
            );
            assert_eq!(
                colours(show.picture(&movie)),
                record(&screens, &tag).field("palette"),
                "{tag}"
            );
            let mut vbls = 0;
            while (show.part, show.frame) == (part, n) {
                assert!(!show.vbl(&movie, false));
                vbls += 1;
            }
            // The last logo frame's time is in the load it covers.
            if tag == "logo35" {
                assert_eq!(vbls, LOGO_VBLS + MUSIC_LEAD_VBLS);
            } else {
                let seen = measured(&tag);
                assert!(seen.contains(&vbls), "{tag}: {vbls}, not {seen:?}");
            }
        }
    }

    /// audio / "Music": silent through the logo, then on from 1.92 s before
    /// the title and as long as the title stays.
    #[test]
    fn the_music_starts_a_lead_before_the_title() {
        let movie = movie();
        let events = include_str!("../../../tests/fixtures/music_events.ndjson");
        let vbl = |name: &str| -> u32 {
            let start = format!("{{\"event\":\"{name}\",\"vbl\":");
            events
                .lines()
                .find_map(|l| l.strip_prefix(&start))
                .unwrap_or_else(|| panic!("{name} was not recorded"))
                .trim_end_matches('}')
                .parse()
                .unwrap()
        };
        // 60 Hz frames there, 50 Hz here.
        let lead = ((vbl("title") - vbl("player_start")) * 50).div_ceil(60);
        assert_eq!(lead, u32::from(MUSIC_LEAD_VBLS));
        assert!(vbl("player_start") > vbl("logo_end"));

        let mut show = Show::new();
        let mut silent = 0;
        while !show.music() {
            assert_eq!(show.part, Part::Logo);
            assert!(!show.vbl(&movie, false));
            silent += 1;
        }
        assert_eq!(silent, FIRST_LOGO_VBLS + 35 * LOGO_VBLS);
        let mut playing = 0;
        while show.part == Part::Logo {
            assert!(show.music());
            assert!(!show.vbl(&movie, false));
            playing += 1;
        }
        assert_eq!(playing, MUSIC_LEAD_VBLS);
        // Round the title, it goes on.
        for _ in 0..2000 {
            assert!(show.music());
            assert!(!show.vbl(&movie, false));
        }
    }

    /// game-ui / "Skipping".
    #[test]
    fn only_the_title_can_be_left() {
        let movie = movie();
        let mut show = Show::new();
        // Held all through the logo, which plays to its end.
        let logo = usize::from(FIRST_LOGO_VBLS)
            + 35 * usize::from(LOGO_VBLS)
            + usize::from(MUSIC_LEAD_VBLS);
        for _ in 0..logo {
            assert!(!show.vbl(&movie, true));
        }
        assert_eq!((show.part, show.frame), (Part::Title, 0));
        // Still held: the title goes as soon as it has shown a frame.
        let left = (1..=TITLE_VBLS[0]).find(|_| show.vbl(&movie, true));
        assert_eq!(left, Some(TITLE_VBLS[0]));

        // A tap the frame's end does not see is missed, as in the original.
        let mut show = Show {
            part: Part::Title,
            frame: 1,
            shown: 0,
        };
        assert!(!show.vbl(&movie, true));
        for _ in 1..TITLE_VBLS[1] {
            assert!(!show.vbl(&movie, false));
        }
        assert_eq!(show.frame, 2);
    }
}
