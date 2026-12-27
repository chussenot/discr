//! What the player chooses before a match: player count, character, what to do
//! with a character's rating, game type and, in a challenge, the opponent
//! (game-modes; the original's menus, `$8c10`-`$92b4`).
//!
//! Selection only: nothing here draws, and input comes as the two joystick
//! bytes of [`Controllers`], whatever device feeds them, so
//! `match-hud-and-screens` can replace the drawing ([`crate::menu_view`]) and
//! keep this.
//!
//! A menu takes one bit of the byte each VBL and clears it (`bclr`,
//! `$8e12`-`$8e32`, `$922c`-`$923c`), so a held direction or button is one
//! step until the controller reports again (`menu_reports.ndjson`).
//!
//! Where each rule comes from ("recorded": seen on Hatari by the
//! `screens_menus`, `screens_opponents`, `screens_results` and
//! `screens_two_players` recordings of `match-hud-and-screens`; "code": read in
//! the disassembly only):
//!
//! * A row of buttons (`$91ea`) stops at its ends and ignores up and down
//!   (recorded). Escape leaves the game type row only (recorded there; that the
//!   other rows ignore it is code).
//! * A grid of faces (`$8dd0`) wraps left and right past anything that cannot
//!   be chosen, moves up and down only onto a choosable face in the other row,
//!   and ignores Escape (wrap to the left, both rows and Escape on the
//!   characters recorded, wrap to the right past the player on the opponents
//!   recorded; the rest code).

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

    /// The menu after the game `played` (`$8c6a`): one player is back at the
    /// game types with the same character (recorded); after two players the
    /// count is asked again (recorded).
    #[must_use]
    pub fn after(played: Setup, two_available: bool) -> Self {
        let mut menu = Menu::new(two_available);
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

    #[must_use]
    pub const fn two_available(&self) -> bool {
        self.two_available
    }

    /// The joystick that works this page: 0, or 1 where the second player
    /// chooses (`$6c59`; the grid recorded, the rating question code).
    #[must_use]
    pub const fn joystick(&self) -> usize {
        match self.page {
            Page::Character { seat } | Page::KeepRating { seat } => seat,
            Page::PlayerCount | Page::GameType | Page::Opponent => 0,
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
        let port = self.joystick();
        // Both ports are sampled, so that neither saves up presses.
        let byte = pads.ports()[port];
        let tested: &[Button] = match self.page {
            Page::Character { .. } | Page::Opponent => &GRID_BITS,
            Page::PlayerCount | Page::KeepRating { .. } | Page::GameType => &ROW_BITS,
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
            // Back to the count, and with it the character is given up.
            Button::Escape => *self = Menu::new(self.two_available),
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

    /// `screens_menus`: `main_left_at_end`, `main_after_up_down`,
    /// `main_right_at_end`.
    #[test]
    fn the_player_count_row_stops_at_its_ends() {
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        for (button, at) in [
            (Left, 0),
            (Up, 0),
            (Down, 0),
            (Escape, 0),
            (Right, 1),
            (Right, 1),
        ] {
            assert_eq!(press(&mut menu, career, &[button]), None);
            assert_eq!((menu.page(), menu.cursor()), (Page::PlayerCount, at));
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

    /// `screens_menus`: `select_left_of_first` shows GORGO's cursor,
    /// `select_down` MAX's, and the two "from the edge row" and Escape
    /// captures do not move.
    #[test]
    fn the_character_grid_moves_as_recorded() {
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        press(&mut menu, career, &[Fire]);
        for (button, at) in [
            (Left, 7),
            (Right, 0),
            (Up, 0),
            (Down, 4),
            (Down, 4),
            (Up, 0),
            (Escape, 0),
        ] {
            press(&mut menu, career, &[button]);
            assert_eq!(
                (menu.page(), menu.cursor()),
                (Page::Character { seat: 0 }, at),
                "{button:?}"
            );
        }
    }

    /// `screens_two_players`: the second selection opens on YEYE, RIGHT goes
    /// to ZAPPY and LEFT back; MACDO is passed over.
    #[test]
    fn the_second_player_cannot_take_the_first_character() {
        let career = &mut Career::default();
        let mut menu = Menu::new(true);
        press(&mut menu, career, &[Right, Fire]);
        assert_eq!(menu.joystick(), 0);
        press(&mut menu, career, &[Fire]);
        assert_eq!(menu.page(), Page::Character { seat: 1 });
        assert_eq!((menu.cursor(), menu.joystick()), (1, 1));
        for (button, at) in [(Right, 2), (Left, 1), (Left, 7), (Right, 1), (Down, 5)] {
            press(&mut menu, career, &[button]);
            assert_eq!(menu.cursor(), at, "{button:?}");
        }
        // MAX's row mate above is free, MACDO is not.
        press(&mut menu, career, &[Left, Up]);
        assert_eq!(menu.cursor(), 4);
        let setup = press(&mut menu, career, &[Fire]).expect("both chosen");
        assert_eq!(setup.kind, GameType::TwoPlayers);
        assert_eq!(setup.seats, [0, 4]);
    }

    /// `$8ff0`, `$903a`: each player is asked about their own rating, the
    /// second with the second joystick.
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

    /// `screens_results`: `keep_points` opens on CONTINUE, and RESET leaves
    /// the character with no points (`modes_points_erased`).
    #[test]
    fn a_rated_character_is_kept_or_reset() {
        for (buttons, rating) in [
            (&[Fire][..], 1000),
            (&[Right, Fire], 0),
            (&[Right, Right, Left, Fire], 1000),
            (&[Escape, Up, Down, Fire], 1000),
        ] {
            let career = &mut Career::default();
            career.ratings[3] = 1000;
            let mut menu = Menu::new(false);
            press(&mut menu, career, &[Fire, Right, Right, Right, Fire]);
            assert_eq!(menu.page(), Page::KeepRating { seat: 0 });
            press(&mut menu, career, buttons);
            assert_eq!(menu.page(), Page::GameType, "{buttons:?}");
            assert_eq!(career.ratings[3], rating, "{buttons:?}");
        }
    }

    /// `screens_menus`: TRAINING first, the row stops at both ends.
    #[test]
    fn the_game_types_are_the_original_four() {
        let career = &mut Career::default();
        let menu = at_game_types(career, 2);
        for (right, kind) in [
            (0, GameType::Training),
            (2, GameType::Tournament),
            (3, GameType::Championship),
            (9, GameType::Championship),
        ] {
            let mut menu = menu;
            press(&mut menu, career, &[Left, Up, Down]);
            press(&mut menu, career, &vec![Right; right]);
            let setup = press(&mut menu, career, &[Fire]).expect("a game");
            assert_eq!((setup.kind, setup.seats[0]), (kind, 2));
        }
    }

    /// `screens_menus`: Escape on the game types leads back to the player
    /// count, and the character is selected afresh.
    #[test]
    fn escape_on_the_game_types_backs_out() {
        let career = &mut Career::default();
        let mut menu = at_game_types(career, 5);
        press(&mut menu, career, &[Right, Escape]);
        assert_eq!(menu, Menu::new(false));
        press(&mut menu, career, &[Fire]);
        assert_eq!(
            (menu.page(), menu.cursor()),
            (Page::Character { seat: 0 }, 0)
        );
    }

    /// `screens_results`, `screens_two_players`.
    #[test]
    fn after_a_game_one_player_keeps_the_character() {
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
        assert_eq!(Menu::after(two, false), Menu::new(false));
    }

    /// The lists of `screens_menus` (rating 0) and `screens_results`
    /// (`opponents_after_won`, rating 128), read from the captured pictures.
    #[test]
    fn the_ranked_list_is_the_recorded_one() {
        let strongest = [
            "EAGLE", "SHARK", "SPOCK", "FURAX", "ZORG", "DOC", "FILO", "BRONX", "DOUGH", "GLOOM",
            "SPIKE", "URGO", "LINK",
        ];
        let tail = |t: &[&'static str]| [&strongest[..], t].concat();
        assert_eq!(names(&ranking(0, 0)), tail(&["NUT", "WEIRD", "MACDO"]));
        assert_eq!(names(&ranking(0, 128)), tail(&["MACDO", "NUT", "WEIRD"]));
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

    /// `screens_opponents`: the grid opens on EAGLE, fourteen RIGHTs reach
    /// WEIRD and the fifteenth passes over MACDO to EAGLE. `screens_results`:
    /// eight reach DOUGH.
    #[test]
    fn a_challenge_can_name_any_opponent_but_the_player() {
        let career = &mut Career::default();
        assert_eq!(challenge(career, &[]), 15);
        assert_eq!(challenge(career, &[Right; 8]), 7);
        assert_eq!(challenge(career, &[Right; 14]), 1);
        assert_eq!(challenge(career, &[Right; 15]), 15);
        // LEFT from EAGLE passes over MACDO too.
        assert_eq!(challenge(career, &[Left]), 1);
        // DOWN from EAGLE is DOUGH; there is no way out but a match.
        assert_eq!(challenge(career, &[Escape, Down]), 7);
        assert_eq!(challenge(career, &[Down, Down, Up]), 15);
        // DOWN onto MACDO, under BRONX, is refused.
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
