//! What the player chooses before a match: player count, character, what to do
//! with a character's rating, game type and, in a challenge, the opponent
//! (game-modes; the original's menus, `$8c10`-`$92b4`).
//!
//! Selection only: nothing here draws, and input comes as the two joystick
//! bytes of [`Controllers`], whatever device feeds them, so
//! the drawing ([`crate::front`]) is separate from it.
//!
//! A menu takes one bit of the byte each VBL and clears it (`bclr`,
//! `$8e12`-`$8e32`, `$922c`-`$923c`), so a held direction or button is one
//! step until the controller reports again (`menu_reports.ndjson`).
//!
//! What each rule rests on. "Recorded" is what the `screens_*.ndjson`
//! fixtures (Hatari) hold and the tests below read; a cursor position is read
//! there as the hash of the picture that shows it.
//!
//! * A row of buttons (`$91ea`) stops at its ends (recorded on the player count
//!   and the game types) and ignores up and down (recorded on the player count;
//!   the other rows: the input recording `menu_reports.ndjson`).
//! * Escape leaves the game type row (recorded), through the credits
//!   (recorded). A grid of characters ignores it (recorded for the first
//!   player).
//! * The character grid wraps to the left from the first face, moves down from
//!   the first face and not past either row (recorded).
//! * The second player's grid opens on the second face and steps right and back
//!   (recorded); it wraps to the right from the last face past the first
//!   player's (recorded: the character `menu_reports_port0.ndjson` ends on).
//! * The second player's grid and rating question are worked by joystick 2
//!   alone, one bit a report as the first player's pages
//!   (`menu_reports_port0.ndjson`).
//! * The opponent grid wraps to the right past the player (recorded).
//! * A rated character is asked about: CONTINUE, RESET (recorded).
//! * After a game one player is back at the game types with TRAINING
//!   highlighted (recorded); after two players the credits and the player count
//!   (recorded). The credits are left with fire on either joystick or a key
//!   (recorded: joystick 1, joystick 2, one key).
//!
//! Resting on code reading only:
//!
//! * Escape is ignored by the player count, the rating question, the second
//!   player's grid and the opponent grid.
//! * On a grid: wrapping to the right from the last face where all can be
//!   chosen, to the left past one that cannot, and up or down refused onto such
//!   a face (the first player's character or the player's own place in the
//!   ranked list).
//! * The opponent grid's wrap to the left, its rows and its row length.
//! * The player stands before the first opponent not rated above them (`$8d60`):
//!   the recorded pictures show it, but no fixture holds the list as names.
//! * Which bit each menu loop takes first, and that a result screen tests fire
//!   alone (`menu_reports.ndjson` measures one bit a VBL).

use disc_core::career::{
    CHARACTERS, Career, GameType, OPPONENTS, character_name, opponent_name, opponent_rating,
};
use disc_core::{DirBits, Input};

use crate::controls::Controllers;

/// One press on a joystick, or the Escape key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    Fire,
    Escape,
}

/// The bits a grid of faces tests, in its order (`$8e12`-`$8e32`).
const GRID_BITS: [Button; 5] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::Fire,
];
/// A row of buttons leaves up and down alone (`$922c`-`$923c`).
const ROW_BITS: [Button; 3] = [Button::Left, Button::Right, Button::Fire];

impl Button {
    /// This button as the one bit of a joystick byte; Escape has none.
    #[must_use]
    pub const fn bit(self) -> Input {
        let dir = match self {
            Button::Up => DirBits::UP,
            Button::Down => DirBits::DOWN,
            Button::Left => DirBits::LEFT,
            Button::Right => DirBits::RIGHT,
            Button::Fire | Button::Escape => DirBits::NONE,
        };
        Input {
            dir,
            fire_held: matches!(self, Button::Fire),
        }
    }

    /// Whether `byte` has this button's bit set.
    fn is_set(self, byte: Input) -> bool {
        let bit = self.bit();
        self != Button::Escape && byte.dir.has(bit.dir) && (byte.fire_held || !bit.fire_held)
    }
}

/// The one player game types, in the original's order (`$916c`, recorded).
pub const GAME_TYPES: [GameType; 4] = [
    GameType::Training,
    GameType::Challenge,
    GameType::Tournament,
    GameType::Championship,
];

/// Characters in one row of the grid (`$8fc2`).
const CHARACTER_COLUMNS: usize = 4;
/// Entries in one row of the ranked list (`$8d02`).
const RANK_COLUMNS: usize = 8;

/// Which menu is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// The credit cards: at the start, after two players and after Escape on the
    /// game types (`$9528`). Fire or a key leaves them.
    Credits,
    /// One player or two (`$904a`).
    PlayerCount,
    /// The character for `seat` 0 or 1 (`$8f8c`).
    Character { seat: usize },
    /// Keep the rating of the character just taken, or reset it (`$90c6`).
    KeepRating { seat: usize },
    /// The game type (`$916c`).
    GameType,
    /// The opponent of a challenge, from the ranked list (`$8cdc`).
    Opponent,
}

/// What the menus end with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setup {
    pub kind: GameType,
    /// The characters; the second is used by two players only.
    pub seats: [u8; 2],
    /// The chosen opponent, in a challenge.
    pub opponent: u8,
}

/// An entry of the ranked list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ranked {
    /// The player's own character. It cannot be chosen.
    Player(u8),
    /// A roster opponent, 1..=15.
    Opponent(u8),
}

impl Ranked {
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Ranked::Player(c) => character_name(usize::from(c)).unwrap_or("?"),
            Ranked::Opponent(n) => opponent_name(n).unwrap_or("?"),
        }
    }

    #[must_use]
    pub fn rating(self, career: &Career) -> u16 {
        match self {
            Ranked::Player(c) => career.ratings.get(usize::from(c)).copied().unwrap_or(0),
            Ranked::Opponent(n) => opponent_rating(n).unwrap_or(0),
        }
    }
}

/// The fifteen opponents and the player, strongest first. The player comes
/// before the first opponent not rated above them (`$8d32`; recorded at 0 and
/// at 128, where MACDO stands before NUT).
#[must_use]
pub fn ranking(character: u8, rating: u16) -> Vec<Ranked> {
    let mut list: Vec<Ranked> = (1..=OPPONENTS).rev().map(Ranked::Opponent).collect();
    let at = list
        .iter()
        .position(
            |&e| matches!(e, Ranked::Opponent(n) if opponent_rating(n).unwrap_or(0) <= rating),
        )
        .unwrap_or(list.len());
    list.insert(at, Ranked::Player(character));
    list
}

/// The menus, between two games.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Menu {
    page: Page,
    /// The highlighted entry of the page.
    cursor: usize,
    /// `$6d18` and `$6d96`, as far as chosen.
    seats: [u8; 2],
    /// `$6c96`.
    two: bool,
    /// Whether the front end can play a two player match.
    two_available: bool,
    /// Where the player stands in the list on the opponent page.
    rank: usize,
}

impl Menu {
    /// The first menu. Without `two_available` the two player entry can be
    /// highlighted but not chosen.
    #[must_use]
    pub const fn new(two_available: bool) -> Self {
        Menu {
            page: Page::PlayerCount,
            cursor: 0,
            seats: [0, 0],
            two: false,
            two_available,
            rank: 0,
        }
    }

    /// The credits, which lead to the first menu.
    #[must_use]
    pub const fn credits(two_available: bool) -> Self {
        let mut menu = Menu::new(two_available);
        menu.page = Page::Credits;
        menu
    }

    /// The menu after the game `played` (`$8c6a`): one player is back at the
    /// game types with the same character (recorded); after two players the
    /// credits come and the count is asked again (recorded).
    #[must_use]
    pub fn after(played: Setup, two_available: bool) -> Self {
        let mut menu = Menu::credits(two_available);
        if played.kind != GameType::TwoPlayers {
            menu.page = Page::GameType;
            menu.seats = played.seats;
        }
        menu
    }

    #[must_use]
    pub const fn page(&self) -> Page {
        self.page
    }

    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// The character in `seat`, meaningful once that seat has chosen.
    #[must_use]
    pub const fn character(&self, seat: usize) -> u8 {
        self.seats[seat]
    }

    /// Whether two players were chosen (`$6c96`).
    #[must_use]
    pub const fn two(&self) -> bool {
        self.two
    }

    /// The joystick that works this page: 0, or 1 where the second player
    /// chooses (`$6c59`, recorded).
    #[must_use]
    pub const fn joystick(&self) -> usize {
        match self.page {
            Page::Character { seat } | Page::KeepRating { seat } => seat,
            Page::Credits | Page::PlayerCount | Page::GameType | Page::Opponent => 0,
        }
    }

    /// Whether the highlight may rest on entry `i` of a grid and be chosen.
    fn choosable(&self, i: usize) -> bool {
        match self.page {
            // The second player cannot take the first one's character.
            Page::Character { seat: 1 } => i != usize::from(self.seats[0]),
            Page::Opponent => i != self.rank,
            _ => true,
        }
    }

    /// The bit one VBL of the menu loop takes: the first set in the byte of
    /// the page's joystick that the page tests. It is cleared there.
    pub fn take_button(&self, pads: &mut Controllers) -> Option<Button> {
        if self.page == Page::Credits {
            // Either joystick's fire, tested and not cleared (`$956e`,
            // `$9576`): the menu after it takes the same press if the fire has
            // not gone up by then (`credits_held.ndjson`).
            return pads
                .ports()
                .iter()
                .any(|&byte| Button::Fire.is_set(byte))
                .then_some(Button::Fire);
        }
        let port = self.joystick();
        // Both ports are sampled, so that neither saves up presses.
        let byte = pads.ports()[port];
        let tested: &[Button] = match self.page {
            Page::Character { .. } | Page::Opponent => &GRID_BITS,
            Page::Credits | Page::PlayerCount | Page::KeepRating { .. } | Page::GameType => {
                &ROW_BITS
            }
        };
        let button = tested.iter().copied().find(|b| b.is_set(byte))?;
        pads.used_bit(port, button.bit());
        Some(button)
    }

    /// One VBL of the menu loop: act on [`Menu::take_button`], or else on
    /// `escape`, the key (`$923e`). Returns as [`Menu::press`].
    pub fn vbl(
        &mut self,
        pads: &mut Controllers,
        escape: bool,
        career: &mut Career,
    ) -> Option<Setup> {
        let button = self
            .take_button(pads)
            .or(escape.then_some(Button::Escape))?;
        self.press(button, career)
    }

    /// Act on one press of the page's joystick (or Escape). Returns the game to
    /// play once everything is chosen; the menu is finished then.
    pub fn press(&mut self, button: Button, career: &mut Career) -> Option<Setup> {
        match self.page {
            // Any key does, of which the menus are given Escape.
            Page::Credits => {
                if matches!(button, Button::Fire | Button::Escape) {
                    self.open(Page::PlayerCount);
                }
            }
            Page::PlayerCount => self.player_count(button),
            Page::Character { seat } => {
                self.grid(button, CHARACTERS, CHARACTER_COLUMNS);
                if button == Button::Fire {
                    return self.take_character(seat, career);
                }
            }
            Page::KeepRating { seat } => {
                self.row(button, 2);
                if button == Button::Fire {
                    // CONTINUE, then RESET.
                    if self.cursor == 1 {
                        career.reset_rating(self.seats[seat]);
                    }
                    return self.character_done(seat);
                }
            }
            Page::GameType => return self.game_type(button, career),
            Page::Opponent => {
                self.grid(button, usize::from(OPPONENTS) + 1, RANK_COLUMNS);
                if button == Button::Fire {
                    let rating = Ranked::Player(self.seats[0]).rating(career);
                    if let Ranked::Opponent(n) = ranking(self.seats[0], rating)[self.cursor] {
                        return Some(self.setup(GameType::Challenge, n));
                    }
                }
            }
        }
        None
    }

    fn player_count(&mut self, button: Button) {
        self.row(button, 2);
        if button == Button::Fire && (self.cursor == 0 || self.two_available) {
            self.two = self.cursor == 1;
            self.seats = [0, 0];
            self.open_characters(0);
        }
    }

    fn game_type(&mut self, button: Button, career: &mut Career) -> Option<Setup> {
        self.row(button, GAME_TYPES.len());
        match button {
            // Back through the credits to the count, and with it the character
            // is given up.
            Button::Escape => *self = Menu::credits(self.two_available),
            Button::Fire => {
                let kind = GAME_TYPES[self.cursor];
                if kind != GameType::Challenge {
                    return Some(self.setup(kind, 0));
                }
                self.open_opponents(career);
            }
            _ => {}
        }
        None
    }

    fn setup(&self, kind: GameType, opponent: u8) -> Setup {
        Setup {
            kind,
            seats: self.seats,
            opponent,
        }
    }

    fn open(&mut self, page: Page) {
        self.page = page;
        self.cursor = 0;
    }

    /// The highlight starts on the first face that can be taken.
    fn open_characters(&mut self, seat: usize) {
        self.open(Page::Character { seat });
        while !self.choosable(self.cursor) {
            self.cursor += 1;
        }
    }

    fn open_opponents(&mut self, career: &Career) {
        let rating = Ranked::Player(self.seats[0]).rating(career);
        self.rank = ranking(self.seats[0], rating)
            .iter()
            .position(|e| matches!(e, Ranked::Player(_)))
            .unwrap_or_default();
        self.open(Page::Opponent);
        while !self.choosable(self.cursor) {
            self.cursor += 1;
        }
    }

    fn take_character(&mut self, seat: usize, career: &Career) -> Option<Setup> {
        // The cursor is below CHARACTERS, which is 8.
        self.seats[seat] = u8::try_from(self.cursor).unwrap_or_default();
        if Ranked::Player(self.seats[seat]).rating(career) != 0 {
            self.open(Page::KeepRating { seat });
            None
        } else {
            self.character_done(seat)
        }
    }

    /// On to the next player or the game types; a second player's character
    /// completes a two player game.
    fn character_done(&mut self, seat: usize) -> Option<Setup> {
        if !self.two {
            self.open(Page::GameType);
        } else if seat == 0 {
            self.open_characters(1);
        } else {
            return Some(self.setup(GameType::TwoPlayers, 0));
        }
        None
    }

    /// A row of buttons (`$91ea`).
    fn row(&mut self, button: Button, len: usize) {
        match button {
            Button::Left => self.cursor = self.cursor.saturating_sub(1),
            Button::Right => self.cursor = (self.cursor + 1).min(len - 1),
            _ => {}
        }
    }

    /// A grid of faces (`$8dd0`). At least one entry is choosable.
    fn grid(&mut self, button: Button, len: usize, columns: usize) {
        let step = match button {
            Button::Left => len - 1,
            Button::Right => 1,
            Button::Up | Button::Down => {
                let to = if button == Button::Up {
                    self.cursor.checked_sub(columns)
                } else {
                    Some(self.cursor + columns).filter(|&to| to < len)
                };
                if let Some(to) = to.filter(|&to| self.choosable(to)) {
                    self.cursor = to;
                }
                return;
            }
            Button::Fire | Button::Escape => return,
        };
        loop {
            self.cursor = (self.cursor + step) % len;
            if self.choosable(self.cursor) {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Key;
    use Button::{Down, Escape, Fire, Left, Right, Up};
    use disc_core::career::CHAMPION;

    fn press(menu: &mut Menu, career: &mut Career, buttons: &[Button]) -> Option<Setup> {
        let mut out = None;
        for &b in buttons {
            assert_eq!(out, None, "pressed after the menus ended");
            out = menu.press(b, career);
        }
        out
    }

    /// A lone player who has taken the character `right` places along.
    fn at_game_types(career: &mut Career, right: usize) -> Menu {
        let mut menu = Menu::new(false);
        press(&mut menu, career, &[Fire]);
        press(&mut menu, career, &vec![Right; right]);
        press(&mut menu, career, &[Fire]);
        if matches!(menu.page(), Page::KeepRating { .. }) {
            press(&mut menu, career, &[Fire]);
        }
        assert_eq!(menu.page(), Page::GameType);
        menu
    }

    fn names(list: &[Ranked]) -> Vec<&'static str> {
        list.iter().map(|e| e.name()).collect()
    }

    use serde_json::Value;

    const MENUS: &str = include_str!("../../../tests/fixtures/screens_menus.ndjson");
    const OPPONENTS_SEEN: &str = include_str!("../../../tests/fixtures/screens_opponents.ndjson");
    const RESULTS: &str = include_str!("../../../tests/fixtures/screens_results.ndjson");
    const PAUSE: &str = include_str!("../../../tests/fixtures/screens_pause.ndjson");
    const TWO: &str = include_str!("../../../tests/fixtures/screens_two_players.ndjson");

    /// The record `tag` of a recording.
    fn record(fixture: &str, tag: &str) -> Value {
        fixture
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).expect("json"))
            .find(|r| r["tag"] == tag)
            .unwrap_or_else(|| panic!("no record {tag}"))
    }

    /// The hash of the picture the original showed at `tag`.
    fn screen(fixture: &str, tag: &str) -> String {
        record(fixture, tag)["screen"]
            .as_str()
            .expect("a screen")
            .to_string()
    }

    /// Where the original's highlight stood at `tag`: the one of `places` whose
    /// picture it shows.
    fn place(tag: &str, places: &[(&str, usize)]) -> usize {
        let shown = screen(MENUS, tag);
        places
            .iter()
            .find(|(t, _)| screen(MENUS, t) == shown)
            .unwrap_or_else(|| panic!("{tag} shows none of {places:?}"))
            .1
    }

    const COUNT_PLACES: [(&str, usize); 2] = [("main_one", 0), ("main_two", 1)];
    const FACE_PLACES: [(&str, usize); 8] = [
        ("select_face0", 0),
        ("select_face1", 1),
        ("select_face2", 2),
        ("select_face3", 3),
        ("select_face4", 4),
        ("select_face5", 5),
        ("select_face6", 6),
        ("select_face7", 7),
    ];
    const TYPE_PLACES: [(&str, usize); 4] = [
        ("modes_training", 0),
        ("modes_challenge", 1),
        ("modes_tournament", 2),
        ("modes_championship", 3),
    ];

    /// The buttons of `screens_menus`, each with the capture after it.
    #[test]
    fn the_player_count_row_stops_at_its_ends() {
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        for (buttons, tag) in [
            (&[][..], "main_one"),
            (&[Left], "main_left_at_end"),
            (&[Up, Down], "main_after_up_down"),
            (&[Right], "main_two"),
            (&[Right], "main_right_at_end"),
        ] {
            assert_eq!(press(&mut menu, career, buttons), None);
            assert_eq!(
                (menu.page(), menu.cursor()),
                (Page::PlayerCount, place(tag, &COUNT_PLACES)),
                "{tag}"
            );
        }
    }

    /// The credits are left with fire or a key, and Escape is only one there.
    #[test]
    fn the_credits_lead_to_the_player_count() {
        let career = &mut Career::default();
        for button in [Fire, Escape] {
            let mut menu = Menu::credits(true);
            press(&mut menu, career, &[Left, Right, Up, Down]);
            assert_eq!(menu.page(), Page::Credits);
            press(&mut menu, career, &[button]);
            assert_eq!(menu, Menu::new(true));
        }
    }

    #[test]
    fn two_players_cannot_be_chosen_while_unavailable() {
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        press(&mut menu, career, &[Right, Fire]);
        assert_eq!((menu.page(), menu.cursor()), (Page::PlayerCount, 1));
        press(&mut menu, career, &[Left, Fire]);
        assert_eq!(menu.page(), Page::Character { seat: 0 });
    }

    /// The character grid's buttons and captures of `screens_menus`.
    #[test]
    fn the_character_grid_moves_as_recorded() {
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        press(&mut menu, career, &[Fire]);
        for (buttons, tag) in [
            (&[][..], "select_first"),
            (&[Left], "select_left_of_first"),
            (&[Right, Up], "select_up_from_top_row"),
            (&[Down], "select_down"),
            (&[Down], "select_down_from_bottom_row"),
            (&[Up, Escape], "select_after_escape"),
        ] {
            press(&mut menu, career, buttons);
            assert_eq!(
                (menu.page(), menu.cursor()),
                (Page::Character { seat: 0 }, place(tag, &FACE_PLACES)),
                "{tag}"
            );
        }
    }

    /// The character the original recorded after `RIGHT` i times and fire is
    /// the one the grid's i-th face takes.
    #[test]
    fn the_faces_are_the_recorded_characters_in_order() {
        for i in 0..CHARACTERS {
            let career = &mut Career::default();
            let menu = at_game_types(career, i);
            let tag = format!("modes_as_face{i}");
            assert_eq!(
                record(MENUS, &tag)["state"]["p1"],
                character_name(usize::from(menu.character(0))).unwrap(),
                "{tag}"
            );
        }
    }

    /// The second player's grid: it opens where fire takes the recorded
    /// second character, and right then left come back to the same picture.
    #[test]
    fn the_second_player_cannot_take_the_first_character() {
        let career = &mut Career::default();
        let mut menu = Menu::new(true);
        press(&mut menu, career, &[Right, Fire]);
        assert_eq!(menu.joystick(), 0);
        press(&mut menu, career, &[Fire]);
        assert_eq!(menu.page(), Page::Character { seat: 1 });
        assert_eq!(menu.joystick(), 1);
        let opened = menu.cursor();
        assert_ne!(
            screen(TWO, "two_select_second_right"),
            screen(TWO, "two_select_second")
        );
        assert_eq!(
            screen(TWO, "two_select_second_left"),
            screen(TWO, "two_select_second")
        );
        press(&mut menu, career, &[Right]);
        assert_ne!(menu.cursor(), opened);
        press(&mut menu, career, &[Left]);
        assert_eq!(menu.cursor(), opened);
        let second = record(TWO, "two_versus_match1");
        assert_eq!(second["state"]["p2"], character_name(opened).unwrap());
        // Code: MACDO is passed over to the left, and refused from below.
        press(&mut menu, career, &[Left]);
        assert_eq!(menu.cursor(), 7);
        press(&mut menu, career, &[Right, Down]);
        assert_eq!(menu.cursor(), 5);
        press(&mut menu, career, &[Left, Up]);
        assert_eq!(menu.cursor(), 4);
        let setup = press(&mut menu, career, &[Fire]).expect("both chosen");
        assert_eq!(setup.kind, GameType::TwoPlayers);
        assert_eq!(setup.seats, [0, 4]);
    }

    /// `$6c58`/`$6c59` as a number.
    fn byte(input: Input) -> u64 {
        u64::from(input.dir.0) | u64::from(input.fire_held) << 7
    }

    /// The keys down from now on, those not down before as new presses.
    fn hold(pads: &mut Controllers, before: &[Key], keys: &[Key]) {
        pads.poll(
            |k| keys.contains(&k),
            |k| keys.contains(&k) && !before.contains(&k),
        );
    }

    /// The second player's grid and rating question take the steps the
    /// original's do from port 0, one bit a VBL, and leave the same bits; port
    /// 1 does nothing there (`menu_reports_port0.ndjson`, Hatari; port 1's own
    /// pages are replayed in `main.rs`).
    #[test]
    fn the_second_players_menus_step_as_the_original_does_per_report() {
        let records = include_str!("../../../tests/fixtures/menu_reports_port0.ndjson");
        // As the recording: every character but the first has points.
        let career = &mut Career::default();
        career.ratings[1..].fill(100);
        let mut menu = Menu::new(true);
        press(&mut menu, career, &[Right, Fire, Fire]);
        assert_eq!(menu.page(), Page::Character { seat: 1 });
        let mut pads = Controllers::menus();
        let mut held = Vec::new();
        let (mut steps, mut chosen) = (0, None);
        for line in records.lines() {
            let record: Value = serde_json::from_str(line).expect("json");
            if record["tag"] == "chosen" {
                let setup: Setup = chosen.expect("both chosen");
                let names = setup.seats.map(|c| character_name(usize::from(c)));
                assert_eq!(record["p1"], names[0].unwrap());
                assert_eq!(record["p2"], names[1].unwrap());
                continue;
            }
            let port1 = record["port"] == 1;
            let keys: Vec<Key> = record["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| match (k.as_str(), port1) {
                    (Some("Right"), true) => Key::D,
                    (Some("Up"), false) => Key::Up,
                    (Some("Down"), false) => Key::Down,
                    (Some("Left"), false) => Key::Left,
                    (Some("Right"), false) => Key::Right,
                    (Some("Fire"), false) => Key::Enter,
                    other => panic!("{other:?}"),
                })
                .collect();
            hold(&mut pads, &held, &keys);
            held = keys;
            let mut got = Vec::new();
            for _ in 0..120 {
                // The last fire ends the menus.
                if chosen.is_some() {
                    break;
                }
                let page = menu.page();
                if let Some(button) = menu.take_button(&mut pads) {
                    let kind = match page {
                        Page::Character { .. } => "grid",
                        _ => "row",
                    };
                    let name = format!("{kind}_{button:?}").to_lowercase();
                    let left = byte(pads.ports()[menu.joystick()]);
                    got.push(serde_json::json!([name, left]));
                    chosen = menu.press(button, career);
                }
            }
            steps += got.len();
            assert_eq!(Value::from(got), record["hits"], "{record}");
        }
        assert_eq!(steps, 13);
    }

    /// `$8ff0`, `$903a`: each player is asked about their own rating, the
    /// second with the second joystick (`menu_reports_port0.ndjson`).
    #[test]
    fn two_players_are_each_asked_about_their_rating() {
        let career = &mut Career::default();
        career.ratings[0] = 100;
        career.ratings[1] = 200;
        let mut menu = Menu::new(true);
        press(&mut menu, career, &[Right, Fire, Fire]);
        assert_eq!(menu.page(), Page::KeepRating { seat: 0 });
        press(&mut menu, career, &[Fire, Fire]);
        assert_eq!(menu.page(), Page::KeepRating { seat: 1 });
        assert_eq!(menu.joystick(), 1);
        let setup = press(&mut menu, career, &[Right, Fire]);
        assert_eq!(setup.map(|s| s.seats), Some([0, 1]));
        assert_eq!(career.ratings[..2], [100, 0]);
    }

    /// `screens_results`: a character with points is asked about them;
    /// CONTINUE keeps them and RESET leaves none.
    #[test]
    fn a_rated_character_is_kept_or_reset() {
        let points = |tag| {
            u16::try_from(
                record(RESULTS, tag)["state"]["points"][0]
                    .as_u64()
                    .expect("points"),
            )
            .expect("a word")
        };
        let rated = points("keep_points");
        assert_ne!(
            screen(RESULTS, "erase_points"),
            screen(RESULTS, "keep_points")
        );
        for (buttons, rating) in [
            (&[Fire][..], points("modes_points_kept")),
            (&[Right, Fire], points("modes_points_erased")),
            // Code: the other buttons only move the highlight back and forth.
            (&[Right, Right, Left, Fire], rated),
            (&[Escape, Up, Down, Fire], rated),
        ] {
            let career = &mut Career::default();
            career.ratings[0] = rated;
            let mut menu = Menu::new(false);
            press(&mut menu, career, &[Fire, Fire]);
            assert_eq!(menu.page(), Page::KeepRating { seat: 0 });
            press(&mut menu, career, buttons);
            assert_eq!(menu.page(), Page::GameType, "{buttons:?}");
            assert_eq!(career.ratings[0], rating, "{buttons:?}");
        }
    }

    /// `screens_menus`: the four game types' highlights, and both ends. The
    /// mode byte each one plays with is in the recordings of its games.
    #[test]
    fn the_game_types_are_the_original_four() {
        let career = &mut Career::default();
        let menu = at_game_types(career, 0);
        for (right, tag) in [
            (0, "modes_training"),
            (0, "modes_left_at_end"),
            (1, "modes_challenge"),
            (2, "modes_tournament"),
            (3, "modes_championship"),
            (9, "modes_right_at_end"),
        ] {
            let mut menu = menu;
            press(&mut menu, career, &[Left, Up, Down]);
            press(&mut menu, career, &vec![Right; right]);
            assert_eq!(menu.cursor(), place(tag, &TYPE_PLACES), "{tag}");
        }
        for (i, fixture, tag) in [
            (
                0,
                include_str!("../../../tests/fixtures/screens_training.ndjson"),
                "modes_after_training",
            ),
            (1, RESULTS, "versus_dough"),
            (
                2,
                include_str!("../../../tests/fixtures/screens_tournament.ndjson"),
                "versus_round1",
            ),
            (
                3,
                include_str!("../../../tests/fixtures/screens_championship.ndjson"),
                "versus_first",
            ),
        ] {
            // `$6ca0`: 1 training to 4 championship.
            assert_eq!(record(fixture, tag)["state"]["mode_6ca0"], i + 1, "{tag}");
        }
        assert_eq!(
            GAME_TYPES,
            [
                GameType::Training,
                GameType::Challenge,
                GameType::Tournament,
                GameType::Championship
            ]
        );
    }

    /// `screens_menus`: Escape on the game types leads to the credits and the
    /// player count, and the character is selected afresh.
    #[test]
    fn escape_on_the_game_types_backs_out_through_the_credits() {
        for i in 0..CHARACTERS {
            // Another screen than the menus, the same from every character.
            assert_eq!(
                screen(MENUS, &format!("credits_from_modes{i}")),
                screen(TWO, "two_credits")
            );
            assert_eq!(
                screen(MENUS, &format!("main_from_modes{i}")),
                screen(MENUS, "main_one")
            );
        }
        let career = &mut Career::default();
        let mut menu = at_game_types(career, 5);
        press(&mut menu, career, &[Right, Escape]);
        assert_eq!(menu, Menu::credits(false));
        press(&mut menu, career, &[Fire]);
        assert_eq!(menu, Menu::new(false));
        press(&mut menu, career, &[Fire]);
        assert_eq!(
            (menu.page(), menu.cursor()),
            (Page::Character { seat: 0 }, 0)
        );
    }

    /// One player is back at the game types, TRAINING lit, with no screen
    /// between after an abandoned match; two players see the credits.
    #[test]
    fn after_a_game_one_player_keeps_the_character() {
        for fixture_tag in [
            (PAUSE, "modes_after_abandon"),
            (OPPONENTS_SEEN, "modes_after_escape0"),
        ] {
            assert_eq!(
                screen(fixture_tag.0, fixture_tag.1),
                screen(MENUS, "modes_training")
            );
        }
        let played = Setup {
            kind: GameType::Challenge,
            seats: [6, 0],
            opponent: 9,
        };
        let menu = Menu::after(played, false);
        assert_eq!((menu.page(), menu.cursor()), (Page::GameType, 0));
        assert_eq!(menu.character(0), 6);
        let two = Setup {
            kind: GameType::TwoPlayers,
            ..played
        };
        for tag in [
            "two_credits",
            "two_credits_again",
            "two_credits_after_abandon",
        ] {
            assert_eq!(screen(TWO, tag), screen(MENUS, "credits_from_modes0"));
        }
        assert_eq!(Menu::after(two, false), Menu::credits(false));
    }

    /// `screens_opponents`: the i-th versus screen follows i RIGHTs from the
    /// opening of the grid, so its second name is the list's i-th entry, the
    /// player passed over. At 128 points `screens_results` names one entry; the
    /// player's own place there is read from the captured picture (`$8d60`).
    #[test]
    fn the_ranked_list_is_the_recorded_one() {
        let list = ranking(0, 0);
        assert_eq!(list.last(), Some(&Ranked::Player(0)));
        for (i, entry) in list.iter().enumerate().take(usize::from(OPPONENTS)) {
            let seen = record(OPPONENTS_SEEN, &format!("versus{i}"));
            let state = &seen["state"];
            assert_eq!(entry.name(), state["p2"], "entry {i}");
            assert_eq!(
                entry.rating(&Career::default()),
                state["points"][1],
                "entry {i}"
            );
        }
        let rated = record(RESULTS, "modes_after_won")["state"]["points"][0]
            .as_u64()
            .expect("points");
        let list = ranking(0, u16::try_from(rated).expect("a word"));
        assert_eq!(
            list[8].name(),
            record(RESULTS, "versus_after_won")["state"]["p2"]
        );
        assert_eq!(names(&list)[13..], ["MACDO", "NUT", "WEIRD"]);
        assert_eq!(names(&ranking(0, CHAMPION))[..2], ["MACDO", "EAGLE"]);
    }

    fn challenge(career: &mut Career, buttons: &[Button]) -> u8 {
        let mut menu = at_game_types(career, 0);
        press(&mut menu, career, &[Right, Fire]);
        assert_eq!(menu.page(), Page::Opponent);
        press(&mut menu, career, buttons);
        let setup = press(&mut menu, career, &[Fire]).expect("an opponent");
        assert_eq!(setup.kind, GameType::Challenge);
        setup.opponent
    }

    /// The i-th challenge of `screens_opponents`, after i RIGHTs: the fifteenth
    /// passes over MACDO back to EAGLE.
    #[test]
    fn a_challenge_can_name_any_opponent_but_the_player() {
        let career = &mut Career::default();
        for i in 0..=usize::from(OPPONENTS) {
            let seen = record(OPPONENTS_SEEN, &format!("versus{i}"));
            assert_eq!(
                seen["state"]["opp_6c60"],
                challenge(career, &vec![Right; i]),
                "{i} RIGHTs"
            );
        }
        // Code: LEFT from EAGLE passes over MACDO too.
        assert_eq!(challenge(career, &[Left]), 1);
        // Code: DOWN from EAGLE is DOUGH; there is no way out but a match.
        assert_eq!(challenge(career, &[Escape, Down]), 7);
        assert_eq!(challenge(career, &[Down, Down, Up]), 15);
        // Code: DOWN onto MACDO, under BRONX, is refused.
        assert_eq!(
            challenge(
                career,
                &[Right, Right, Right, Right, Right, Right, Right, Down]
            ),
            8
        );
    }

    /// A champion tops the list, so the grid opens on the entry after.
    #[test]
    fn the_grid_opens_past_the_player() {
        let career = &mut Career::default();
        career.ratings[0] = CHAMPION;
        assert_eq!(challenge(career, &[]), 15);
    }
}
