//! `disc-app --dump-frame <path> [ticks]`: write one composed frame to a PPM
//! file and leave, without a window or a sound device. The frame is the
//! challenge match's after `ticks` ticks (default 0) with no joystick input, the
//! frame counter starting at 0.
//!
//! `disc-app --dump-frame <path> logo|title <frame>` writes a frame of the
//! opening instead, counted from 0; `card <n> [step]` credit card `n` after
//! `step` steps of its dissolve (default: the last); and `screen <name>` one of
//! the menu screens: `players`, `character`, `second`, `rating`, `modes`,
//! `opponent`, `versus`, `final`, `series`, `winner` (a challenge's),
//! `champion` (a championship's loser's screen) or `victory`.

use disc_core::career::{Career, GameType};

use crate::MatchState;
use crate::backdrop::Backdrop;
use crate::compose;
use crate::flow::Session;
use crate::frame::{Frame, HEIGHT, WIDTH};
use crate::front::{self, Face, View};
use crate::gfx::{Art, SpriteAtlas};
use crate::menu::{Ranked, Setup};
use crate::opening::{Movie, Part};

const FLAG: &str = "--dump-frame";

/// What the command line asked for.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    path: String,
    what: What,
}

/// The picture to write.
#[derive(Debug, PartialEq, Eq)]
enum What {
    /// The challenge match after this many ticks.
    Match(u32),
    /// A frame of the opening.
    Opening(Part, usize),
    /// A screen outside a match.
    Front(View),
}

/// The screens `screen <name>` dumps, as a new player sees them.
fn screen(name: &str) -> Option<View> {
    let career = Career::default();
    let (points, character) = (0, 0);
    let face = |who| Face { who, points: 0 };
    let versus = |kind, round, advantage| View::Versus {
        players: [face(Ranked::Player(0)), face(Ranked::Opponent(15))],
        kind,
        round,
        advantage,
    };
    let characters = |seat, two| View::Characters {
        seat,
        two,
        selected: seat as u8,
        lit: true,
        points: career.ratings,
    };
    Some(match name {
        "players" => View::PlayerCount {
            cursor: 0,
            pointer: 0,
        },
        "character" => characters(0, false),
        "second" => characters(1, true),
        "rating" => View::KeepRating {
            face: Face {
                who: Ranked::Player(0),
                points: 512,
            },
            cursor: 0,
            pointer: 0,
        },
        "modes" => View::GameTypes {
            character,
            points,
            cursor: 1,
            pointer: 0,
        },
        "opponent" => View::Opponents {
            character,
            points,
            selected: 0,
            lit: true,
        },
        "versus" => versus(GameType::Challenge, 1, None),
        "final" => versus(GameType::Tournament, 4, None),
        "series" => versus(GameType::TwoPlayers, 1, Some(1)),
        "winner" => View::Winner {
            face: Face {
                who: Ranked::Player(0),
                points: 512,
            },
            kind: GameType::Challenge,
        },
        "champion" => View::Winner {
            face: face(Ranked::Opponent(15)),
            kind: GameType::Championship,
        },
        "victory" => View::Victory,
        _ => return None,
    })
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
        let usage = || {
            format!(
                "usage: {FLAG} <file.ppm> \
                 [ticks | logo <frame> | title <frame> | card <n> [step] | screen <name>]"
            )
        };
        Some((|| {
            let path = args.next().ok_or_else(usage)?;
            let what = match args.next().as_deref() {
                None => What::Match(0),
                Some(part @ ("logo" | "title")) => {
                    let part = if part == "logo" {
                        Part::Logo
                    } else {
                        Part::Title
                    };
                    let n = args.next().and_then(|n| n.parse().ok());
                    What::Opening(part, n.ok_or_else(usage)?)
                }
                Some("card") => {
                    let card: usize = args.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?;
                    let step = match args.next() {
                        Some(n) => n.parse().map_err(|_| usage())?,
                        None => front::DISSOLVE_STEPS - 1,
                    };
                    if card >= front::CARDS || step >= front::DISSOLVE_STEPS {
                        return Err(usage());
                    }
                    What::Front(View::Credits {
                        card,
                        step: Some(step),
                    })
                }
                Some("screen") => {
                    What::Front(args.next().as_deref().and_then(screen).ok_or_else(usage)?)
                }
                Some(ticks) => What::Match(ticks.parse().map_err(|_| usage())?),
            };
            Ok(Self { path, what })
        })())
    }

    pub fn write(
        &self,
        art: &Art,
        backdrops: &[Backdrop],
        movie: &Movie,
        front: &front::Art,
    ) -> Result<(), String> {
        let frame = match self.what {
            What::Match(ticks) => match_after(ticks, art, backdrops),
            What::Opening(part, n) => movie
                .frame(part, n)
                .ok_or_else(|| format!("the opening has no frame {n} there"))?
                .clone(),
            What::Front(view) => front.draw(&view),
        };
        std::fs::write(&self.path, ppm(&frame)).map_err(|e| format!("{}: {e}", self.path))
    }
}

/// The challenge match's picture after `ticks` ticks.
fn match_after(ticks: u32, art: &Art, backdrops: &[Backdrop]) -> Frame {
    let mut ms = MatchState::new(Session::default(), CHALLENGE)
        .with_gfx(art.tiles.clone())
        .with_sprites(SpriteAtlas::load(art))
        .with_status(art.status.clone());
    for _ in 0..ticks {
        ms.step_tick();
    }
    compose::match_frame(
        &ms.cur,
        &backdrops[usize::from(ms.cur.match_record.opponent) - 1],
        &ms.sprites,
        &ms.gfx,
        (&ms.status, ms.names),
    )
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
        let dumped = |what| {
            Some(Ok(Request {
                path: "a.ppm".into(),
                what,
            }))
        };
        let dump = |ticks| dumped(What::Match(ticks));
        assert_eq!(request(&[]), None);
        assert_eq!(request(&["--dump-frame", "a.ppm"]), dump(0));
        assert_eq!(request(&["--dump-frame", "a.ppm", "90"]), dump(90));
        assert!(request(&["--dump-frame"]).unwrap().is_err());
        assert!(request(&["--dump-frame", "a.ppm", "x"]).unwrap().is_err());
        assert_eq!(
            request(&["--dump-frame", "a.ppm", "title", "7"]),
            dumped(What::Opening(Part::Title, 7))
        );
        assert!(
            request(&["--dump-frame", "a.ppm", "logo"])
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn a_ppm_is_its_header_and_three_bytes_a_pixel() {
        let bytes = ppm(&Frame::new());
        assert!(bytes.starts_with(b"P6\n320 200\n255\n"));
        assert_eq!(bytes.len(), 15 + 3 * WIDTH * HEIGHT);
    }
}
