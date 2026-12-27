//! The screens outside a match: the credit cards, the menus, the selection
//! grids, the versus screen, the winner's screen and the victory picture,
//! drawn as `PROGRAM.HA` draws them (`$8c10`-`$9626`; `docs/disc-notes.md`, "The front screens, decoded").
//!
//! [`Art`] holds the pictures, [`View`] says what one screen shows and
//! [`Art::draw`] makes the frame. Nothing here decides anything: what is
//! highlighted and what a press does is [`crate::menu`]'s, and the timing
//! (fades, blinking, the pointer, the cards' dissolve) is [`show`]'s.
//!
//! The pictures of the menus are `OPTIONS.DAT`'s, the logo `DISC.DAT`'s and
//! the cards' text `GENERIC.DAT`'s; the victory picture is `VIC.DAT`. Where each goes is in tables of
//! `PROGRAM.HA`, read from the resident image. Every screen is compared with
//! the original's by the hash of its screen memory
//! (`tests/fixtures/screens_*.ndjson`).

pub mod show;
#[cfg(test)]
mod tests;

use disc_assets::DiskImage;
use disc_core::career::{CHARACTERS, Career, GameType, Screen, Step};

use crate::frame::{Frame, HEIGHT, LineColours, SCREEN_BYTES, WIDTH};
use crate::menu::{Menu, Page, Ranked, ranking};

/// Where `OPTIONS.DAT` is loaded (`$680e`).
const OPTIONS_AT: usize = 0x6AE80;
/// Where `GENERIC.DAT` is loaded (list `$67fa`).
const CARDS_AT: usize = 0x6BF40;
/// The portraits' records, twelve bytes each, and the name plates', ten: the
/// fifteen opponents, the strongest first, then the eight player characters.
/// `$9810` puts their addresses in the player records from `$77de`, and
/// `HEADS.DAT` holds the same ones for the characters.
const PORTRAITS: usize = 0x6084;
const PLATES: usize = 0x6198;
/// The frame around a portrait (`$11dec`).
const PORTRAIT_FRAME: usize = 0x627E;
/// The frames around a name: an opponent's and a player character's (`$11e22`).
const NAME_FRAMES: [usize; 2] = [0x6286, 0x628E];
/// Eight thresholds and rank plates, the highest first (`$11e9a`).
const RANKS: usize = 0x11E9A;
/// The pointer's eight animation frames (`$9292`).
const POINTER_FRAMES: usize = 0x9292;
/// The dissolve's masks: eight steps of sixteen words (`$11fa0`).
const DISSOLVE: usize = 0xEE6;
/// The credit cards' records, ten bytes each.
const CARD_RECORDS: usize = 0x5F10;
/// The `WINNER` label's record, a long and the groups and rows less 1
/// (`$11ef2`).
const WINNER: usize = 0x605A;
/// Where each tournament round's label is (`$941c`).
const ROUNDS: usize = 0x941C;

/// Labels and buttons, by the address of their record.
mod label {
    pub const VERSUS: usize = 0x5FA6;
    pub const ONE_PLAYER: usize = 0x5FB0;
    pub const TWO_PLAYERS: usize = 0x5FBA;
    pub const SELECT_YOUR: usize = 0x5FC4;
    pub const SELECT_FIRST: usize = 0x5FCE;
    pub const SELECT_SECOND: usize = 0x5FD8;
    pub const RESET: usize = 0x5FE2;
    pub const CONTINUE: usize = 0x5FEC;
    pub const TRAINING: usize = 0x5FF6;
    pub const CHALLENGE: usize = 0x6000;
    pub const TOURNAMENT: usize = 0x600A;
    pub const CHAMPIONSHIP: usize = 0x6014;
    pub const SELECT_OPPONENT: usize = 0x601E;
    pub const ADVANTAGE: usize = 0x6050;
}

/// The line of every screen's buttons and titles.
const BUTTON_Y: usize = 0xB4;
/// The pointer's place on a row of two and of four (`$90bc`, `$9162`,
/// `$91d8`).
const TWO_POINTS: [usize; 2] = [0x91, 0xDF];
const FOUR_POINTS: [usize; 4] = [0x43, 0x91, 0xDF, 0x12D];
const POINTER_Y: usize = 0xB9;

/// Someone who has a portrait and a name plate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Face {
    pub who: Ranked,
    /// The points their rank plate shows.
    pub points: u16,
}

/// Cards in the credits.
pub const CARDS: usize = 7;
/// Steps of a card's dissolve.
pub const DISSOLVE_STEPS: u8 = 8;

/// What one screen shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// The logo and, after `step` steps of its dissolve (from 0), a card.
    Credits { card: usize, step: Option<u8> },
    /// One player or two (`$904a`).
    PlayerCount { cursor: usize, pointer: usize },
    /// The eight characters (`$8f10`, `$8dd0`).
    Characters {
        seat: usize,
        two: bool,
        selected: u8,
        lit: bool,
        points: [u16; CHARACTERS],
    },
    /// Keep the points or reset them (`$90c6`).
    KeepRating {
        face: Face,
        cursor: usize,
        pointer: usize,
    },
    /// The game types under the ranked list (`$916c`).
    GameTypes {
        character: u8,
        points: u16,
        cursor: usize,
        pointer: usize,
    },
    /// The opponent of a challenge (`$8cdc`).
    Opponents {
        character: u8,
        points: u16,
        selected: usize,
        lit: bool,
    },
    /// Who won the game (`$942c`): the portrait, name and rank, and the game
    /// type played.
    Winner { face: Face, kind: GameType },
    /// The fifteenth championship match won (`$95ac`).
    Victory,
    /// Before a match (`$92b6`): the two sides, left first.
    Versus {
        players: [Face; 2],
        kind: GameType,
        /// The tournament's match, from 1.
        round: u16,
        /// The side ahead in a series.
        advantage: Option<usize>,
    },
}

/// What `menu` shows: its page and what is highlighted. The blinking and the
/// pointer are [`show::Show`]'s.
#[must_use]
pub fn menu_view(menu: &Menu, career: &Career) -> View {
    let cursor = menu.cursor();
    let face = |character: u8| {
        let who = Ranked::Player(character);
        Face {
            who,
            points: who.rating(career),
        }
    };
    let first = face(menu.character(0)).points;
    match menu.page() {
        Page::Credits => View::Credits {
            card: 0,
            step: None,
        },
        Page::PlayerCount => View::PlayerCount { cursor, pointer: 0 },
        Page::Character { seat } => View::Characters {
            seat,
            two: menu.two(),
            selected: cursor as u8,
            lit: true,
            points: career.ratings,
        },
        Page::KeepRating { seat } => View::KeepRating {
            face: face(menu.character(seat)),
            cursor,
            pointer: 0,
        },
        Page::GameType => View::GameTypes {
            character: menu.character(0),
            points: first,
            cursor,
            pointer: 0,
        },
        Page::Opponent => View::Opponents {
            character: menu.character(0),
            points: first,
            selected: cursor,
            lit: true,
        },
    }
}

/// The versus screen before a match of the game in `career` against
/// `opponent` (`$6c60`). `None` for training, which has none (`$92b6`).
#[must_use]
pub fn versus_view(career: &Career, opponent: u8) -> Option<View> {
    let game = career.game?;
    if game.kind == GameType::Training {
        return None;
    }
    let face = |who: Ranked| Face {
        who,
        points: who.rating(career),
    };
    // A series keeps who is on which side in `seats`, and the wins by who
    // started where (`$6c98`, `$6c9a`).
    let other = if game.kind == GameType::TwoPlayers {
        Ranked::Player(game.seats[1])
    } else {
        Ranked::Opponent(opponent)
    };
    let advantage = match game.wins[1].cmp(&game.wins[0]) {
        _ if game.kind != GameType::TwoPlayers => None,
        std::cmp::Ordering::Greater => Some(0),
        std::cmp::Ordering::Less => Some(1),
        std::cmp::Ordering::Equal => None,
    };
    Some(View::Versus {
        players: [face(Ranked::Player(game.seats[0])), face(other)],
        kind: game.kind,
        round: game.match_number,
        advantage,
    })
}

/// What follows a finished game of `kind`, from the `step` that ended it
/// (`$11782`): the winner's screen, the victory picture, or nothing while the
/// game goes on and after training or an abandoned one player match.
/// `players` are the two who may be named, player 1's side first; in a two
/// player series who started on each side (`$11a10`: an abandoned level series
/// names the second, **ST bug**). `career` is as the step left it.
#[must_use]
pub fn result_view(
    career: &Career,
    kind: GameType,
    step: &Step,
    players: [Ranked; 2],
) -> Option<View> {
    Some(match step.screen? {
        Screen::Victory => View::Victory,
        Screen::AfterGame => {
            let who = players[usize::from(!step.won)];
            let points = who.rating(career);
            View::Winner {
                face: Face { who, points },
                kind,
            }
        }
    })
}

/// The pictures of the front screens.
pub struct Art {
    /// ST memory: the program's segments and `OPTIONS.DAT`.
    memory: Vec<u8>,
    /// `DECOR00.DAT`'s picture, the backdrop of every front screen.
    backdrop: Vec<u8>,
    /// Its sixteen colours.
    pub colours: LineColours,
    /// `DISC.DAT`: the title logo.
    logo: Vec<u8>,
    /// `GENERIC.DAT`: the cards' text.
    cards: Vec<u8>,
    /// `VIC.DAT`: the victory picture with its colours.
    victory: Frame,
}

fn be16(data: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([data[at], data[at + 1]]))
}

fn be32(data: &[u8], at: usize) -> usize {
    be16(data, at) << 16 | be16(data, at + 2)
}

/// A `.DAT` picture: sixteen colour words and a screen.
fn picture(name: &str, data: &[u8]) -> Result<Frame, String> {
    let (words, screen) = data
        .split_at_checked(32)
        .ok_or_else(|| format!("{name}: too short"))?;
    let screen: &[u8; SCREEN_BYTES] = screen
        .try_into()
        .map_err(|_| format!("{name}: not a screen"))?;
    let colours = std::array::from_fn(|i| be16(words, 2 * i) as u16);
    Ok(Frame::from_screen(screen, [colours; HEIGHT]))
}

/// How a picture's words cover what is under them.
#[derive(Clone, Copy)]
enum Cover {
    /// Every pixel (`$11ac6`).
    All,
    /// Where the colour is not 0 (`$11a40`).
    Ink,
    /// Every pixel but those of the last 16 columns outside this mask, which
    /// are ORed (`$11b46`).
    Edge(usize),
    /// A fifth word a group says which pixels are kept (`$11bce`).
    Masked,
}

/// A picture of 16 pixel groups.
struct Strip<'a> {
    data: &'a [u8],
    groups: usize,
    rows: usize,
    cover: Cover,
}

impl Strip<'_> {
    fn draw(&self, frame: &mut Frame, x: usize, y: usize) {
        let words = if matches!(self.cover, Cover::Masked) {
            5
        } else {
            4
        };
        for row in 0..self.rows {
            for group in 0..self.groups {
                let at = 2 * words * (row * self.groups + group);
                let plane = |p: usize| be16(self.data, at + 2 * p);
                for bit in 0..16 {
                    let shift = 15 - bit;
                    let colour = (0..4).fold(0, |v, p| v | ((plane(p) >> shift) & 1) << p) as u8;
                    let (px, py) = (x + 16 * group + bit, y + row);
                    if px >= WIDTH || py >= HEIGHT {
                        continue;
                    }
                    let pixel = &mut frame.pixels[py * WIDTH + px];
                    *pixel = match self.cover {
                        Cover::All => colour,
                        Cover::Ink if colour == 0 => *pixel,
                        Cover::Ink => colour,
                        Cover::Edge(mask) if group + 1 == self.groups && mask >> shift & 1 == 0 => {
                            *pixel | colour
                        }
                        Cover::Edge(_) => colour,
                        Cover::Masked if plane(4) >> shift & 1 != 0 => *pixel | colour,
                        Cover::Masked => colour,
                    };
                }
            }
        }
    }
}

impl Art {
    pub fn load(image: &DiskImage) -> Result<Self, String> {
        let file = |name: &str| image.file(name).map_err(|e| e.to_string());
        let mut memory = image.resident_image().map_err(|e| e.to_string())?;
        let options = file("OPTIONS.DAT")?;
        memory
            .get_mut(OPTIONS_AT..OPTIONS_AT + options.len())
            .ok_or("OPTIONS.DAT does not fit in memory")?
            .copy_from_slice(&options);
        let backdrop = picture("DECOR00.DAT", &file("DECOR00.DAT")?)?;
        let victory = picture("VIC.DAT", &file("VIC.DAT")?)?;
        let logo = file("DISC.DAT")?;
        let cards = file("GENERIC.DAT")?;
        if logo.len() < 67 * 64 {
            return Err("DISC.DAT: too short".into());
        }
        let art = Self {
            memory,
            backdrop: backdrop.pixels,
            colours: backdrop.palette[0],
            logo,
            cards,
            victory,
        };
        art.check()?;
        Ok(art)
    }

    /// That every card lies inside its file, so that drawing cannot fail.
    fn check(&self) -> Result<(), String> {
        for card in 0..CARDS {
            let (start, _, _, groups, rows) = self.card(card);
            if start.is_none_or(|s| s + 2 * groups * rows > self.cards.len()) {
                return Err(format!("GENERIC.DAT: card {card} is outside the file"));
            }
        }
        Ok(())
    }

    /// Card `n`: its text's place in the file, and its left, top, groups and
    /// rows on the screen.
    fn card(&self, n: usize) -> (Option<usize>, usize, usize, usize, usize) {
        let at = CARD_RECORDS + 10 * n;
        let offset = be16(&self.memory, at + 4);
        (
            be32(&self.memory, at).checked_sub(CARDS_AT),
            offset % 160 * 2,
            offset / 160,
            be16(&self.memory, at + 6) + 1,
            be16(&self.memory, at + 8) + 1,
        )
    }

    fn strip(&self, data: usize, groups: usize, rows: usize, cover: Cover) -> Strip<'_> {
        Strip {
            data: &self.memory[data..],
            groups,
            rows,
            cover,
        }
    }

    /// The picture a record points at: a long, the groups a row less 1 and the
    /// rows less 1.
    fn record(&self, at: usize, cover: Cover) -> Strip<'_> {
        let m = &self.memory;
        self.strip(be32(m, at), be16(m, at + 4) + 1, be16(m, at + 6) + 1, cover)
    }

    /// A label or button (`$11f06`): a ten byte record.
    fn label(&self, frame: &mut Frame, at: usize, x: usize, y: usize) {
        self.record(at, Cover::Edge(be16(&self.memory, at + 8)))
            .draw(frame, x, y);
    }

    /// Where `who`'s portrait and name plate records are.
    fn person(who: Ranked) -> [usize; 2] {
        let i = match who {
            Ranked::Player(c) => 15 + usize::from(c),
            Ranked::Opponent(n) => 15 - usize::from(n),
        };
        [PORTRAITS + 12 * i, PLATES + 10 * i]
    }

    /// The portrait in its frame (`$11dec`).
    fn portrait(&self, frame: &mut Frame, who: Ranked, x: usize, y: usize) {
        self.record(PORTRAIT_FRAME, Cover::Ink).draw(frame, x, y);
        let [entry, _] = Self::person(who);
        self.record(entry, Cover::All).draw(frame, x + 1, y + 1);
    }

    /// The portrait, lit (`$11d78`): a one plane picture whose pixels turn
    /// colour 11 on an opponent and colour 3 on a player character.
    fn light(&self, frame: &mut Frame, who: Ranked, x: usize, y: usize) {
        let m = &self.memory;
        let [entry, _] = Self::person(who);
        let (groups, rows) = (be16(m, entry + 4) + 1, be16(m, entry + 6) + 1);
        let mask = be32(m, entry + 8);
        let colour = match who {
            Ranked::Player(_) => 3,
            Ranked::Opponent(_) => 11,
        };
        for row in 0..rows {
            for bit in 0..16 * groups {
                let word = be16(m, mask + 2 * (row * groups + bit / 16));
                if word >> (15 - bit % 16) & 1 != 0 {
                    frame.pixels[(y + 1 + row) * WIDTH + x + 1 + bit] = colour;
                }
            }
        }
    }

    /// The name plate in its frame (`$11e22`).
    fn name(&self, frame: &mut Frame, who: Ranked, x: usize, y: usize) {
        let kind = usize::from(matches!(who, Ranked::Player(_)));
        self.record(NAME_FRAMES[kind], Cover::Ink).draw(frame, x, y);
        let [_, entry] = Self::person(who);
        self.label(frame, entry, x + 1, y + 1);
    }

    /// The rank plate for `points` (`$11e68`).
    fn rank(&self, frame: &mut Frame, points: u16, x: usize, y: usize) {
        let m = &self.memory;
        let entry = (0..8)
            .map(|i| RANKS + 6 * i)
            .find(|&at| usize::from(points) >= be16(m, at))
            .unwrap_or(RANKS + 6 * 7);
        self.label(frame, be32(m, entry + 2), x, y);
    }

    /// Portrait, name plate and rank plate, as the screens with one or two
    /// large faces place them (`$90de`, `$932e`).
    fn large(&self, frame: &mut Frame, face: Face, x: usize) {
        self.portrait(frame, face.who, x, 0x29);
        self.name(frame, face.who, x, 0x52);
        self.rank(frame, face.points, x - 10, 0x1B);
    }

    /// The pointer's frame `n` (`$11db2`).
    fn pointer(&self, frame: &mut Frame, n: usize, x: usize) {
        let entry = be32(&self.memory, POINTER_FRAMES + 4 * (n % 8));
        self.record(entry, Cover::Masked).draw(frame, x, POINTER_Y);
    }

    /// The ranked list, two rows of eight (`$8d32`).
    fn list(&self, frame: &mut Frame, character: u8, points: u16) -> [(Ranked, usize, usize); 16] {
        let list = ranking(character, points);
        std::array::from_fn(|i| {
            let (x, y) = (6 + 0x27 * (i % 8), 5 + 0x3A * (i / 8));
            self.portrait(frame, list[i], x, y);
            self.name(frame, list[i], x, y + 0x29);
            (list[i], x, y)
        })
    }

    /// The backdrop alone.
    fn backdrop(&self) -> Frame {
        Frame {
            pixels: self.backdrop.clone(),
            palette: [self.colours; HEIGHT],
        }
    }

    /// The logo on the backdrop, and card `n`'s text as far as `step` steps of
    /// the dissolve have brought it (`$11f1a`, `$11fa0`).
    fn credits(&self, frame: &mut Frame, card: usize, step: Option<u8>) {
        // 67 rows of 8 groups from x 96, line 23; colour 0 is clear.
        Strip {
            data: &self.logo,
            groups: 8,
            rows: 67,
            cover: Cover::Ink,
        }
        .draw(frame, 96, 23);
        let Some(step) = step else { return };
        let (start, x, y, groups, rows) = self.card(card % CARDS);
        let text = start.expect("checked on load");
        // Each step draws into the buffer not shown, so a step adds to the one
        // two before it; the last step's mask is all ones.
        for k in (step % 2..=step).step_by(2) {
            for row in 0..rows {
                let mask = be16(
                    &self.memory,
                    DISSOLVE + 2 * (16 * usize::from(k) + row % 16),
                );
                for group in 0..groups {
                    let word = be16(&self.cards, text + 2 * (row * groups + group)) & mask;
                    for bit in 0..16 {
                        if word >> (15 - bit) & 1 != 0 {
                            frame.pixels[(y + row) * WIDTH + x + 16 * group + bit] = 1;
                        }
                    }
                }
            }
        }
    }

    /// The screen `view` shows, in the backdrop's colours.
    #[must_use]
    pub fn draw(&self, view: &View) -> Frame {
        let mut frame = self.backdrop();
        let f = &mut frame;
        match *view {
            View::Credits { card, step } => self.credits(f, card, step),
            View::Victory => return self.victory.clone(),
            View::Winner { face, kind } => {
                self.large(f, face, 0x90);
                self.record(WINNER, Cover::Ink).draw(f, 0x86, 0x60);
                let mode = match kind {
                    GameType::Tournament => label::TOURNAMENT,
                    GameType::Championship => label::CHAMPIONSHIP,
                    _ => label::CHALLENGE,
                };
                self.label(f, mode, 0x7C, BUTTON_Y);
            }
            View::PlayerCount { cursor, pointer } => {
                self.label(f, label::ONE_PLAYER, 0x54, BUTTON_Y);
                self.label(f, label::TWO_PLAYERS, 0xA2, BUTTON_Y);
                self.pointer(f, pointer, TWO_POINTS[cursor]);
            }
            View::Characters {
                seat,
                two,
                selected,
                lit,
                points,
            } => {
                for (c, &its) in points.iter().enumerate() {
                    let (x, y) = (0x36 + 0x3B * (c % 4), 0x13 + 0x47 * (c / 4));
                    let who = Ranked::Player(c as u8);
                    self.portrait(f, who, x, y);
                    self.name(f, who, x, y + 0x29);
                    self.rank(f, its, x - 10, y - 14);
                    if lit && usize::from(selected) == c {
                        self.light(f, who, x, y);
                    }
                }
                let title = match (two, seat) {
                    (false, _) => label::SELECT_YOUR,
                    (true, 0) => label::SELECT_FIRST,
                    (true, _) => label::SELECT_SECOND,
                };
                self.label(f, title, 0x54, BUTTON_Y);
            }
            View::KeepRating {
                face,
                cursor,
                pointer,
            } => {
                self.large(f, face, 0x90);
                self.label(f, label::CONTINUE, 0x54, BUTTON_Y);
                self.label(f, label::RESET, 0xA2, BUTTON_Y);
                self.pointer(f, pointer, TWO_POINTS[cursor]);
            }
            View::GameTypes {
                character,
                points,
                cursor,
                pointer,
            } => {
                self.list(f, character, points);
                for (at, x) in [
                    label::TRAINING,
                    label::CHALLENGE,
                    label::TOURNAMENT,
                    label::CHAMPIONSHIP,
                ]
                .into_iter()
                .zip([6, 0x54, 0xA2, 0xF0])
                {
                    self.label(f, at, x, BUTTON_Y);
                }
                self.pointer(f, pointer, FOUR_POINTS[cursor]);
            }
            View::Opponents {
                character,
                points,
                selected,
                lit,
            } => {
                let list = self.list(f, character, points);
                self.label(f, label::SELECT_OPPONENT, 0x54, BUTTON_Y);
                if lit {
                    let (who, x, y) = list[selected];
                    self.light(f, who, x, y);
                }
            }
            View::Versus {
                players,
                kind,
                round,
                advantage,
            } => {
                self.large(f, players[0], 0x64);
                self.large(f, players[1], 0xBA);
                self.record(label::VERSUS, Cover::Ink).draw(f, 0x8A, 0x38);
                if let Some(side) = advantage {
                    self.label(f, label::ADVANTAGE, [0x5A, 0xB0][side], 0x64);
                }
                let mode = match kind {
                    GameType::Tournament => {
                        let at = ROUNDS + 4 * usize::from(round.clamp(1, 4) - 1);
                        self.label(f, be32(&self.memory, at), 0x7C, 7);
                        label::TOURNAMENT
                    }
                    GameType::Championship => label::CHAMPIONSHIP,
                    _ => label::CHALLENGE,
                };
                self.label(f, mode, 0x7C, BUTTON_Y);
            }
        }
        frame
    }
}
