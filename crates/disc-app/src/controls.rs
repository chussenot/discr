//! The keyboard as a joystick (`input-devices`, "Keyboard play").
//!
//! This is an addition: the original moves no player from the keyboard. What a
//! keyboard gives the simulation is therefore exactly what a joystick report
//! could: up, down, left, right and fire, never two opposite directions, held
//! in a [`FireLatch`] as `$6c58` / `$6c59` are. The simulation cannot tell the
//! two apart.
//!
//! The two key maps are the manual's (`assets/disch/INSTRUCT.TXT`): a corner
//! key is its two directions together, and the numeric keypad and the arrows
//! also serve map two. Only [`Key::code`] knows the graphics library.

use std::mem;

use disc_core::{DirBits, FireLatch, Input, PlayerId};
use macroquad::prelude::KeyCode;

/// A key some map uses, named as on a US keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Q,
    W,
    E,
    A,
    D,
    Z,
    X,
    C,
    S,
    I,
    O,
    P,
    K,
    Semicolon,
    Comma,
    Period,
    Slash,
    Enter,
    KeypadEnter,
    Up,
    Down,
    Left,
    Right,
    Keypad8,
    Keypad2,
    Keypad4,
    Keypad6,
    Space,
}

impl Key {
    /// The library's code. It is the key's position on Windows and the web and
    /// the layout's unshifted symbol on X11 and Wayland (miniquad 0.4).
    #[must_use]
    pub const fn code(self) -> KeyCode {
        match self {
            Key::Q => KeyCode::Q,
            Key::W => KeyCode::W,
            Key::E => KeyCode::E,
            Key::A => KeyCode::A,
            Key::D => KeyCode::D,
            Key::Z => KeyCode::Z,
            Key::X => KeyCode::X,
            Key::C => KeyCode::C,
            Key::S => KeyCode::S,
            Key::I => KeyCode::I,
            Key::O => KeyCode::O,
            Key::P => KeyCode::P,
            Key::K => KeyCode::K,
            Key::Semicolon => KeyCode::Semicolon,
            Key::Comma => KeyCode::Comma,
            Key::Period => KeyCode::Period,
            Key::Slash => KeyCode::Slash,
            Key::Enter => KeyCode::Enter,
            Key::KeypadEnter => KeyCode::KpEnter,
            Key::Up => KeyCode::Up,
            Key::Down => KeyCode::Down,
            Key::Left => KeyCode::Left,
            Key::Right => KeyCode::Right,
            Key::Keypad8 => KeyCode::Kp8,
            Key::Keypad2 => KeyCode::Kp2,
            Key::Keypad4 => KeyCode::Kp4,
            Key::Keypad6 => KeyCode::Kp6,
            Key::Space => KeyCode::Space,
        }
    }
}

/// What each key of one player holds down.
pub type KeyMap = &'static [(Key, Input)];

const fn dir(dir: DirBits) -> Input {
    Input {
        dir,
        fire_held: false,
    }
}

const UP: Input = dir(DirBits::UP);
const DOWN: Input = dir(DirBits::DOWN);
const LEFT: Input = dir(DirBits::LEFT);
const RIGHT: Input = dir(DirBits::RIGHT);
const UP_LEFT: Input = dir(DirBits::UP.or(DirBits::LEFT));
const UP_RIGHT: Input = dir(DirBits::UP.or(DirBits::RIGHT));
const DOWN_LEFT: Input = dir(DirBits::DOWN.or(DirBits::LEFT));
const DOWN_RIGHT: Input = dir(DirBits::DOWN.or(DirBits::RIGHT));
const FIRE: Input = Input {
    dir: DirBits::NONE,
    fire_held: true,
};

/// The manual's "keymap one": player one of two.
pub const MAP_ONE: KeyMap = &[
    (Key::Q, UP_LEFT),
    (Key::W, UP),
    (Key::E, UP_RIGHT),
    (Key::A, LEFT),
    (Key::D, RIGHT),
    (Key::Z, DOWN_LEFT),
    (Key::X, DOWN),
    (Key::C, DOWN_RIGHT),
    (Key::S, FIRE),
];

/// The manual's "keymap two", with the arrows and the keypad: player two of
/// two, or a lone player.
pub const MAP_TWO: KeyMap = &[
    (Key::I, UP_LEFT),
    (Key::O, UP),
    (Key::P, UP_RIGHT),
    (Key::K, LEFT),
    (Key::Semicolon, RIGHT),
    (Key::Comma, DOWN_LEFT),
    (Key::Period, DOWN),
    (Key::Slash, DOWN_RIGHT),
    (Key::Enter, FIRE),
    (Key::KeypadEnter, FIRE),
    (Key::Up, UP),
    (Key::Down, DOWN),
    (Key::Left, LEFT),
    (Key::Right, RIGHT),
    (Key::Keypad8, UP),
    (Key::Keypad2, DOWN),
    (Key::Keypad4, LEFT),
    (Key::Keypad6, RIGHT),
];

/// A lone player also fires with the space bar, as this front end always has.
pub const LONE_EXTRA: KeyMap = &[(Key::Space, FIRE)];

fn union(a: Input, b: Input) -> Input {
    Input {
        dir: a.dir.or(b.dir),
        fire_held: a.fire_held || b.fire_held,
    }
}

/// What the keys of `maps` for which `on` is true add up to, before
/// [`cancel_opposites`].
pub fn signals(maps: &[KeyMap], on: impl Fn(Key) -> bool) -> Input {
    maps.iter()
        .flat_map(|map| map.iter())
        .filter(|(key, _)| on(*key))
        .fold(Input::default(), |sum, &(_, s)| union(sum, s))
}

/// A joystick cannot close two opposite contacts: both of a pair held are
/// neither.
#[must_use]
pub fn cancel_opposites(mut input: Input) -> Input {
    for pair in [
        DirBits::UP.or(DirBits::DOWN),
        DirBits::LEFT.or(DirBits::RIGHT),
    ] {
        if input.dir.has(pair) {
            input.dir = DirBits(input.dir.0 & !pair.0);
        }
    }
    input
}

/// One controller between render frames and ticks: the keys down, the keys
/// pressed since the last tick, and the byte the game reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pad {
    held: Input,
    pressed: Input,
    latch: FireLatch,
}

impl Pad {
    /// Read the keys of `maps`. Called once per render frame; `pressed` is true
    /// for a key that went down during it.
    pub fn poll(
        &mut self,
        maps: &[KeyMap],
        down: impl Fn(Key) -> bool,
        pressed: impl Fn(Key) -> bool,
    ) {
        self.held = signals(maps, down);
        self.pressed = union(self.pressed, signals(maps, pressed));
    }

    /// The byte one tick reads. A key pressed and released between two ticks
    /// still reaches one (the original drops only taps under 20 ms).
    pub fn take(&mut self) -> Input {
        let pressed = mem::take(&mut self.pressed);
        let device = cancel_opposites(union(self.held, pressed));
        // A new press is a report even if the last tick saw the same state.
        if pressed == Input::default() {
            self.latch.poll(device);
        } else {
            self.latch.report(device);
        }
        self.latch.byte()
    }

    /// Drop the keys pressed since the last tick: what is down still counts.
    pub fn forget_taps(&mut self) {
        self.pressed = Input::default();
    }

    /// The tick used this controller's fire up ([`FireLatch::used`]).
    pub fn used(&mut self) {
        self.latch.used();
    }

    /// A menu took one bit of the byte: fire, or one direction.
    pub fn used_bit(&mut self, bit: Input) {
        if bit.fire_held {
            self.latch.used();
        }
        self.latch.used_dir(bit.dir);
    }
}

/// The keyboard as the two joysticks, port 1 (`$6c58`) and port 0 (`$6c59`),
/// and which side each drives.
///
/// A lone player has port 1 and the first side. With two, the player who
/// started on the first side keeps port 1 and the other port 0; after each
/// match they exchange sides (`$6c97`, `$10ed4`-`$10f10`), which
/// [`disc_core::career::Game::swapped`] records.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controllers {
    /// Port 1, then port 0.
    pads: [Pad; 2],
    two: bool,
    swapped: bool,
    /// Between matches: the menus read the ports themselves.
    menus: bool,
}

impl Controllers {
    #[must_use]
    pub fn new(two_players: bool) -> Self {
        Controllers {
            two: two_players,
            ..Controllers::default()
        }
    }

    /// The controllers of the menus: both ports, as the original's menus read
    /// them. Port 1 takes either map, since who plays is not chosen yet; port 0,
    /// which only the second player's pages read, has the second map, as in
    /// their match.
    #[must_use]
    pub fn menus() -> Self {
        Controllers {
            menus: true,
            ..Controllers::default()
        }
    }

    /// The key maps of each connected port. A lone player has the manual's
    /// second map; of two, player one has the first and player two the second.
    fn maps(&self) -> &'static [&'static [KeyMap]] {
        if self.menus {
            &[&[MAP_ONE, MAP_TWO, LONE_EXTRA], &[MAP_TWO]]
        } else if self.two {
            &[&[MAP_ONE], &[MAP_TWO]]
        } else {
            &[&[MAP_TWO, LONE_EXTRA]]
        }
    }

    /// Read the keyboard, once per render frame ([`Pad::poll`]).
    pub fn poll(&mut self, down: impl Fn(Key) -> bool, pressed: impl Fn(Key) -> bool) {
        let maps = self.maps();
        for (pad, maps) in self.pads.iter_mut().zip(maps) {
            pad.poll(maps, &down, &pressed);
        }
    }

    /// Each joystick's keys by themselves, as two real joysticks would be
    /// held: port 1's, then port 0's.
    #[cfg(test)]
    pub fn poll_ports(&mut self, one: &[Key], other: &[Key]) {
        let [port1, port0] = &mut self.pads;
        port1.poll(&[MAP_ONE], |k| one.contains(&k), |_| false);
        port0.poll(&[MAP_TWO], |k| other.contains(&k), |_| false);
    }

    /// Whether either joystick's fire went down, connected to a player or
    /// not: what leaves a result screen (`$9514`, `$951c`).
    #[must_use]
    pub fn either_fire(pressed: impl Fn(Key) -> bool) -> bool {
        signals(&[MAP_ONE, MAP_TWO, LONE_EXTRA], pressed).fire_held
    }

    /// Take what is held now as already read: the keys that led here are not a
    /// new report, as the original's byte keeps only what was not taken.
    pub fn settle(&mut self, down: impl Fn(Key) -> bool) {
        self.poll(down, |_| false);
        for (port, byte) in self.ports().into_iter().enumerate() {
            self.used_bit(port, byte);
        }
    }

    /// Whether a fire bit of `$6c58` or `$6c59` is set, with the keys of
    /// `down` held: the port's byte, and for a joystick no player has, which
    /// nothing takes from, the joystick itself.
    pub fn fire_still_set(&mut self, down: impl Fn(Key) -> bool) -> bool {
        self.poll(&down, |_| false);
        let lone = self.maps().len() == 1;
        let byte = self.ports().iter().any(|byte| byte.fire_held);
        byte || (lone && signals(&[MAP_ONE], down).fire_held)
    }

    /// Whether port 1's fire is down and already taken from its byte.
    pub fn fire_spent(&mut self, down: impl Fn(Key) -> bool) -> bool {
        self.poll(&down, |_| false);
        let held = signals(self.maps()[0], down).fire_held;
        held && !self.ports()[0].fire_held
    }

    /// [`Controllers::settle`] for port 1's fire alone.
    pub fn settle_fire(&mut self, down: impl Fn(Key) -> bool) {
        self.poll(down, |_| false);
        self.ports();
        self.used_bit(
            0,
            Input {
                fire_held: true,
                ..Input::default()
            },
        );
    }

    /// The swap switch, `$6c97`: port 0 drives the first side. A lone player
    /// is never swapped.
    pub fn set_swapped(&mut self, swapped: bool) {
        self.swapped = swapped && self.two;
    }

    /// The port that drives `side`: 0 for port 1, 1 for port 0.
    fn port(&self, side: PlayerId) -> usize {
        side.index() ^ usize::from(self.swapped)
    }

    /// One tick's bytes, indexed by [`PlayerId::index`]. With a lone player the
    /// second side's is empty: the simulation decides for it.
    pub fn take(&mut self) -> [Input; 2] {
        let connected = self.maps().len();
        let mut out = [Input::default(); 2];
        for side in [PlayerId::One, PlayerId::Two] {
            let port = self.port(side);
            if port < connected {
                out[side.index()] = self.pads[port].take();
            }
        }
        out
    }

    /// The bytes of port 1 and port 0 as a menu reads them, once per tick. An
    /// unconnected port's is empty.
    pub fn ports(&mut self) -> [Input; 2] {
        let connected = self.maps().len();
        let mut out = [Input::default(); 2];
        for (i, (pad, byte)) in self.pads.iter_mut().zip(&mut out).enumerate() {
            if i < connected {
                *byte = pad.take();
            }
        }
        out
    }

    /// Forget what was tapped on every port ([`Pad::forget_taps`]).
    pub fn forget_taps(&mut self) {
        self.pads.iter_mut().for_each(Pad::forget_taps);
    }

    /// A menu took a bit of port `port`'s byte (0 is joystick port 1).
    pub fn used_bit(&mut self, port: usize, bit: Input) {
        self.pads[port].used_bit(bit);
    }

    /// The tick used up the fire of `side`'s controller.
    pub fn used(&mut self, side: PlayerId) {
        let port = self.port(side);
        self.pads[port].used();
    }

    /// Which keys play whom: `names` are the characters on port 1 and port 0.
    /// A player keeps their keys when the sides are exchanged.
    #[must_use]
    pub fn help(&self, names: [&str; 2]) -> String {
        if self.two {
            let [one, two] = names;
            format!("{one}: QWE AD ZXC + S   {two}: IOP K; ,./ or arrows + Enter   Tab: pause")
        } else {
            "arrows: move   space/enter: fire   Tab: pause   R: restart   Esc: abandon".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The signals of the keys `keys`, as one tick reads them.
    fn read(maps: &[KeyMap], keys: &[Key]) -> Input {
        let mut pad = Pad::default();
        pad.poll(maps, |k| keys.contains(&k), |k| keys.contains(&k));
        pad.take()
    }

    fn input(dirs: &[DirBits], fire_held: bool) -> Input {
        Input {
            dir: dirs.iter().fold(DirBits::NONE, |a, &b| a.or(b)),
            fire_held,
        }
    }

    const U: DirBits = DirBits::UP;
    const DN: DirBits = DirBits::DOWN;
    const L: DirBits = DirBits::LEFT;
    const R: DirBits = DirBits::RIGHT;

    /// INSTRUCT.TXT, "KEYBOARD CONTROLS": the compass of each map and its
    /// action key.
    #[test]
    fn each_map_is_the_manuals() {
        let compass: [&[DirBits]; 8] = [
            &[U, L],
            &[U],
            &[U, R],
            &[L],
            &[R],
            &[DN, L],
            &[DN],
            &[DN, R],
        ];
        let one = [
            Key::Q,
            Key::W,
            Key::E,
            Key::A,
            Key::D,
            Key::Z,
            Key::X,
            Key::C,
        ];
        let two = [
            Key::I,
            Key::O,
            Key::P,
            Key::K,
            Key::Semicolon,
            Key::Comma,
            Key::Period,
            Key::Slash,
        ];
        for (map, keys, fire) in [(MAP_ONE, one, Key::S), (MAP_TWO, two, Key::Enter)] {
            for (key, dirs) in keys.into_iter().zip(compass) {
                assert_eq!(read(&[map], &[key]), input(dirs, false), "{key:?}");
            }
            assert_eq!(read(&[map], &[fire]), input(&[], true));
        }
        for (key, dirs) in [
            (Key::Up, U),
            (Key::Down, DN),
            (Key::Left, L),
            (Key::Right, R),
            (Key::Keypad8, U),
            (Key::Keypad2, DN),
            (Key::Keypad4, L),
            (Key::Keypad6, R),
        ] {
            assert_eq!(read(&[MAP_TWO], &[key]), input(&[dirs], false), "{key:?}");
            assert_eq!(read(&[MAP_ONE], &[key]), input(&[], false), "{key:?}");
        }
    }

    /// The maps share no key, so one keyboard serves two players.
    #[test]
    fn the_maps_are_disjoint() {
        for (key, _) in MAP_ONE {
            assert!(MAP_TWO.iter().all(|(k, _)| k != key), "{key:?}");
        }
    }

    /// Keys combine; opposite ones cancel and leave the rest.
    #[test]
    fn keys_combine_and_opposites_cancel() {
        for (keys, dirs, fire) in [
            (&[Key::Up, Key::Left][..], &[U, L][..], false),
            (&[Key::Left, Key::Right], &[], false),
            (&[Key::Up, Key::Down], &[], false),
            (&[Key::Up, Key::Down, Key::Left], &[L], false),
            (&[Key::P, Key::K], &[U], false),
            (&[Key::I, Key::Slash], &[], false),
            (&[Key::Left, Key::Right, Key::Enter], &[], true),
            (&[Key::O, Key::Up], &[U], false),
        ] {
            assert_eq!(read(&[MAP_TWO], keys), input(dirs, fire), "{keys:?}");
        }
    }

    /// Down and up again between two ticks: one tick sees it, the next does
    /// not.
    #[test]
    fn a_tap_reaches_one_tick() {
        for (key, seen) in [
            (Key::S, input(&[], true)),
            (Key::A, input(&[L], false)),
            (Key::E, input(&[U, R], false)),
        ] {
            let mut pad = Pad::default();
            pad.poll(&[MAP_ONE], |_| false, |k| k == key);
            // A second render frame before the tick keeps it.
            pad.poll(&[MAP_ONE], |_| false, |_| false);
            assert_eq!(pad.take(), seen, "{key:?}");
            assert_eq!(pad.take(), Input::default(), "{key:?}");
        }
    }

    fn hold(controllers: &mut Controllers, keys: &[Key]) {
        controllers.poll(|k| keys.contains(&k), |_| false);
    }

    /// A lone player's keys never reach the second side, whatever the swap
    /// switch says, and map one is nobody's.
    #[test]
    fn a_lone_player_has_port_one_only() {
        let mut c = Controllers::new(false);
        c.set_swapped(true);
        hold(&mut c, &[Key::Left, Key::Space, Key::D]);
        assert_eq!(c.take(), [input(&[L], true), input(&[], false)]);
    }

    /// `$10ed4`: unswapped, port 1 is player one's; swapped, player two's.
    #[test]
    fn each_controller_reaches_its_side_and_the_swap_exchanges_them() {
        let (left, right) = (input(&[L], false), input(&[R], false));
        let mut c = Controllers::new(true);
        hold(&mut c, &[Key::A, Key::Right]);
        assert_eq!(c.take(), [left, right]);
        c.set_swapped(true);
        assert_eq!(c.take(), [right, left]);
    }

    /// A used fire is cleared on the controller of the side that used it.
    #[test]
    fn a_used_fire_follows_the_side() {
        let mut c = Controllers::new(true);
        c.set_swapped(true);
        hold(&mut c, &[Key::S, Key::Enter]);
        c.take();
        // Player one's side is port 0, the Enter key.
        c.used(PlayerId::One);
        let [one, two] = c.take();
        assert!(!one.fire_held && two.fire_held);
        c.set_swapped(false);
        let [one, two] = c.take();
        assert!(one.fire_held && !two.fire_held);
    }

    /// `$6c58` is a latch: a used fire stays away until something changes,
    /// and a new press counts even if the state reads the same.
    #[test]
    fn a_used_fire_comes_back_with_a_report() {
        let mut pad = Pad::default();
        let s = |k| k == Key::S;
        pad.poll(&[MAP_ONE], s, s);
        assert!(pad.take().fire_held);
        pad.poll(&[MAP_ONE], s, |_| false);
        assert!(pad.take().fire_held, "held stays held until used");
        pad.used();
        assert!(!pad.take().fire_held, "no change, no report");
        pad.poll(&[MAP_ONE], |k| s(k) || k == Key::A, |k| k == Key::A);
        assert!(pad.take().fire_held, "any change brings it back");
        pad.used();
        pad.poll(&[MAP_ONE], |k| s(k) || k == Key::A, s);
        assert!(pad.take().fire_held, "and so does a new press");
        pad.used();
        pad.poll(&[MAP_ONE], s, |_| false);
        assert!(pad.take().fire_held, "and a release");
    }
}
