//! `disc-app --dump-frame <path> [ticks]`: write one composed frame to a PPM
//! file and leave, without a window or a sound device. The frame is the
//! challenge match's after `ticks` ticks (default 0) with no joystick input, the
//! frame counter starting at 0.

use disc_core::career::GameType;

use crate::MatchState;
use crate::backdrop::Backdrop;
use crate::compose;
use crate::flow::Session;
use crate::frame::{Frame, HEIGHT, WIDTH};
use crate::gfx::{Art, SpriteAtlas};
use crate::menu::Setup;

const FLAG: &str = "--dump-frame";

/// What the command line asked for.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    path: String,
    ticks: u32,
}

/// The match a dumped frame shows: the first character against EAGLE.
const CHALLENGE: Setup = Setup {
    kind: GameType::Challenge,
    seats: [0, 0],
    opponent: 15,
};

impl Request {
    /// `None` if `args` does not ask for a dump.
    pub fn from_args(mut args: impl Iterator<Item = String>) -> Option<Result<Self, String>> {
        args.find(|a| a == FLAG)?;
        let usage = || format!("usage: {FLAG} <file.ppm> [ticks]");
        Some((|| {
            let path = args.next().ok_or_else(usage)?;
            let ticks = match args.next() {
                Some(n) => n.parse().map_err(|_| usage())?,
                None => 0,
            };
            Ok(Self { path, ticks })
        })())
    }

    pub fn write(&self, art: &Art, backdrops: &[Backdrop]) -> Result<(), String> {
        let mut ms = MatchState::new(Session::default(), CHALLENGE)
            .with_gfx(art.tiles.clone())
            .with_sprites(SpriteAtlas::load(art))
            .with_status(art.status.clone());
        for _ in 0..self.ticks {
            ms.step_tick();
        }
        let frame = compose::match_frame(
            &ms.cur,
            &backdrops[usize::from(ms.cur.match_record.opponent) - 1],
            &ms.sprites,
            &ms.gfx,
            &ms.wall_hits,
            None,
            (&ms.status, ms.names),
        );
        std::fs::write(&self.path, ppm(&frame)).map_err(|e| format!("{}: {e}", self.path))
    }
}

/// The frame as a binary PPM.
fn ppm(frame: &Frame) -> Vec<u8> {
    let mut out = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    out.extend(frame.rgba().as_chunks::<4>().0.iter().flat_map(|p| &p[..3]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(args: &[&str]) -> Option<Result<Request, String>> {
        Request::from_args(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn the_flag_takes_a_path_and_a_number_of_ticks() {
        let dump = |ticks| {
            Some(Ok(Request {
                path: "a.ppm".into(),
                ticks,
            }))
        };
        assert_eq!(request(&[]), None);
        assert_eq!(request(&["--dump-frame", "a.ppm"]), dump(0));
        assert_eq!(request(&["--dump-frame", "a.ppm", "90"]), dump(90));
        assert!(request(&["--dump-frame"]).unwrap().is_err());
        assert!(request(&["--dump-frame", "a.ppm", "x"]).unwrap().is_err());
    }

    #[test]
    fn a_ppm_is_its_header_and_three_bytes_a_pixel() {
        let bytes = ppm(&Frame::new());
        assert!(bytes.starts_with(b"P6\n320 200\n255\n"));
        assert_eq!(bytes.len(), 15 + 3 * WIDTH * HEIGHT);
    }
}
