//! `disc-app` -- a playable macroquad front end over [`disc_core`].
//!
//! This crate owns **no game rules**. Everything here is clock, keyboard,
//! menu and drawing. A match is `disc-core`'s from setup
//! ([`GameState::new_match`]) to result ([`GameState::result`]), and what
//! follows it is [`disc_core::career::Career`]'s; [`flow`] joins the two. If
//! something needed here is not exposed by `disc-core`, that is a contract gap
//! to be filed, not something to reimplement locally.
//!
//! Player 2 is driven by the original opponent AI, which the simulation runs
//! itself ([`GameState::opponent`]), except in a two player series, where the
//! second controller drives it ([`controls`]). The app adds no behaviour of its
//! own.
//!
//! # Assets
//!
//! Sprites, tiles and samples come from the disk image alone
//! (`assets/disch/DSC`, or `DISCR_DSC`), read before the window opens. An
//! image that is missing or does not parse ends the program, naming the path.
//!
//! # Fixed 50 Hz
//!
//! The ST runs exactly one [`GameState::tick`] per PAL VBL. [`Clock`]
//! therefore steps the simulation in whole 1/50 s steps and never on the
//! render clock, so a run here is bit-identical to a headless run of the same
//! input sequence. The picture is the latest tick's, without interpolation:
//! a 320x200 indexed frame ([`compose`]) enlarged by a whole factor
//! ([`screen`]).
//!
//! `disc-app --dump-frame <file.ppm> [ticks]` writes one such frame to a file
//! without opening a window ([`dump`]), and `--dump-music <file.wav>
//! [seconds]` writes the opening's tune ([`audio::dump_music`]).

#![forbid(unsafe_code)]

mod audio;
mod backdrop;
mod compose;
mod controls;
mod discs;
mod dump;
mod effects;
mod flow;
mod frame;
mod front;
mod gfx;
mod hud;
mod menu;
mod opening;
mod players;
mod project;
mod screen;
mod status;
mod tiles;
mod transition;

use std::mem;

use disc_core::career::{GameType, Step, character_name};
use disc_core::{Event, GameState, Input, MatchConfig};
use macroquad::prelude::*;

use audio::Sfx;
use backdrop::Backdrop;
use controls::Controllers;
use flow::Session;
use frame::LineColours;
use front::show::Show as FrontShow;
use gfx::{Art, SpriteAtlas};
use menu::{Menu, Page, Ranked, Setup};
use opening::{Movie, Show};
use screen::Canvas;
use status::{Name, StatusArt};
use tiles::TileArt;
use transition::{Dissolve, Masks, Wipe};

/// One PAL VBL. ST video is 50 Hz and `$8198` runs once per frame.
const TICK_SECS: f64 = 1.0 / 50.0;

/// Upper bound on the real time fed to the accumulator in one render frame.
///
/// Without it, a stall (window drag, breakpoint) hands the accumulator seconds
/// of debt and the catch-up ticks stall it further -- the spiral of death. The
/// simulation drops behind wall-clock instead, which is the correct trade.
const MAX_FRAME_SECS: f64 = 0.25;

/// Fixed-timestep clock: accumulates real time and hands out whole 50 Hz ticks.
#[derive(Default)]
struct Clock {
    /// Real time owed to the simulation, always less than [`TICK_SECS`] after
    /// [`Clock::feed`] returns.
    acc: f64,
}

impl Clock {
    /// Adds `dt` seconds of real time and returns how many whole ticks to run.
    ///
    /// The remainder is kept, so the tick rate is exactly 50 Hz on average
    /// regardless of the render frame rate.
    fn feed(&mut self, dt: f64) -> u32 {
        self.acc += dt.clamp(0.0, MAX_FRAME_SECS);
        // `acc` is non-negative and bounded, so the cast cannot wrap.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ticks = (self.acc / TICK_SECS) as u32;
        self.acc -= f64::from(ticks) * TICK_SECS;
        ticks
    }
}

/// Where a game is between two ticks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// The match runs.
    Playing,
    /// It has a result; the original's screen wipe runs before the result is
    /// applied.
    Wipe(Wipe),
    /// The result is applied and the winner's screen or the victory picture is
    /// up, until fire.
    Result,
    /// The game is over: back to the menu.
    Menu,
}

/// One game in progress: its current match (the opponent included), the
/// predecessor for the sounds, the clock and the controllers.
struct MatchState {
    cur: GameState,
    prev: GameState,
    session: Session,
    /// What the menus chose.
    setup: Setup,
    /// The character on each side of this match: a series exchanges the seats
    /// between its matches.
    seats: [u8; 2],
    phase: Phase,
    /// A key went down or up since the last tick: a report of the original's
    /// keyboard processor, which the wipe after the match feels.
    report: bool,
    /// The match's opening dissolve, while it runs.
    opening: Option<Dissolve>,
    clock: Clock,
    pads: Controllers,
    /// The original `.SPL` samples, silent by default -- see [`Self::with_sfx`].
    sfx: Sfx,
    /// The original floors and walls, unloaded by default -- see
    /// [`Self::with_gfx`].
    gfx: TileArt,
    /// The original PLAYER01/ENEMY01 sprite textures, unloaded by default --
    /// see [`Self::with_sprites`].
    sprites: SpriteAtlas,
    /// The status display's pictures, unloaded by default -- see
    /// [`Self::with_status`].
    status: StatusArt,
    /// The names the display shows for this match.
    names: [Name; 2],
    /// What the match was set up from, kept to set it up again once the
    /// versus screen is left.
    config: MatchConfig,
    /// The screen between matches, while it is up: the versus screen before
    /// one, or in [`Phase::Result`] the winner's screen or the victory picture.
    card: Option<Card>,
    /// A match has been played: `$6c58` / `$6c59` still hold a fire that
    /// neither it nor a result or versus screen took.
    played: bool,
    /// What the last finished match was followed by.
    last: Step,
    /// The floppy's black after the result screen the game ended on, or 0 for
    /// a game that shows none.
    load: u32,
}

/// A screen between matches that waits for fire.
struct Card {
    show: FrontShow,
    /// Fire was pressed. A press during the fade in takes effect at its end.
    fired: bool,
}

impl Card {
    fn new(view: front::View) -> Self {
        Card {
            show: FrontShow::new(view),
            fired: false,
        }
    }
}

impl MatchState {
    /// The game the menus chose.
    fn new(mut session: Session, setup: Setup) -> Self {
        let config = session.start(setup).expect("a game the menus offer");
        let cur = GameState::new_match_after(config, session.vbl, &session.career.carried);
        let names = match_names(&session, setup, &cur);
        MatchState {
            config,
            card: None,
            played: false,
            last: Step::default(),
            load: 0,
            seats: session.career.game.map_or(setup.seats, |g| g.seats),
            names,
            status: StatusArt::default(),
            prev: cur.clone(),
            cur,
            session,
            setup,
            phase: Phase::Playing,
            report: false,
            opening: None,
            clock: Clock::default(),
            pads: Controllers::new(setup.kind == GameType::TwoPlayers),
            sfx: Sfx::default(),
            gfx: TileArt::default(),
            sprites: SpriteAtlas::default(),
        }
    }

    /// Attach the loaded original samples. A builder, not a `new` parameter,
    /// so every existing `MatchState::new` call site (all of them in
    /// `#[cfg(test)]`, which never touches macroquad's audio context) keeps
    /// working unchanged -- see [`Sfx::default`]'s doc: silent, not missing.
    fn with_sfx(mut self, sfx: Sfx) -> Self {
        sfx.silence();
        self.sfx = sfx;
        self
    }

    /// Attach the loaded original tile pictures. Same builder shape as
    /// [`Self::with_sfx`] and the same reason: every `#[cfg(test)]` call
    /// site keeps working against [`TileArt::default`]'s "unloaded, no
    /// tiles drawn" state.
    fn with_gfx(mut self, gfx: TileArt) -> Self {
        self.gfx = gfx;
        self
    }

    /// Attach the loaded original player/enemy sprite textures. Same builder
    /// shape as [`Self::with_gfx`] and the same reason: a `#[cfg(test)]` call
    /// site does without them and draws none.
    fn with_sprites(mut self, sprites: SpriteAtlas) -> Self {
        self.sprites = sprites;
        self
    }

    /// Attach the status display's pictures, like [`Self::with_gfx`].
    fn with_status(mut self, status: StatusArt) -> Self {
        self.status = status;
        self
    }

    /// Advance exactly one 50 Hz tick.
    fn step_tick(&mut self) {
        self.sfx.tick();
        // The match behind a versus screen has not begun.
        if self.card.is_some() && self.phase == Phase::Playing {
            return;
        }
        match self.phase {
            Phase::Playing => {
                self.prev = self.cur.clone();
                // A series exchanges the sides after every match.
                let swapped = self.session.career.game.is_some_and(|g| g.swapped);
                self.pads.set_swapped(swapped);
                self.cur.effects.exchanged = swapped;
                // Against the computer the second byte is empty and unread:
                // the simulation decides for player 2 itself.
                let events = self.cur.tick(self.pads.take());
                for event in &events {
                    if let Event::FireUsed { player } = *event {
                        self.pads.used(player);
                    }
                }
                self.sfx.play_events(&events);
                if self.cur.result().is_some() {
                    self.phase = Phase::Wipe(Wipe::new(self.sfx.busy()));
                }
            }
            Phase::Wipe(mut wipe) => {
                self.idle_vbl();
                if wipe.vbl(self.sfx.busy(), mem::take(&mut self.report)) {
                    self.apply_result();
                } else {
                    self.phase = Phase::Wipe(wipe);
                }
            }
            // [`MatchState::card_vbl`] runs the screen.
            Phase::Result => self.idle_vbl(),
            Phase::Menu => {}
        }
        self.session.vbl = self.cur.frame;
    }

    /// A tick after the match loop was left: only the frame counter moves.
    fn idle_vbl(&mut self) {
        self.cur.tick([Input::default(); 2]);
    }

    /// `$11782`: update ratings and the game, and go where the original goes:
    /// the winner's screen or the victory picture, the next match, or, after
    /// training and an abandoned one player match, the menus.
    fn apply_result(&mut self) {
        self.played = true;
        self.session.career.keep(&self.cur);
        self.last = self.session.finish(&self.cur).unwrap_or_default();
        if let Some(view) = self.result_view() {
            self.load = match view {
                front::View::Victory => LOAD_AFTER_VICTORY,
                _ if self.setup.kind == GameType::TwoPlayers => LOAD_AFTER_SERIES,
                _ => LOAD_AFTER_WINNER,
            };
            self.card = Some(Card::new(view));
            self.phase = Phase::Result;
        } else if let Some(config) = self.last.next {
            self.open(config);
        } else {
            self.phase = Phase::Menu;
        }
    }

    /// The screen the last match's result asks for. A two player series names
    /// who started on each side; a one player game the player and the opponent.
    fn result_view(&self) -> Option<front::View> {
        let players = if self.setup.kind == GameType::TwoPlayers {
            self.setup.seats.map(Ranked::Player)
        } else {
            [
                Ranked::Player(self.setup.seats[0]),
                Ranked::Opponent(self.cur.match_record.opponent),
            ]
        };
        front::result_view(&self.session.career, self.setup.kind, &self.last, players)
    }

    /// Set the match up at frame counter `vbl`, with what the match before it
    /// left (`$968a`).
    fn set_up(&mut self, config: MatchConfig, vbl: u32) {
        self.config = config;
        self.cur = GameState::new_match_after(config, vbl, &self.session.career.carried);
        self.prev = self.cur.clone();
    }

    /// Set up the next match of the game.
    fn open(&mut self, config: MatchConfig) {
        self.set_up(config, self.cur.frame);
        self.seats = self.session.career.game.map_or(self.seats, |g| g.seats);
        self.names = match_names(&self.session, self.setup, &self.cur);
        self.phase = Phase::Playing;
        self.begin();
    }

    /// What comes before a match is played: its versus screen if it has one,
    /// then its opening dissolve (`$9628`).
    fn begin(&mut self) {
        self.show_versus();
        self.opening = self.card.is_none().then(Dissolve::new);
    }

    /// One VBL of the match: its opening dissolve, after which it is set up
    /// from where the frame counter has got to (`$968a`), and then the ticks.
    fn vbl(&mut self, table: &LineColours) {
        let Some(dissolve) = &mut self.opening else {
            self.step_tick();
            return;
        };
        self.session.vbl = self.session.vbl.wrapping_add(1);
        if dissolve.vbl(table) {
            self.opening = None;
            self.set_up(self.config, self.session.vbl);
        }
    }

    /// This render frame's controls for the screen between matches. A press
    /// leaves it, and after a match so does a fire still down that the match
    /// did not take: these screens test the bit (`$93fa`, `$9514`, `$9606`,
    /// `result_fire.ndjson`). One held from the menus was taken by them. The
    /// screens take nothing themselves, so the byte follows the controller
    /// into the match (`versus_fire.ndjson`).
    fn poll_card(
        &mut self,
        down: impl Fn(controls::Key) -> bool,
        pressed: impl Fn(controls::Key) -> bool,
    ) {
        let set = self.pads.fire_still_set(down);
        let held = self.played && set;
        if let Some(card) = &mut self.card {
            card.fired |= held || Controllers::either_fire(pressed);
        }
    }

    /// One render frame of the screen between matches, worth `vbls`. Nothing
    /// is done to the controllers as it goes: the match or the menus that
    /// follow find the byte as the screen left it.
    fn card_frame(
        &mut self,
        down: impl Fn(controls::Key) -> bool,
        pressed: impl Fn(controls::Key) -> bool,
        vbls: u32,
        colours: &LineColours,
    ) {
        self.poll_card(down, pressed);
        for _ in 0..vbls {
            self.card_vbl(false, colours);
        }
    }

    /// The menus after a game, with the keys of `down` held. A joystick keeps
    /// its byte: the game types take a fire held from a one player result, and
    /// a direction, as they come, and so choose TRAINING with no new press
    /// (`result_fire.ndjson`); the credits after a two player game see it too
    /// (`joy2_held.ndjson`). A fire the match took stays taken until the
    /// controller reports again.
    fn menus_after(&mut self, down: impl Fn(controls::Key) -> bool) -> Menus {
        let mut menus = Menus::new(Menu::after(self.setup, true), self.session);
        menus.load = self.load;
        if self.pads.fire_spent(&down) {
            menus.pads.settle_fire(down);
        }
        menus
    }

    /// Show the versus screen, if this match has one, before it is played.
    fn show_versus(&mut self) {
        self.card = self.versus_view().map(Card::new);
    }

    fn versus_view(&self) -> Option<front::View> {
        front::versus_view(&self.session.career, self.cur.match_record.opponent)
    }

    /// One VBL of the screen between matches, which `fire` on either joystick
    /// leaves (`$93fa`, `$9514`, `$9606`). The frame counter runs on. After the
    /// versus screen the match is set up from where it has got to, as the
    /// original seeds it after the screen (`$968a`); after a result the game is
    /// over.
    fn card_vbl(&mut self, fire: bool, colours: &LineColours) {
        let wanted = if self.phase == Phase::Result {
            self.result_view()
        } else {
            self.versus_view()
        };
        let Some(card) = &mut self.card else { return };
        card.fired |= fire;
        self.session.vbl = self.session.vbl.wrapping_add(1);
        let wanted = wanted.filter(|_| !card.fired && !card.show.leaving());
        if !card.show.vbl(wanted, colours) {
            return;
        }
        self.card = None;
        if self.phase == Phase::Result {
            self.phase = Phase::Menu;
        } else {
            // The court the dissolve brings in.
            self.set_up(self.config, self.session.vbl);
            self.opening = Some(Dissolve::new());
        }
    }

    /// Escape, the original's abandon key. Only the match loop reads it
    /// (`$97d0`): the winner's screen waits for fire, and the pause loop
    /// (`$1208a`) goes on, the key forgotten by the time P ends it
    /// (`screens_pause_escape.ndjson`).
    fn escape(&mut self) {
        if self.phase == Phase::Playing && !self.cur.match_record.paused {
            self.cur.abandon();
        }
    }

    /// The picture of the match: the latest tick's; before the loop starts, the
    /// court dissolving in (`$12126`); after it is left,
    /// the court wiped away (`$12092`) and then nothing.
    fn picture(&self, backdrop: &Backdrop, masks: &Masks) -> frame::Frame {
        let court = || compose::court(&self.cur, backdrop, &self.gfx);
        if let Some(dissolve) = &self.opening {
            return dissolve.draw(masks, court());
        }
        match self.phase {
            Phase::Wipe(wipe) => {
                if let Some(step) = wipe.step() {
                    let mut frame = court();
                    masks.wipe(&mut frame, step);
                    return frame;
                }
            }
            Phase::Menu => return frame::Frame::new(),
            Phase::Playing | Phase::Result => {}
        }
        compose::match_frame(
            &self.cur,
            backdrop,
            &self.sprites,
            &self.gfx,
            (&self.status, self.names),
        )
    }

    /// The Tab key, the manual's pause. The original's is `P` (`$19`), which
    /// the second key map needs here.
    fn toggle_pause(&mut self) {
        self.cur.set_paused(!self.cur.match_record.paused);
    }
}

/// The names of a match: a series exchanges the seats between its matches.
fn match_names(session: &Session, setup: Setup, state: &GameState) -> [Name; 2] {
    let seats = session.career.game.map_or(setup.seats, |g| g.seats);
    status::names(setup.kind, seats, state.match_record.opponent)
}

/// The room below the picture that the front end's two lines take.
const TEXT_MARGIN: f32 = 36.0;

/// Draws the latest tick: the native frame, enlarged, and below it, where the
/// window has room, the front end's own text: the game and the keys. Never on
/// the picture.
fn draw_match(ms: &MatchState, canvas: &Canvas, backdrop: &Backdrop, masks: &Masks) {
    let at = canvas.show(&ms.picture(backdrop, masks));
    if at.y < TEXT_MARGIN {
        return;
    }

    let record = &ms.cur.match_record;
    // Not the original's: which game this is. Kept off the status display.
    draw_text(
        hud::title_line(
            ms.session.career.game.as_ref(),
            ms.setup.kind,
            record.opponent,
        ),
        12.0,
        screen_height() - 22.0,
        16.0,
        GRAY,
    );
    let keys = ms
        .setup
        .seats
        .map(|c| character_name(usize::from(c)).unwrap_or("?"));
    draw_text(ms.pads.help(keys), 12.0, screen_height() - 6.0, 14.0, GRAY);
}

/// The menus between two games, worked by the two joystick ports.
/// VBLs the screen stays black after a result screen, while the original reads
/// the next one from the floppy: from the screen black to the next one's fade
/// in, where the menu first reads the controls. The floppy is not timed alike
/// twice, so each is the **median** of the Hatari recordings, the floppy at its
/// own speed (`result_pause.ndjson`).
///
/// A one player game's winner screen, before the game types: 175 to 184.
const LOAD_AFTER_WINNER: u32 = 178;
/// The victory picture, before the game types: 299 to 305.
const LOAD_AFTER_VICTORY: u32 = 300;
/// A two player game's winner screen, before the credits: 273 to 282. The
/// credits then fade in and dissolve before they look, as they always do.
const LOAD_AFTER_SERIES: u32 = 276;

struct Menus {
    menu: Menu,
    session: Session,
    clock: Clock,
    pads: Controllers,
    /// Escape was pressed since the last tick (on the credits: any key).
    escape: bool,
    /// A key is down, as the original's handler keeps `$6c56`: stored when a
    /// key goes down, cleared when any key comes up (`$8378`, `$83aa`). The
    /// credits look at it, once a VBL, while a card is held.
    key_down: bool,
    /// The space bar is down since the credits or the title: it is the ST's
    /// keyboard, not a joystick's fire, until it goes up.
    typed: bool,
    /// The screen on show, its fade and its animation.
    show: FrontShow,
    /// VBLs until the screen under these menus is read from the floppy: the
    /// screen is black till then and nothing reads the controls.
    load: u32,
    /// The game chosen, while its last screen fades out.
    chosen: Option<Setup>,
}

impl Menus {
    fn new(menu: Menu, session: Session) -> Self {
        Menus {
            show: FrontShow::new(front::menu_view(&menu, &session.career)),
            load: 0,
            chosen: None,
            menu,
            session,
            clock: Clock::default(),
            pads: Controllers::menus(),
            escape: false,
            key_down: false,
            typed: false,
        }
    }

    /// The title has been left with the keys of `down` still held. A joystick
    /// keeps its byte through the load: a fire held is seen by the first card
    /// (`credits_held.ndjson`). The space bar is the ST's keyboard, whose byte
    /// only a key going down sets, so Space held from the title is nothing.
    fn leave_title(&mut self, down: impl Fn(controls::Key) -> bool) {
        self.typed = down(controls::Key::Space);
    }

    /// This render frame's joysticks ([`Controllers::poll`]). On the credits,
    /// and while still held after them, Space is a key and no fire: a key
    /// leaves the credits and the menus read none but Escape.
    fn poll(
        &mut self,
        down: impl Fn(controls::Key) -> bool,
        pressed: impl Fn(controls::Key) -> bool,
    ) {
        let space = controls::Key::Space;
        let credits = self.menu.page() == Page::Credits;
        self.typed = down(space) && (self.typed || credits);
        let typed = self.typed || credits;
        let joystick = |k: controls::Key| !(typed && k == space);
        self.pads
            .poll(|k| joystick(k) && down(k), |k| joystick(k) && pressed(k));
    }

    /// This render frame's keyboard: whether any key went down or came up,
    /// and whether Escape went down.
    fn keyboard(&mut self, pressed: bool, released: bool, escape: bool) {
        self.key_down |= pressed;
        self.key_down &= !released;
        // Any key leaves the credits (`$9568`).
        self.escape |= escape || (pressed && self.menu.page() == Page::Credits);
    }

    /// One VBL: the frame counter runs and the menu takes one step at most.
    /// Returns the game to play once everything is chosen.
    fn step_tick(&mut self) -> Option<Setup> {
        self.session.vbl = self.session.vbl.wrapping_add(1);
        let escape =
            mem::take(&mut self.escape) || (self.key_down && self.menu.page() == Page::Credits);
        self.menu
            .vbl(&mut self.pads, escape, &mut self.session.career)
    }

    /// One VBL of the floppy's black. The frame counter runs and each byte
    /// follows its controller, as the handler does through the load: a fire
    /// let go here is gone, one down at the end is there to be read. A tap,
    /// or Escape pressed and let go, leaves nothing.
    fn load_tick(&mut self) {
        self.session.vbl = self.session.vbl.wrapping_add(1);
        self.escape = false;
        self.pads.forget_taps();
        self.pads.ports();
    }

    /// One VBL as it is shown: [`Menus::step_tick`] between the fades. No
    /// control is read while a screen fades out, nor by the credits except
    /// while a card is held. Returns the game to play once its screen is black.
    fn shown_tick(&mut self, colours: &LineColours) -> Option<Setup> {
        if self.load > 0 {
            self.load -= 1;
            if self.load > 0 {
                self.load_tick();
                return None;
            }
        }
        let deaf = self.chosen.is_some()
            || self.show.leaving()
            || (self.menu.page() == Page::Credits && !self.show.card_held());
        if deaf {
            self.session.vbl = self.session.vbl.wrapping_add(1);
            // The credits see what is down when they look, nothing tapped
            // before (`credits_sampling.ndjson`).
            if self.menu.page() == Page::Credits {
                self.escape = false;
                self.pads.forget_taps();
            }
        } else {
            self.chosen = self.step_tick();
        }
        let wanted = self
            .chosen
            .is_none()
            .then(|| front::menu_view(&self.menu, &self.session.career));
        if self.show.vbl(wanted, colours) {
            return self.chosen;
        }
        None
    }
}

// The opening holds its `Session` by value, which holds what one match leaves
// the next; there is one `Screen` at a time.
#[allow(clippy::large_enum_variant)]
enum Screen {
    /// The logo and the title, before the first menu.
    Opening {
        show: Show,
        session: Session,
        clock: Clock,
    },
    Menu(Box<Menus>),
    Match(Box<MatchState>),
}

/// One VBL of the opening: its picture moves on and the tune follows it. True
/// when the title has been left, which cuts the tune.
fn opening_vbl(show: &mut Show, movie: &Movie, skip: bool, sfx: &Sfx) -> bool {
    let left = show.vbl(movie, skip);
    sfx.set_music(!left && show.music());
    left
}

/// The disk image: `DISCR_DSC`, or the copy tracked in the repository.
fn disk_image_path() -> std::path::PathBuf {
    std::env::var_os("DISCR_DSC").map_or_else(
        || concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC").into(),
        Into::into,
    )
}

/// What is read from the disk image before the window opens.
struct Assets {
    image: disc_assets::DiskImage,
    art: Art,
    /// One for each opponent number, from 1.
    backdrops: Vec<Backdrop>,
    /// The logo and title animations.
    movie: Movie,
    /// The pictures of the screens outside a match.
    front: front::Art,
    /// The dot dissolves' masks.
    masks: Masks,
}

/// Read and decode the image at `path`. The error names the path: there is no
/// other source to fall back to.
fn load_assets(path: &std::path::Path) -> Result<Assets, String> {
    let fail = |err: String| format!("cannot load the disk image {}: {err}", path.display());
    let image = disc_assets::DiskImage::open(path).map_err(|e| fail(e.to_string()))?;
    let art = Art::decode(&image).map_err(fail)?;
    let memory = image.resident_image().map_err(|e| fail(e.to_string()))?;
    let backdrops = (1..=18)
        .map(|opponent| Backdrop::load(&image, &memory, opponent).map_err(fail))
        .collect::<Result<_, _>>()?;
    let movie = Movie::load(&image).map_err(fail)?;
    let front = front::Art::load(&image).map_err(fail)?;
    let masks = Masks::load(&memory).map_err(fail)?;
    Ok(Assets {
        image,
        art,
        backdrops,
        movie,
        front,
        masks,
    })
}

fn exit_without_assets(err: &str) -> ! {
    eprintln!("disc-app: {err} (set DISCR_DSC to the path of the DSC disk image)");
    std::process::exit(1);
}

fn main() {
    let assets = load_assets(&disk_image_path()).unwrap_or_else(|err| exit_without_assets(&err));
    if let Some(request) = dump::Request::from_args(std::env::args().skip(1)) {
        let done = request
            .and_then(|r| r.write(&assets.art, &assets.backdrops, &assets.movie, &assets.front));
        if let Err(err) = done {
            eprintln!("disc-app: {err}");
            std::process::exit(2);
        }
        return;
    }
    if let Some(done) = audio::dump_music(std::env::args().skip(1), &assets.image) {
        if let Err(err) = done {
            eprintln!("disc-app: {err}");
            std::process::exit(2);
        }
        return;
    }
    audio::run_silent_without_a_device();
    let window = Conf {
        window_title: "Disc (1990, Loriciel) -- disc-core front end".into(),
        // Three times the ST's 320x200, and room for the text below it.
        window_width: 960,
        window_height: 600 + 2 * TEXT_MARGIN as i32,
        ..Default::default()
    };
    macroquad::Window::from_config(window, run(assets));
}

async fn run(assets: Assets) {
    // Loaded once, before the menu ever shows (see the `audio` and `gfx`
    // module docs). Cheap to clone into every `MatchState`: macroquad's
    // `Sound` and `Texture2D` are `Arc`s internally. The uploads need the
    // graphics context that exists by now.
    let sfx = audio::load(&assets.image)
        .await
        .unwrap_or_else(|err| exit_without_assets(&err.to_string()));
    let gfx = assets.art.tiles.clone();
    let sprites = SpriteAtlas::load(&assets.art);
    let status = assets.art.status.clone();

    let canvas = Canvas::new();
    let mut screen = Screen::Opening {
        show: Show::new(),
        session: Session::default(),
        clock: Clock::default(),
    };
    let start = |session, setup| {
        let mut ms = MatchState::new(session, setup)
            .with_sfx(sfx.clone())
            .with_gfx(gfx.clone())
            .with_sprites(sprites.clone())
            .with_status(status.clone());
        ms.begin();
        Screen::Match(Box::new(ms))
    };

    loop {
        let mut next_screen = None;
        match &mut screen {
            Screen::Opening {
                show,
                session,
                clock,
            } => {
                // Space, or fire as the menus read port 1: who plays is not
                // chosen yet.
                let skip = Controllers::either_fire(|k| is_key_down(k.code()));
                for _ in 0..clock.feed(f64::from(get_frame_time())) {
                    session.vbl = session.vbl.wrapping_add(1);
                    if opening_vbl(show, &assets.movie, skip, &sfx) {
                        let mut menus = Menus::new(Menu::credits(true), *session);
                        menus.leave_title(|k| is_key_down(k.code()));
                        next_screen = Some(Screen::Menu(Box::new(menus)));
                        break;
                    }
                }
                canvas.show(show.picture(&assets.movie));
            }
            Screen::Menu(menus) => {
                menus.poll(|k| is_key_down(k.code()), |k| is_key_pressed(k.code()));
                menus.keyboard(
                    get_last_key_pressed().is_some(),
                    !get_keys_released().is_empty(),
                    is_key_pressed(KeyCode::Escape),
                );
                for _ in 0..menus.clock.feed(f64::from(get_frame_time())) {
                    if let Some(setup) = menus.shown_tick(&assets.front.colours) {
                        next_screen = Some(start(menus.session, setup));
                        break;
                    }
                }
                if menus.load > 0 {
                    canvas.show(&frame::Frame::new());
                } else {
                    let picture = assets.front.draw(&menus.show.view());
                    canvas.show(&menus.show.faded(picture));
                }
            }
            Screen::Match(ms) if ms.card.is_some() => {
                // Either fire, as these screens wait for it.
                let vbls = ms.clock.feed(f64::from(get_frame_time()));
                ms.card_frame(
                    |k| is_key_down(k.code()),
                    |k| is_key_pressed(k.code()),
                    vbls,
                    &assets.front.colours,
                );
                if let Some(card) = &ms.card {
                    let picture = assets.front.draw(&card.show.view());
                    canvas.show(&card.show.faded(picture));
                } else if ms.phase == Phase::Menu {
                    let menus = ms.menus_after(|k| is_key_down(k.code()));
                    next_screen = Some(Screen::Menu(Box::new(menus)));
                }
            }
            Screen::Match(ms) => {
                ms.pads
                    .poll(|k| is_key_down(k.code()), |k| is_key_pressed(k.code()));
                // What happened before the wipe began is not its business.
                let report = get_last_key_pressed().is_some() || !get_keys_released().is_empty();
                ms.report = matches!(ms.phase, Phase::Wipe(_)) && (ms.report || report);
                if is_key_pressed(KeyCode::Escape) {
                    ms.escape();
                }
                if is_key_pressed(KeyCode::Tab) && ms.phase == Phase::Playing {
                    ms.toggle_pause();
                }
                if is_key_pressed(KeyCode::R) {
                    next_screen = Some(start(ms.session, ms.setup));
                } else {
                    if ms.card.is_some() {
                        // The next match's versus screen: the arm above.
                        continue;
                    }
                    let opponent = usize::from(ms.cur.match_record.opponent);
                    let backdrop = &assets.backdrops[opponent - 1];
                    for _ in 0..ms.clock.feed(f64::from(get_frame_time())) {
                        ms.vbl(&backdrop.table);
                    }
                    draw_match(ms, &canvas, backdrop, &assets.masks);
                    if ms.phase == Phase::Menu {
                        let menus = ms.menus_after(|k| is_key_down(k.code()));
                        next_screen = Some(Screen::Menu(Box::new(menus)));
                    }
                }
            }
        }
        if let Some(mut s) = next_screen {
            // A key still held is not a match's first report.
            if let Screen::Match(ms) = &mut s {
                ms.pads.settle(|k| is_key_down(k.code()));
            }
            screen = s;
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::WIPE_VBLS;
    use disc_core::PlayerId;

    /// A render clock that is neither 50 Hz nor even must still produce exactly
    /// the ticks the elapsed real time is worth, and no others.
    #[test]
    fn accumulator_runs_one_tick_per_fiftieth_of_a_second() {
        let mut clock = Clock::default();
        // Ragged frame times, none of them a whole tick.
        let dts = [0.003_f64, 0.031, 0.0004, 0.0176, 0.009, 0.0125];
        let total: f64 = dts.iter().sum();
        let ticks: u32 = dts.iter().map(|&dt| clock.feed(dt)).sum();

        assert_eq!(ticks, (total / TICK_SECS) as u32);
        assert!(clock.acc < TICK_SECS, "remainder must stay sub-tick");
        assert!((0.0..TICK_SECS).contains(&clock.acc));
    }

    /// The whole point of the accumulator: what you get out of `tick` cannot
    /// depend on how the real time arrived.
    #[test]
    fn stepping_through_the_clock_is_bit_identical_to_a_headless_run() {
        let script = |n: u32| Input {
            dir: if n.is_multiple_of(3) {
                DirBits::RIGHT
            } else {
                DirBits::LEFT
            },
            fire_held: n.is_multiple_of(7),
        };

        // Headless: 100 plain ticks.
        let mut headless = GameState::default();
        for n in 0..100 {
            headless.tick([script(n), Input::default()]);
        }

        // Through the clock, fed lumpy render frames until 100 ticks have run.
        let mut through = GameState::default();
        let mut clock = Clock::default();
        let mut run = 0_u32;
        let mut dt = 0.001_f64;
        while run < 100 {
            for _ in 0..clock.feed(dt) {
                if run == 100 {
                    break;
                }
                through.tick([script(run), Input::default()]);
                run += 1;
            }
            dt = (dt * 1.7).min(0.2);
        }

        assert_eq!(headless, through);
    }

    /// `$f606`: walking with no disc to throw uses the fire up.
    #[test]
    fn walking_with_no_disc_uses_the_pads_fire() {
        let mut ms = game(GameType::Training);
        for _ in 0..100 {
            ms.step_tick();
        }
        ms.cur.players[0].disc_cap = 0;
        ms.cur.players[0].discs_out = 0;
        press(&mut ms, &[Key::Right]);
        for _ in 0..8 {
            ms.step_tick();
        }
        assert_eq!(ms.cur.players[0].state_index, 2, "walking right");
        press(&mut ms, &[Key::Right, Key::Space]);
        ms.step_tick();
        assert!(!ms.pads.take()[0].fire_held);
    }

    #[test]
    fn a_stall_cannot_spiral() {
        let mut clock = Clock::default();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cap = (MAX_FRAME_SECS / TICK_SECS) as u32;
        assert_eq!(clock.feed(30.0), cap, "a 30 s stall owes at most the cap");
    }

    use controls::Key;
    use disc_core::DirBits;

    /// Run the menus as they are shown until `done`, with no key down.
    fn shown_until(menus: &mut Menus, done: impl Fn(&Menus) -> bool) -> Option<Setup> {
        let colours = [0x0777; 16];
        for _ in 0..1000 {
            if done(menus) {
                return None;
            }
            menus.pads.poll(|_| false, |_| false);
            if let Some(setup) = menus.shown_tick(&colours) {
                return Some(setup);
            }
        }
        panic!("never got there: {:?}", menus.menu.page());
    }

    /// One press of `key` on the menus, once the screen can be read.
    fn shown_press(menus: &mut Menus, key: Key) -> Option<Setup> {
        shown_until(menus, |m| {
            !m.show.leaving() && (m.menu.page() != Page::Credits || m.show.card_held())
        });
        menus.pads.poll(|k| k == key, |k| k == key);
        menus.shown_tick(&[0x0777; 16])
    }

    /// audio / "Music": the tune is cut on the VBL the title is left, and
    /// neither the menus nor a match bring it back.
    #[test]
    fn music_stops_with_the_title_and_stays_off_in_menus_and_matches() {
        let image = disc_assets::DiskImage::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("the tracked image parses");
        let movie = Movie::load(&image).expect("the animations");
        let sfx = Sfx::default();
        let mut show = Show::new();
        assert!(!sfx.music_on());
        let mut vbls = 0;
        while !sfx.music_on() {
            assert!(!opening_vbl(&mut show, &movie, true, &sfx), "in the logo");
            vbls += 1;
            assert!(vbls < 1000);
        }
        // Space held: the title goes as soon as it may, and the tune with it.
        while !opening_vbl(&mut show, &movie, true, &sfx) {
            assert!(sfx.music_on());
        }
        assert!(!sfx.music_on());

        let mut menus = Menus::new(Menu::credits(true), Session::default());
        for _ in 0..1000 {
            menus.shown_tick(&[0x0777; 16]);
        }
        assert!(!sfx.music_on());
        let mut ms = game(GameType::Challenge).with_sfx(sfx.clone());
        ms.begin();
        for _ in 0..1000 {
            ms.step_tick();
        }
        assert!(!sfx.music_on());
    }

    /// The presses of `screens_opponents` for its second opponent, through the
    /// screens as they fade: the versus screen, then a match of MACDO against
    /// SHARK, seeded when the versus screen is left.
    #[test]
    fn a_scripted_run_reaches_the_original_s_match() {
        let colours = [0x0777; 16];
        let mut menus = Menus::new(Menu::credits(true), Session::default());
        // The credits, ONE PLAYER, the first character, CHALLENGE, one face on.
        let presses = [
            Key::Space,
            Key::Space,
            Key::Space,
            Key::Right,
            Key::Space,
            Key::Right,
            Key::Space,
        ];
        let mut chosen = None;
        for key in presses {
            assert_eq!(chosen, None);
            chosen = shown_press(&mut menus, key);
        }
        let setup = chosen
            .or_else(|| shown_until(&mut menus, |_| false))
            .expect("a game");
        assert_eq!(setup.kind, GameType::Challenge);
        assert_eq!(setup.opponent, 14);

        let mut ms = MatchState::new(menus.session, setup);
        ms.show_versus();
        assert_eq!(ms.names, [*b"MACDO   ", *b"SHARK   "]);
        for _ in 0..100 {
            ms.card_vbl(false, &colours);
        }
        assert!(ms.card.is_some(), "the screen waits for fire");
        ms.card_vbl(true, &colours);
        for _ in 0..40 {
            ms.card_vbl(false, &colours);
        }
        assert!(ms.card.is_none());
        assert!(ms.cur.frame > menus.session.vbl + 100);
        assert_eq!(ms.cur.frame, ms.session.vbl);
        assert_eq!(ms.cur.match_record.opponent, 14);

        // On through the dissolve, the match, the winner's screen and back to
        // the game types, as a won challenge goes (`screens_results`).
        while ms.opening.is_some() {
            ms.vbl(&colours);
        }
        for _ in 0..100 {
            ms.vbl(&colours);
        }
        knock_out_opponent(&mut ms);
        assert_eq!(finish_match(&mut ms), Phase::Result);
        leave_card(&mut ms);
        assert_eq!(ms.phase, Phase::Menu);
        let menus = Menus::new(Menu::after(ms.setup, true), ms.session);
        assert_eq!(menus.menu.page(), Page::GameType);
    }

    /// There is no drawn result (`$9760`): level at time-up, the match goes on
    /// until a score differs, and then the winner's screen comes.
    #[test]
    fn a_level_match_goes_on_at_time_up() {
        let mut ms = game(GameType::Challenge);
        ms.cur.match_record.clock = [0; 4];
        ms.cur.match_record.clock_sub = 0;
        for _ in 0..120 {
            ms.step_tick();
        }
        assert!(ms.cur.match_record.time_up);
        assert_eq!((ms.cur.result(), ms.phase), (None, Phase::Playing));
        assert!(ms.card.is_none());
        assert_eq!(ms.cur.match_record.score, [0; 2]);
        ms.cur.match_record.award_point(PlayerId::One);
        assert_eq!(finish_match(&mut ms), Phase::Result);
        let front::View::Winner { face, .. } = shown_result(&ms) else {
            panic!("{:?}", shown_result(&ms))
        };
        assert_eq!(face.who, Ranked::Player(0));
    }

    /// Training goes to its match with no versus screen (`$92b6`).
    #[test]
    fn training_has_no_versus_screen() {
        let mut ms = game(GameType::Training);
        ms.show_versus();
        assert!(ms.card.is_none());
    }

    /// The keys down from now on.
    fn press(ms: &mut MatchState, keys: &[Key]) {
        ms.pads.poll(|k| keys.contains(&k), |_| false);
    }

    use disc_core::career::{CHAMPION, RATING_CAP, opponent_rating};
    use disc_core::{Mode, Outcome};

    /// The opponent of the tests' challenges: EAGLE, whose AI table the
    /// committed traces were recorded against.
    const CHALLENGED: u8 = 15;

    /// The first character's game of `kind`.
    fn setup(kind: GameType) -> Setup {
        Setup {
            kind,
            seats: [0, 0],
            opponent: CHALLENGED,
        }
    }

    fn game(kind: GameType) -> MatchState {
        MatchState::new(Session::default(), setup(kind))
    }

    /// Tick until the match has a result. The longest clock is five minutes.
    fn play_out(ms: &mut MatchState) -> Outcome {
        for _ in 0..20_000 {
            if let Some(outcome) = ms.cur.result() {
                return outcome;
            }
            ms.step_tick();
        }
        panic!("no result: {:?}", ms.cur.match_record);
    }

    /// The opponent takes a lethal hit (`$111c4` marks them down); the
    /// simulation does the rest.
    fn knock_out_opponent(ms: &mut MatchState) {
        ms.cur.players[1].down = true;
    }

    /// Fire on the screen that is up, then the fade out.
    fn leave_card(ms: &mut MatchState) {
        let colours = [0x0777; 16];
        ms.card_vbl(true, &colours);
        for _ in 0..100 {
            ms.card_vbl(false, &colours);
        }
        assert!(ms.card.is_none());
    }

    /// The winner's screen or victory picture that is up.
    fn shown_result(ms: &MatchState) -> front::View {
        assert_eq!(ms.phase, Phase::Result);
        ms.card.as_ref().expect("a screen").show.view()
    }

    fn winner(who: Ranked, points: u16, kind: GameType) -> front::View {
        front::View::Winner {
            face: front::Face { who, points },
            kind,
        }
    }

    /// Play the match to its result, then the wipe.
    fn finish_match(ms: &mut MatchState) -> Phase {
        play_out(ms);
        for _ in 0..WIPE_VBLS {
            ms.step_tick();
        }
        ms.phase
    }

    /// Win the current match and go on to the next, which follows with no
    /// screen of its own but its versus screen, left with fire.
    fn win_and_go_on(ms: &mut MatchState) {
        knock_out_opponent(ms);
        assert_eq!(finish_match(ms), Phase::Playing);
        assert!(ms.last.won && ms.last.next.is_some(), "{:?}", ms.last);
        assert_eq!(ms.cur.result(), None);
        leave_card(ms);
    }

    /// A match dissolves in before it is played (`$12126`), after the versus
    /// screen where there is one; the frame counter runs through it and seeds
    /// the match.
    #[test]
    fn a_match_is_seeded_after_its_opening_dissolve() {
        let colours = [0x0777; 16];
        for kind in [GameType::Training, GameType::Championship] {
            let mut ms = game(kind);
            ms.begin();
            if ms.card.is_some() {
                leave_card(&mut ms);
            }
            assert!(ms.opening.is_some(), "{kind:?}");
            let start = ms.session.vbl;
            let frame = ms.cur.frame;
            for _ in 1..transition::IN_VBLS {
                ms.vbl(&colours);
                assert_eq!(ms.cur.frame, frame);
            }
            ms.vbl(&colours);
            assert!(ms.opening.is_none());
            assert_eq!(ms.cur.frame, start + u32::from(transition::IN_VBLS));
            // The match runs from here.
            for _ in 0..10 {
                ms.vbl(&colours);
            }
            assert!(ms.cur.frame > start + u32::from(transition::IN_VBLS));
        }
    }

    /// Between the matches of a game the versus screen waits for fire
    /// (`$93fa`), however long, and no match runs behind it. A press while it
    /// fades in is not lost.
    #[test]
    fn the_next_match_waits_for_fire_on_the_versus_screen() {
        let colours = [0x0777; 16];
        for kind in [GameType::Tournament, GameType::Championship] {
            let mut ms = game(kind);
            knock_out_opponent(&mut ms);
            assert_eq!(finish_match(&mut ms), Phase::Playing);
            let frame = ms.cur.frame;
            for _ in 0..1000 {
                ms.step_tick();
                ms.card_vbl(false, &colours);
            }
            assert!(ms.card.is_some(), "{kind:?}");
            assert_eq!(ms.cur.frame, frame);
            leave_card(&mut ms);
            assert_eq!(ms.cur.frame, ms.session.vbl);

            // Fire on the first VBL of the fade in.
            ms.show_versus();
            ms.card_vbl(true, &colours);
            for _ in 0..100 {
                ms.card_vbl(false, &colours);
            }
            assert!(ms.card.is_none(), "{kind:?}");
        }
    }

    /// The rating rule of a won match (`$117dc`, game-modes "Rating changes"),
    /// for a player below the cap.
    fn won_over(rating: u16, opponent: u8, on_time: bool) -> u16 {
        let theirs = opponent_rating(opponent).expect("a roster opponent");
        if theirs <= rating {
            return rating;
        }
        (rating + (theirs >> if on_time { 3 } else { 2 })).min(RATING_CAP)
    }

    /// Fire and LEFT on player 1's pad launches a disc through `disc-core`'s
    /// own release, once the entrance is over. The disc is given by hand:
    /// player 1 starts a challenge with none.
    #[test]
    fn player_one_throws_from_the_pad() {
        let mut ms = game(GameType::Training);
        for _ in 0..100 {
            ms.step_tick();
        }
        ms.cur.players[0].disc_cap = 1;
        ms.cur.players[0].discs_out = 0;
        press(&mut ms, &[Key::Left, Key::Space]);
        ms.step_tick();
        assert!(matches!(ms.cur.players[0].state_index, 15 | 16));
        press(&mut ms, &[Key::Left]);
        for _ in 0..16 {
            ms.step_tick();
        }
        assert_eq!(ms.cur.players[0].discs_out, 1);
        let thrown: Vec<_> = ms
            .cur
            .discs
            .iter()
            .filter(|d| d.simulated() && d.aim == disc_core::PlayerId::One)
            .collect();
        assert_eq!(thrown.len(), 1);
        assert!(thrown[0].vel_x < 0 && thrown[0].dir_kind > 0);
    }

    /// An idle player 1 loses a whole challenge: the opponent walks and throws
    /// by its own decisions, the simulation ends the match, the winner's screen
    /// names the opponent and the rating stays.
    #[test]
    fn a_challenge_is_played_to_its_end() {
        let mut ms = game(GameType::Challenge);
        assert_eq!(ms.cur.match_record.opponent, CHALLENGED);
        let start_x = ms.cur.players[1].world_x;
        let (mut moved, mut thrown) = (false, 0);
        for _ in 0..20_000 {
            if ms.cur.result().is_some() {
                break;
            }
            let before = ms.cur.players[1].discs_out;
            ms.step_tick();
            moved |= ms.cur.players[1].world_x != start_x;
            thrown += usize::from(ms.cur.players[1].discs_out > before);
        }
        assert!(moved, "the opponent never walked");
        assert!(thrown >= 2, "the opponent threw {thrown} disc(s)");
        assert_eq!(ms.cur.result(), Some(Outcome::Winner(PlayerId::Two)));
        assert_eq!(finish_match(&mut ms), Phase::Result);
        let eagle = Ranked::Opponent(CHALLENGED);
        let theirs = opponent_rating(CHALLENGED).expect("a roster opponent");
        assert_eq!(
            shown_result(&ms),
            winner(eagle, theirs, GameType::Challenge)
        );
        // The screen waits for fire, and Escape is not fire.
        for _ in 0..1000 {
            ms.card_vbl(false, &[0x0777; 16]);
        }
        ms.escape();
        assert_eq!(ms.phase, Phase::Result);
        leave_card(&mut ms);
        assert_eq!(ms.phase, Phase::Menu);
        assert_eq!(ms.session.career.game, None);
        assert_eq!(ms.session.career.ratings[0], 0);
    }

    /// An idle player 1 loses from every start value of the frame counter
    /// tried, well before the clock of five minutes runs out.
    #[test]
    fn an_unattended_challenge_match_reaches_game_over() {
        let budget = 50 * 120; // two minutes at 50 Hz
        let result_within_budget = |vbl: u32| {
            let session = Session {
                vbl,
                ..Session::default()
            };
            let mut ms = MatchState::new(session, setup(GameType::Challenge));
            for _ in 0..budget {
                ms.step_tick();
                if ms.cur.result().is_some() {
                    break;
                }
            }
            ms.cur.result()
        };
        let stuck: Vec<u32> = (0..64)
            .filter(|&v| result_within_budget(v).is_none())
            .collect();
        assert!(
            stuck.is_empty(),
            "no result within {budget} ticks: {stuck:?}"
        );
    }

    #[test]
    fn a_tournament_of_four_is_played_to_its_end() {
        let mut ms = game(GameType::Tournament);
        let mut opponents = Vec::new();
        let mut rating = 0;
        for n in 1..=3 {
            assert_eq!(ms.session.career.game.map(|g| g.match_number), Some(n));
            opponents.push(ms.cur.match_record.opponent);
            win_and_go_on(&mut ms);
            rating = won_over(rating, opponents[opponents.len() - 1], false);
            assert_eq!(ms.session.career.ratings[0], rating);
        }
        opponents.push(ms.cur.match_record.opponent);
        rating = won_over(rating, opponents[3], false);
        knock_out_opponent(&mut ms);
        assert_eq!(finish_match(&mut ms), Phase::Result);
        assert_eq!(
            shown_result(&ms),
            winner(Ranked::Player(0), rating + 1000, GameType::Tournament)
        );
        // $118c4.
        assert_eq!(ms.session.career.ratings[0], rating + 1000);
        let mut distinct = opponents.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), 4, "{opponents:?}");
    }

    #[test]
    fn a_championship_of_fifteen_is_played_to_its_end() {
        let mut ms = game(GameType::Championship);
        for opponent in 1..15 {
            assert_eq!(ms.cur.match_record.opponent, opponent);
            win_and_go_on(&mut ms);
        }
        assert_eq!(ms.cur.match_record.opponent, 15);
        knock_out_opponent(&mut ms);
        assert_eq!(finish_match(&mut ms), Phase::Result);
        assert_eq!(shown_result(&ms), front::View::Victory);
        assert_eq!(ms.session.career.ratings[0], CHAMPION);
        leave_card(&mut ms);
        assert_eq!(ms.phase, Phase::Menu);
    }

    /// A tournament or championship match lost ends the game.
    #[test]
    fn a_lost_match_ends_a_knockout() {
        for kind in [GameType::Tournament, GameType::Championship] {
            let mut ms = game(kind);
            win_and_go_on(&mut ms);
            let theirs = ms.cur.match_record.opponent;
            assert_eq!(finish_match(&mut ms), Phase::Result);
            let points = opponent_rating(theirs).expect("a roster opponent");
            assert_eq!(
                shown_result(&ms),
                winner(Ranked::Opponent(theirs), points, kind)
            );
            assert_eq!(ms.session.career.game, None);
        }
    }

    /// The three stages run by themselves, on the clock of one minute, and no
    /// screen follows the third.
    #[test]
    fn the_three_training_stages_are_played_to_their_end() {
        let mut ms = game(GameType::Training);
        let mut stages = Vec::new();
        for _ in 0..3 {
            assert_eq!(ms.cur.match_record.mode, Mode::Training);
            stages.push(ms.cur.match_record.opponent);
            finish_match(&mut ms);
            assert!(ms.card.is_none(), "training shows no screen");
        }
        assert_eq!(stages, [16, 17, 18]);
        assert_eq!(ms.phase, Phase::Menu);
    }

    /// Escape abandons: nothing is applied and the game is over (`$97d0`,
    /// `$11782`). Not while paused: then it does nothing.
    #[test]
    fn escape_abandons_the_game() {
        let mut ms = game(GameType::Championship);
        win_and_go_on(&mut ms);
        let rating = ms.session.career.ratings[0];
        ms.toggle_pause();
        ms.step_tick();
        ms.escape();
        for _ in 0..200 {
            ms.step_tick();
        }
        assert!(ms.cur.match_record.paused);
        ms.toggle_pause();
        for _ in 0..200 {
            ms.step_tick();
        }
        assert_eq!(ms.cur.result(), None, "Escape is forgotten");
        ms.escape();
        assert_eq!(finish_match(&mut ms), Phase::Menu);
        assert_eq!(ms.cur.result(), Some(Outcome::Abandoned));
        assert_eq!(ms.session.career.game, None);
        assert_eq!(ms.session.career.ratings[0], rating);
    }

    /// The pause stops the clock and the fighters; the frame counter runs on.
    #[test]
    fn pause_stops_the_match() {
        let mut ms = game(GameType::Challenge);
        for _ in 0..200 {
            ms.step_tick();
        }
        ms.toggle_pause();
        ms.step_tick();
        let paused = ms.cur.clone();
        for _ in 0..500 {
            ms.step_tick();
        }
        assert_eq!(ms.cur.match_record.clock, paused.match_record.clock);
        assert_eq!(ms.cur.players, paused.players);
        assert_eq!(ms.session.vbl, paused.frame + 500);
        ms.toggle_pause();
        for _ in 0..100 {
            ms.step_tick();
        }
        assert_ne!(ms.cur.match_record.clock, paused.match_record.clock);
    }

    /// The frame counter carries over, so the next match draws its own numbers.
    #[test]
    fn the_frame_counter_runs_on_into_the_next_match() {
        let mut ms = game(GameType::Championship);
        win_and_go_on(&mut ms);
        assert!(ms.cur.frame > u32::from(WIPE_VBLS));
        assert_eq!(ms.cur.rng, ms.cur.frame as u8);
    }

    /// The menus' choice is what is played: the character's rating and the
    /// named opponent reach the match.
    #[test]
    fn the_chosen_character_and_opponent_are_played() {
        use menu::Button::{Fire, Right};
        let mut session = Session::default();
        session.career.ratings[1] = 300;
        let mut menu = Menu::new(true);
        // YEYE, CONTINUE, CHALLENGE, and eight along from EAGLE: DOUGH.
        let mut presses = vec![Fire, Right, Fire, Fire, Right, Fire];
        presses.extend([Right; 8]);
        presses.push(Fire);
        let chosen: Vec<Setup> = presses
            .into_iter()
            .filter_map(|b| menu.press(b, &mut session.career))
            .collect();
        let ms = MatchState::new(session, chosen[0]);
        assert_eq!(ms.cur.match_record.opponent, 7);
        let game = ms.session.career.game.expect("a game in progress");
        assert_eq!(game.seats[0], 1);
        assert_eq!(ms.session.career.config().map(|c| c.strength[0]), Some(300));
    }

    /// Two players, chosen as the menus would: both sides move from their own
    /// keys, as two joysticks would move them, and after a match the keys
    /// change sides with the players.
    #[test]
    fn a_two_player_series_is_played_from_both_key_maps() {
        let joy = |dir| Input {
            dir,
            fire_held: false,
        };
        let mut ms = MatchState::new(
            Session::default(),
            Setup {
                kind: GameType::TwoPlayers,
                seats: [0, 1],
                opponent: 0,
            },
        );
        assert_eq!(ms.cur.match_record.mode, Mode::TwoPlayers);
        assert!(ms.cur.opponent.is_none(), "player two is a human");

        // With `A` and the right arrow held, the first side's byte and the
        // second's: `A` is the player who started on the first side.
        let unswapped = [joy(DirBits::LEFT), joy(DirBits::RIGHT)];
        let swapped = [joy(DirBits::RIGHT), joy(DirBits::LEFT)];
        for (number, bytes) in [unswapped, swapped, unswapped].into_iter().enumerate() {
            let game = ms.session.career.game.expect("the series goes on");
            assert_eq!(game.swapped, number % 2 == 1);
            // The entrance heeds no input.
            press(&mut ms, &[]);
            for _ in 0..100 {
                ms.step_tick();
            }
            let mut sticks = ms.cur.clone();
            let start = ms.cur.players;
            press(&mut ms, &[Key::A, Key::Right]);
            for _ in 0..12 {
                ms.step_tick();
                sticks.tick(bytes);
                assert_eq!(ms.cur, sticks, "match {number}");
            }
            let moved = [0, 1].map(|i| ms.cur.players[i].world_x - start[i].world_x);
            assert!(moved[0] != 0 && moved[1] != 0, "{moved:?}");
            // The first side wins every match, so the wins are shared.
            win_and_go_on(&mut ms);
        }
    }

    /// The records of `tests/fixtures/series.ndjson`: every state of a series
    /// of up to eight matches, chained through `$11976`.
    fn series_records() -> Vec<serde_json::Value> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/series.ndjson"
        );
        std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
            .collect()
    }

    /// The record for match `played` of the state `after` (the original's words
    /// after the call before), with the result `won` (the first side's).
    fn series_record<'a>(
        records: &'a [serde_json::Value],
        state: &serde_json::Value,
        played: usize,
        won: bool,
        escaped: bool,
    ) -> &'a serde_json::Value {
        records
            .iter()
            .find(|r| {
                ["series", "swapped", "side_one"]
                    .iter()
                    .all(|&k| r[k] == state[k])
                    && r["played"] == played
                    && (r["won"] != 0) == won
                    && (r["escaped"] != 0) == escaped
            })
            .unwrap_or_else(|| panic!("no record: {state} {played} {won} {escaped}"))
    }

    /// The joystick bytes the first and second side get from port 1's left
    /// (`A`) and port 0's right (the right arrow).
    fn sticks(ms: &mut MatchState) -> [DirBits; 2] {
        ms.pads
            .set_swapped(ms.session.career.game.is_some_and(|g| g.swapped));
        press(ms, &[Key::A, Key::Right]);
        let bytes = ms.pads.take();
        press(ms, &[]);
        ms.pads.take();
        bytes.map(|b| b.dir)
    }

    /// MACDO against YEYE, the matches won by `order` (0 MACDO, 1 YEYE), then
    /// abandoned if `escape`. Every match is checked against the original's
    /// record: who is on which side, which port each side follows, the wins,
    /// and whom the result names.
    fn play_series(records: &[serde_json::Value], order: &[usize], escape: bool) {
        const NAMES: [&str; 2] = ["MACDO", "YEYE"];
        let what = format!("{order:?} escape {escape}");
        let mut ms = MatchState::new(
            Session::default(),
            Setup {
                kind: GameType::TwoPlayers,
                seats: [0, 1],
                opponent: 0,
            },
        );
        let mut state = serde_json::json!({
            "series": [0, 0], "swapped": 0, "side_one": "MACDO"
        });
        let results = order.iter().map(|&p| Some(p)).chain(escape.then_some(None));
        for (played, winner) in results.enumerate() {
            let swapped = state["swapped"] != 0;
            // Port 1 is MACDO's in every match ($10ed4).
            let side_one = NAMES
                .iter()
                .position(|&n| state["side_one"] == n)
                .expect("a name");
            assert_eq!(
                character_name(usize::from(ms.seats[0])),
                Some(NAMES[side_one]),
                "{what}"
            );
            assert_eq!(usize::from(ms.seats[1]), 1 - side_one, "{what}");
            assert_eq!(
                sticks(&mut ms),
                if swapped {
                    [DirBits::RIGHT, DirBits::LEFT]
                } else {
                    [DirBits::LEFT, DirBits::RIGHT]
                },
                "{what} match {played}"
            );
            // Port 1's player is on the side their character is on.
            assert_eq!(side_one == 1, swapped, "{what} match {played}");

            let won = winner.is_some_and(|p| p == side_one);
            match winner {
                Some(_) => ms.cur.players[usize::from(won)].down = true,
                None => ms.escape(),
            }
            let record = series_record(records, &state, played, won, winner.is_none());
            let phase = finish_match(&mut ms);
            let step = ms.last;
            if phase == Phase::Playing {
                leave_card(&mut ms);
            }
            state = record["out"].clone();
            assert_eq!(step.next.is_some(), record["next_match"] == true, "{what}");
            assert_eq!(step.screen.is_some(), record["screen"] == true, "{what}");
            if step.next.is_some() {
                let game = ms.session.career.game.expect("the series goes on");
                assert_eq!(serde_json::json!(game.wins), state["series"], "{what}");
                assert_eq!(game.swapped, state["swapped"] != 0, "{what}");
                assert_eq!(phase, Phase::Playing, "{what}");
            } else {
                assert_eq!(ms.session.career.game, None, "{what}");
                // $9496: the screen shows $6d18's character if $6cad, else
                // $6d96's, after the seats are restored.
                assert_eq!(state["side_one"], "MACDO", "{what}");
                let shown = NAMES[usize::from(record["out_won"] == 0)];
                assert_eq!(step.won, record["out_won"] != 0, "{what}");
                assert_eq!(phase, Phase::Result, "{what}");
                let front::View::Winner { face, kind } = shown_result(&ms) else {
                    panic!("{what}")
                };
                assert_eq!((face.who.name(), kind), (shown, GameType::TwoPlayers));
            }
            assert_eq!(ms.session.career.ratings, [0; 8], "{what}");
        }
    }

    /// Every order of wins up to the end of a series, for series of up to
    /// eight matches, and every one of those abandoned before its end.
    #[test]
    fn every_order_of_wins_plays_the_originals_series() {
        let records = series_records();
        let (mut ended, mut level, mut abandoned) = (0, 0, 0);
        let mut open = vec![Vec::<usize>::new()];
        while let Some(order) = open.pop() {
            let lead = order.iter().map(|&p| 1 - 2 * p as i32).sum::<i32>();
            if lead.abs() == 2 {
                play_series(&records, &order, false);
                ended += 1;
            } else if order.len() < 8 {
                play_series(&records, &order, true);
                abandoned += 1;
                for p in 0..2 {
                    open.push([&order[..], &[p]].concat());
                }
            } else {
                play_series(&records, &order, false);
                level += 1;
            }
        }
        // Two, four, eight and sixteen endings after 2, 4, 6 and 8 matches.
        assert_eq!((ended, level, abandoned), (30, 16, 45));
    }

    use menu::Page;

    /// The keys down from now on, those not down before as new presses.
    fn hold(menus: &mut Menus, before: &[Key], keys: &[Key]) {
        menus.poll(
            |k| keys.contains(&k),
            |k| keys.contains(&k) && !before.contains(&k),
        );
    }

    /// `$6c58` as a number.
    fn byte(input: Input) -> u64 {
        u64::from(input.dir.0) | u64::from(input.fire_held) << 7
    }

    /// The menus take the steps the original's do from the same joystick, one
    /// bit a VBL, and leave the same bits (`menu_reports.ndjson`: Hatari,
    /// port 1).
    #[test]
    fn the_menus_step_as_the_original_does_per_report() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/menu_reports.ndjson"
        );
        let records = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut menus = Menus::new(Menu::new(true), Session::default());
        let mut held = Vec::new();
        let mut steps = 0;
        for line in records.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let keys: Vec<Key> = record["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| match k.as_str() {
                    Some("Up") => Key::Up,
                    Some("Down") => Key::Down,
                    Some("Left") => Key::Left,
                    Some("Right") => Key::Right,
                    Some("Fire") => Key::Space,
                    other => panic!("{other:?}"),
                })
                .collect();
            hold(&mut menus, &held, &keys);
            held = keys;
            let mut got = Vec::new();
            for _ in 0..120 {
                let page = menus.menu.page();
                if let Some(button) = menus.menu.take_button(&mut menus.pads) {
                    let kind = match page {
                        Page::Character { .. } | Page::Opponent => "grid",
                        _ => "row",
                    };
                    let name = format!("{kind}_{button:?}").to_lowercase();
                    let left = byte(menus.pads.ports()[menus.menu.joystick()]);
                    got.push(serde_json::json!([name, left]));
                    assert_eq!(menus.menu.press(button, &mut menus.session.career), None);
                }
            }
            steps += got.len();
            assert_eq!(serde_json::Value::from(got), record["hits"], "{record}");
        }
        assert_eq!(steps, 14);
    }

    /// Press the keys for `ticks` VBLs, then release them.
    fn tap(menus: &mut Menus, keys: &[Key], ticks: u32) -> Option<Setup> {
        hold(menus, &[], keys);
        let mut chosen = None;
        for _ in 0..ticks {
            chosen = chosen.or(menus.step_tick());
        }
        hold(menus, keys, &[]);
        chosen.or(menus.step_tick())
    }

    /// Every page but the opponents': the first player chooses with port 1,
    /// the second only with port 0 (`$8fde`, `$9016`), and a held direction is
    /// one step on each.
    #[test]
    fn the_second_selection_is_read_from_port_zero() {
        let mut session = Session::default();
        session.career.ratings[2] = 100;
        let mut menus = Menus::new(Menu::new(true), session);
        let at = |m: &Menus| (m.menu.page(), m.menu.cursor());
        // Port 0 does not work the first player's pages.
        tap(&mut menus, &[Key::Semicolon], 50);
        assert_eq!(
            at(&menus),
            (Page::PlayerCount, 1),
            "no map is chosen yet: either works port 1"
        );
        tap(&mut menus, &[Key::S], 50);
        assert_eq!(at(&menus), (Page::Character { seat: 0 }, 0));
        tap(&mut menus, &[Key::D], 100);
        assert_eq!(at(&menus), (Page::Character { seat: 0 }, 1));
        tap(&mut menus, &[Key::S], 50);
        assert_eq!(at(&menus), (Page::Character { seat: 1 }, 0));
        // Player one's keys do nothing now.
        for key in [Key::D, Key::X, Key::S] {
            tap(&mut menus, &[key], 50);
            assert_eq!(at(&menus), (Page::Character { seat: 1 }, 0), "{key:?}");
        }
        tap(&mut menus, &[Key::Semicolon], 100);
        assert_eq!(at(&menus), (Page::Character { seat: 1 }, 2), "past YEYE");
        tap(&mut menus, &[Key::Enter], 50);
        assert_eq!(at(&menus), (Page::KeepRating { seat: 1 }, 0));
        tap(&mut menus, &[Key::D], 50);
        assert_eq!(at(&menus), (Page::KeepRating { seat: 1 }, 0));
        let setup = tap(&mut menus, &[Key::Enter], 50).expect("both chosen");
        assert_eq!((setup.kind, setup.seats), (GameType::TwoPlayers, [1, 2]));
    }

    /// The opponent grid, and Escape, which only the game types take.
    #[test]
    fn the_opponent_grid_steps_once_and_escape_leaves_the_game_types() {
        let mut menus = Menus::new(Menu::new(true), Session::default());
        for keys in [[Key::Space], [Key::Space]] {
            tap(&mut menus, &keys, 10);
        }
        assert_eq!(menus.menu.page(), Page::GameType);
        menus.escape = true;
        menus.step_tick();
        assert_eq!(menus.menu.page(), Page::Credits);
        // Any key leaves them.
        menus.escape = true;
        menus.step_tick();
        assert_eq!(menus.menu.page(), Page::PlayerCount);
        for keys in [[Key::Space], [Key::Space], [Key::Right], [Key::Space]] {
            tap(&mut menus, &keys, 10);
        }
        assert_eq!(
            (menus.menu.page(), menus.menu.cursor()),
            (Page::Opponent, 0)
        );
        tap(&mut menus, &[Key::Right], 200);
        assert_eq!(
            (menus.menu.page(), menus.menu.cursor()),
            (Page::Opponent, 1)
        );
        menus.escape = true;
        menus.step_tick();
        assert_eq!(menus.menu.page(), Page::Opponent);
    }

    /// `tests/fixtures/credits_sampling.ndjson`: what the original makes of a
    /// key or fire pressed (and released) at given VBLs from the first card's
    /// first step. A tap during the dissolve is never seen.
    #[test]
    fn the_credits_look_at_the_controls_when_the_original_does() {
        const CASES: &str = include_str!("../../../tests/fixtures/credits_sampling.ndjson");
        let colours = [0; 16];
        let mut checked = 0;
        for line in CASES.lines() {
            let field = |name: &str| {
                let at = line.find(&format!("\"{name}\":"))? + name.len() + 3;
                let rest = &line[at..];
                Some(&rest[..rest.find([',', '}'])?])
            };
            let number = |name| field(name).and_then(|v| v.parse::<u32>().ok());
            let down = number("down").expect("a press");
            let up = number("up");
            let fire = field("device") == Some("\"fire\"");
            let left_at = number("left_at");
            assert_eq!(left_at.is_some(), field("result") == Some("\"left\""));

            let mut menus = Menus::new(Menu::credits(true), Session::default());
            while !(menus.show.card_vbls() == 0 && !menus.show.fading()) {
                menus.shown_tick(&colours);
            }
            let mut left = None;
            for vbl in 0..=215 {
                let keys: &[Key] = if fire { &[Key::Enter] } else { &[] };
                if vbl == down {
                    hold(&mut menus, keys, keys);
                    if !fire {
                        menus.keyboard(true, false, false);
                    }
                }
                if Some(vbl) == up {
                    hold(&mut menus, &[], &[]);
                    if !fire {
                        menus.keyboard(false, true, false);
                    }
                }
                menus.shown_tick(&colours);
                if menus.menu.page() != Page::Credits {
                    left = Some(vbl);
                    break;
                }
            }
            match left_at {
                // The original notes the exit at the look that saw it, up to
                // one VBL after the input arrived.
                Some(at) => assert!(
                    left.is_some_and(|l| l <= at && l + 1 >= at),
                    "{line}: {left:?}"
                ),
                None => assert_eq!(left, None, "{line}"),
            }
            checked += 1;
        }
        assert_eq!(checked, 6);
    }

    /// `tests/fixtures/credits_held.ndjson`: what is still held as the title is
    /// left, or from a card to the menu after it. The credits read the fire and
    /// leave it in the byte, so the menu takes it too unless it has gone up.
    #[test]
    fn a_fire_held_past_the_credits_chooses_on_the_menu() {
        const CASES: &str = include_str!("../../../tests/fixtures/credits_held.ndjson");
        // Colours that take the whole fade to go.
        let colours = [0x777; 16];
        let mut checked = 0;
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let fire = record["device"] == "fire";
            let keys: &[Key] = if fire { &[Key::Enter] } else { &[Key::Space] };
            let length = record["held_vbls"].as_u64();

            let mut menus = Menus::new(Menu::credits(true), Session::default());
            if record["pressed"] == "title" {
                // A press at the title is over, or not, when the card comes.
                if length.is_none() {
                    menus.leave_title(|k| keys.contains(&k));
                    hold(&mut menus, keys, keys);
                } else {
                    menus.leave_title(|_| false);
                }
            }
            while !menus.show.card_held() {
                menus.shown_tick(&colours);
            }
            if record["pressed"] == "hold" {
                hold(&mut menus, &[], keys);
                if !fire {
                    menus.keyboard(true, false, false);
                }
            }
            for vbl in 0..600 {
                if length == Some(vbl) && record["pressed"] == "hold" {
                    hold(&mut menus, keys, &[]);
                }
                menus.shown_tick(&colours);
            }
            let then = match menus.menu.page() {
                Page::Credits => None,
                Page::PlayerCount => Some("player_count"),
                Page::Character { seat: 0 } => Some("characters"),
                page => panic!("{line}: {page:?}"),
            };
            assert_eq!(record["then"].as_str(), then, "{line}");
            checked += 1;
        }
        assert_eq!(checked, 6);
    }

    /// `tests/fixtures/result_fire.ndjson` (Hatari): a joystick held or let go
    /// from the end of a one player match, and which screen follows.
    #[test]
    fn a_fire_held_from_a_one_player_match_goes_where_the_original_s_does() {
        const CASES: &str = include_str!("../../../tests/fixtures/result_fire.ndjson");
        let colours = [0x777; 16];
        let mut checked = 0;
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let case = record["case"].as_str().expect("a case");
            let events: Vec<&str> = record["events"]
                .as_array()
                .expect("events")
                .iter()
                .map(|e| e[0].as_str().expect("a name"))
                .collect();
            let seen = |name: &str| events.contains(&name);
            // The VBLs from one event to a later one, in the first run.
            let between = |from: &str, to: &str| {
                let at = |name| events.iter().position(|e| *e == name).expect(name);
                let vbl = |i: usize| record["vbls"][0][i].as_i64().expect("a count");
                vbl(at(to)) - vbl(at(from))
            };

            let kind = [
                GameType::Training,
                GameType::Challenge,
                GameType::Tournament,
                GameType::Championship,
            ][record["type"].as_u64().expect("a type") as usize];
            // The match's joystick is the manual's second map. The other one
            // is joystick 2, which the menus are given by their ports.
            let keys: Vec<Key> = record["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| match k.as_str() {
                    Some("Fire") => Key::Enter,
                    Some("Fire0") => Key::S,
                    Some("Right") => Key::Right,
                    other => panic!("{other:?}"),
                })
                .collect();
            let joy2 = keys.contains(&Key::S);
            let released = record["released"] == true;
            let ended = record["ended"].as_str().expect("an ending");

            let mut ms = game(kind);
            // The matches before the one recorded.
            let before = match (ended, kind) {
                ("victory", _) => 14,
                ("last", _) => 2,
                _ => 0,
            };
            for _ in 0..before {
                knock_out_opponent(&mut ms);
                assert_eq!(finish_match(&mut ms), Phase::Playing);
                if ms.card.is_some() {
                    leave_card(&mut ms);
                }
            }
            let mut down: Vec<Key> = Vec::new();
            if record["pressed_on"] == "match" {
                press(&mut ms, &keys);
                ms.step_tick();
                down = keys.clone();
                if released {
                    down.clear();
                    press(&mut ms, &down);
                    ms.step_tick();
                }
            }
            match ended {
                "escape" => ms.escape(),
                "loss" => ms.cur.players[0].down = true,
                _ => knock_out_opponent(&mut ms),
            }
            finish_match(&mut ms);

            // The screen between, where there is one.
            let screen = seen("result") || seen("victory") || seen("versus");
            assert_eq!(ms.card.is_some(), screen, "{case}");
            if screen {
                let waits = record["pressed_on"] == "result";
                let mut vbls = 0;
                while ms.card.is_some() && vbls < 1000 {
                    let new = waits && vbls == 60;
                    if new {
                        down = keys.clone();
                    } else if waits && released && vbls == 68 {
                        down.clear();
                    }
                    ms.poll_card(|k| down.contains(&k), |k| new && keys.contains(&k));
                    ms.card_vbl(false, &colours);
                    vbls += 1;
                }
                let left = !seen("versus") || seen("versus_leaving");
                assert_eq!(ms.card.is_none(), left, "{case}");
                if !waits && left {
                    // No new press: it goes as soon as its fade in is over.
                    let original = if seen("versus") {
                        // Black at the end of the same 24 VBL fade out.
                        between("versus", "versus_leaving") + 24
                    } else {
                        between("result", "result_left")
                    };
                    assert!((original - vbls).abs() <= 3, "{case}: {vbls}, {original}");
                }
            }

            if !seen("game_types") {
                // The next match, straight or past its versus screen. The
                // original's byte still holds the fire there.
                assert_eq!(ms.phase, Phase::Playing, "{case}");
                if seen("match") {
                    assert!(ms.pads.fire_still_set(|k| down.contains(&k)), "{case}");
                }
                checked += 1;
                continue;
            }
            assert_eq!(ms.phase, Phase::Menu, "{case}");
            let mut menus = ms.menus_after(|k| down.contains(&k));
            assert_eq!(menus.menu.page(), Page::GameType, "{case}");
            // The floppy's black, where a result screen came first: how long
            // `result_pause.ndjson` recorded it, the floppy at its own speed
            // (this file's recordings had Hatari's fast one).
            let black = if seen("result") {
                floppy_black("result")
            } else if seen("victory") {
                floppy_black("victory")
            } else {
                0..=0
            };
            let (mut chosen, mut first) = (None, None);
            for vbl in 1..600 {
                if joy2 {
                    menus.pads.poll_ports(&[], &[Key::Enter]);
                } else {
                    menus.poll(|k| down.contains(&k), |_| false);
                }
                chosen = chosen.or(menus.shown_tick(&colours));
                let moved = menus.chosen.is_some() || menus.menu.page() != Page::GameType;
                if moved && first.is_none() {
                    first = Some(vbl);
                }
                if chosen.is_some() {
                    break;
                }
            }
            if seen("game_types_chosen") {
                // At the first look, or one bit a look with a direction held.
                let looks = between("game_types", "game_types_chosen");
                // After the black, or with none at once; a direction held
                // with the fire takes its own look first.
                let (from, to) = if black == (0..=0) {
                    (1, looks.max(1) + 1)
                } else {
                    (*black.start(), black.end() + looks - 1)
                };
                assert!(
                    first.is_some_and(|f| (from..=to).contains(&f)),
                    "{case}: {first:?}, {from}..={to}"
                );
                if seen("opponents") {
                    assert_eq!(chosen, None, "{case}");
                    assert_eq!(menus.menu.page(), Page::Opponent, "{case}");
                } else {
                    assert_eq!(chosen.map(|s| s.kind), Some(GameType::Training), "{case}");
                }
            } else {
                assert_eq!((chosen, first), (None, None), "{case}");
            }
            checked += 1;
        }
        assert_eq!(checked, 16);
    }

    /// The VBLs `result_pause.ndjson` has from a result screen black to the
    /// next screen's fade in, over its boots: after the winner's screen or the
    /// victory picture of a one player game (`screen`), or after a `"series"`.
    fn floppy_black(screen: &str) -> std::ops::RangeInclusive<i64> {
        const CASES: &str = include_str!("../../../tests/fixtures/result_pause.ndjson");
        let mut seen = Vec::new();
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let events = record["events"].as_array().expect("events");
            let at = |name: &str| events.iter().position(|e| e[0] == name);
            let next = if screen == "series" {
                at("credits_fade")
            } else {
                at("game_types_fade")
            };
            let black = match screen {
                "victory" => at("victory_left"),
                "series" => at("result_left").filter(|_| record["game"] == "two"),
                _ => at("result_left").filter(|_| record["game"] != "two"),
            };
            let (Some(black), Some(next)) = (black, next) else {
                continue;
            };
            for run in record["vbls"].as_array().expect("boots") {
                let vbl = |i: usize| run[i].as_i64().expect("a count");
                seen.push(vbl(next) - vbl(black));
            }
        }
        *seen.iter().min().expect("recorded")..=*seen.iter().max().expect("recorded")
    }

    /// `tests/fixtures/result_pause.ndjson` (Hatari, the floppy at its own
    /// speed): after a result screen the screen stays black, then the next one
    /// reads the controls. A fire let go in the black is not taken, one down at
    /// the end of it is.
    #[test]
    fn the_black_after_a_result_screen_is_the_floppy_s() {
        const CASES: &str = include_str!("../../../tests/fixtures/result_pause.ndjson");
        let colours = [0x777; 16];
        let mut checked = 0;
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let case = record["case"].as_str().expect("a case");
            let events = record["events"].as_array().expect("events");
            let at = |name: &str| events.iter().position(|e| e[0] == name);
            let two = record["game"] == "two";
            let kind = match record["game"].as_str().expect("a game") {
                "two" => GameType::TwoPlayers,
                "championship" => GameType::Championship,
                "training" => GameType::Training,
                _ => GameType::Challenge,
            };
            let ended = record["ended"].as_str().expect("an ending");
            // The versus screens between matches have no result screen.
            if ended == "round" || (kind == GameType::Championship && ended == "win") {
                continue;
            }
            let mut ms = if two {
                let mut chosen = setup(kind);
                chosen.seats = [0, 1];
                MatchState::new(Session::default(), chosen)
            } else {
                game(kind)
            };
            match ended {
                "escape" => ms.escape(),
                "loss" => ms.cur.players[0].down = true,
                "victory" => {
                    for _ in 0..14 {
                        win_and_go_on(&mut ms);
                    }
                    knock_out_opponent(&mut ms);
                }
                "last" => {
                    for _ in 0..2 {
                        knock_out_opponent(&mut ms);
                        finish_match(&mut ms);
                    }
                    knock_out_opponent(&mut ms);
                }
                _ => knock_out_opponent(&mut ms),
            }
            finish_match(&mut ms);
            if two {
                // The sides are exchanged: the same player wins again.
                leave_card(&mut ms);
                ms.cur.players[0].down = true;
                finish_match(&mut ms);
            }

            if record["stick"].is_null() {
                // No result screen: left as it was, with no black, though the
                // original has one here too.
                assert_eq!(ms.menus_after(|_| false).load, 0, "{case}");
                checked += 1;
                continue;
            }
            // Fire leaves the screen; from there it is as the record says.
            let fire = Key::Enter;
            let mut down = vec![fire];
            ms.poll_card(|k| down.contains(&k), |k| k == fire);
            if record["stick"] == "press" {
                down.clear();
            }
            while ms.card.is_some() {
                ms.card_frame(|k| down.contains(&k), |_| false, 1, &colours);
            }
            let mut menus = ms.menus_after(|k| down.contains(&k));
            let black = at("result_left")
                .or_else(|| at("victory_left"))
                .expect("black");
            // The joystick's changes in the black, in the first boot's VBLs.
            let changes: Vec<(i64, bool)> = (black + 1..events.len())
                .filter(|&i| events[i][0] == "report")
                .map(|i| {
                    let vbl = |i: usize| record["vbls"][0][i].as_i64().expect("a count");
                    (vbl(i) - vbl(black), events[i][1].as_u64() == Some(0x80))
                })
                .collect();
            let range = floppy_black(match ended {
                "victory" => "victory",
                _ if two => "series",
                _ => "result",
            });
            let mut read = None;
            for vbl in 1..1000 {
                for &(when, held) in &changes {
                    if when == vbl {
                        down = if held { vec![fire] } else { Vec::new() };
                    }
                }
                menus.poll(|k| down.contains(&k), |_| false);
                assert_eq!(menus.shown_tick(&colours), None, "{case}");
                if menus.load == 0 {
                    read.get_or_insert(vbl);
                    if two && menus.show.card_held() {
                        // The credits' first look, after their own fade and
                        // dissolve.
                        let looks: Vec<i64> = record["vbls"]
                            .as_array()
                            .expect("boots")
                            .iter()
                            .map(|run| {
                                let vbl = |i: usize| run[i].as_i64().expect("a count");
                                vbl(events.len() - 1) - vbl(black)
                            })
                            .collect();
                        let from = *looks.iter().min().expect("a boot");
                        let to = *looks.iter().max().expect("a boot");
                        assert!((from..=to).contains(&vbl), "{case}: {vbl}, {from}..={to}");
                        menus.poll(|k| down.contains(&k), |_| false);
                        menus.shown_tick(&colours);
                        break;
                    }
                    if !two {
                        break;
                    }
                } else {
                    assert_eq!(menus.menu.page(), menus_page(two), "{case}");
                }
            }
            let read: i64 = read.expect("the black ends");
            assert!(range.contains(&read), "{case}: {read}, {range:?}");

            // Down at the first read, it is taken.
            let taken = events[events.len() - 1][1].as_u64() == Some(0x80);
            let moved = menus.chosen.is_some() || menus.menu.page() != menus_page(two);
            assert_eq!(moved, taken, "{case}");
            checked += 1;
        }
        assert_eq!(checked, 9);
    }

    /// The page a game's menus open on.
    fn menus_page(two: bool) -> Page {
        if two { Page::Credits } else { Page::GameType }
    }

    /// `tests/fixtures/versus_fire.ndjson` (Hatari): the fire that leaves a
    /// versus screen reached from the menus, in the match's first iterations.
    /// The screen leaves it set, so the match reads it unless it has gone up.
    #[test]
    fn the_fire_that_leaves_a_versus_screen_is_the_match_s_as_the_original_s_is() {
        const CASES: &str = include_str!("../../../tests/fixtures/versus_fire.ndjson");
        let colours = [0x777; 16];
        let mut checked = 0;
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let case = record["case"].as_str().expect("a case");
            let two = record["two"] == true;
            // A lone player has the manual's second map, the first of two
            // players the first; the other map is joystick 2.
            let keys: Vec<Key> = record["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| match (k.as_str(), two) {
                    (Some("Fire"), false) | (Some("Fire0"), true) => Key::Enter,
                    (Some("Fire"), true) | (Some("Fire0"), false) => Key::S,
                    (Some("Left"), false) => Key::Left,
                    other => panic!("{other:?}"),
                })
                .collect();
            let released = record["released"] == true;

            let mut ms = if two {
                let mut chosen = setup(GameType::TwoPlayers);
                chosen.seats = [0, 1];
                MatchState::new(Session::default(), chosen)
            } else {
                game(GameType::Challenge)
            };
            // As the menus hand over, their fire still down and then up; the
            // screen is pressed anew.
            ms.begin();
            let menus = [if two { Key::S } else { Key::Enter }];
            ms.pads.settle(|k| menus.contains(&k));
            let mut down: Vec<Key> = Vec::new();
            let mut vbl = 0;
            while ms.card.is_some() {
                let new = vbl == 60;
                if new {
                    down = keys.clone();
                } else if released && vbl == 68 {
                    down.clear();
                }
                ms.card_frame(
                    |k| down.contains(&k),
                    |k| new && keys.contains(&k),
                    1,
                    &colours,
                );
                vbl += 1;
                assert!(vbl < 1000, "{case}: the screen stays");
            }
            while ms.opening.is_some() {
                ms.pads.poll(|k| down.contains(&k), |_| false);
                ms.vbl(&colours);
            }

            // The first iterations: port 1's byte, port 0's where a player
            // has it, and player one.
            let mut seen: Vec<(u64, u64, i64, i64, i64)> = Vec::new();
            let mut changed = Vec::new();
            for tick in 1..=120 {
                ms.pads.poll(|k| down.contains(&k), |_| false);
                ms.step_tick();
                let [one, other] = ms.pads.ports();
                let p1 = &ms.cur.players[0];
                let row = (
                    byte(one),
                    byte(other),
                    i64::from(p1.world_x),
                    i64::from(p1.world_y),
                    i64::from(p1.state_index),
                );
                if seen.last() != Some(&row) {
                    seen.push(row);
                    changed.push(tick);
                }
            }
            let number = |v: &serde_json::Value| v.as_i64().expect("a number");
            let original: Vec<_> = record["events"]
                .as_array()
                .expect("events")
                .iter()
                .filter(|e| e[0] == "pass")
                .map(|e| {
                    (
                        e[1].as_u64().expect("a byte"),
                        if two {
                            e[2].as_u64().expect("a byte")
                        } else {
                            0
                        },
                        number(&e[3][0]),
                        number(&e[3][1]),
                        number(&e[3][2]),
                    )
                })
                .collect();
            assert_eq!(seen, original, "{case}");
            // Player one's entrance ends when the original's does.
            for (tick, at) in changed
                .iter()
                .zip(record["iterations"][0].as_array().expect("n"))
            {
                assert!((tick - number(at)).abs() <= 2, "{case}: {tick}, {at}");
            }
            checked += 1;
        }
        assert_eq!(checked, 8);
    }

    /// A fire the match used up is no longer in the byte, however long the
    /// button stays down, until the controller reports again (the latch,
    /// `input_latch*.ndjson`; the screens' test of it is code-read).
    #[test]
    fn a_fire_the_match_took_waits_on_the_result_and_the_menus() {
        let mut ms = game(GameType::Challenge);
        press(&mut ms, &[Key::Enter]);
        ms.pads.take();
        ms.pads.used(PlayerId::One);
        knock_out_opponent(&mut ms);
        assert_eq!(finish_match(&mut ms), Phase::Result);
        for _ in 0..200 {
            ms.poll_card(|k| k == Key::Enter, |_| false);
            ms.card_vbl(false, &[0x777; 16]);
        }
        assert!(ms.card.is_some());
        let mut menus = ms.menus_after(|k| k == Key::Enter);
        for _ in 0..50 {
            menus.poll(|k| k == Key::Enter, |_| false);
            assert_eq!(menus.step_tick(), None);
        }
        assert_eq!(menus.menu.page(), Page::GameType);
    }

    /// `tests/fixtures/joy2_held.ndjson` (Hatari, a joystick in each port):
    /// a fire held past the title, the credits or a two player result. The
    /// credits read either joystick; the player count reads joystick 1 alone,
    /// and joystick 2's fire waits for the second player's grid, which takes
    /// it. Joystick 2 alone is given by [`Controllers::poll_ports`]: from the
    /// keyboard, port 1 takes both maps.
    #[test]
    fn a_held_fire_passes_the_credits_as_the_original_s_does() {
        const CASES: &str = include_str!("../../../tests/fixtures/joy2_held.ndjson");
        let colours = [0x777; 16];
        let mut checked = Vec::new();
        for line in CASES.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let case = record["case"].as_str().expect("a case").to_string();
            let two = Setup {
                kind: GameType::TwoPlayers,
                seats: [0, 1],
                opponent: 1,
            };
            // Joystick 1 is player one's keys, which only port 1 has.
            let (one, mut other): (&[Key], &[Key]) = match case.as_str() {
                "result_joy1" => (&[Key::S], &[]),
                "hold" => (&[], &[]),
                _ => (&[], &[Key::Enter]),
            };
            let menu = if case.starts_with("result") {
                Menu::after(two, true)
            } else {
                Menu::credits(true)
            };
            let mut menus = Menus::new(menu, Session::default());
            menus.pads.poll_ports(one, other);
            while !menus.show.card_held() {
                menus.shown_tick(&colours);
            }
            if case == "hold" {
                other = &[Key::Enter];
                menus.pads.poll_ports(&[], other);
            }
            for _ in 0..600 {
                menus.shown_tick(&colours);
            }
            assert_eq!(record["card0_left"], true);
            let then = match menus.menu.page() {
                Page::PlayerCount => "player_count",
                Page::Character { seat: 0 } => "characters",
                page => panic!("{line}: {page:?}"),
            };
            assert_eq!(record["then"].as_str(), Some(then), "{line}");

            if record["second_grid_takes_the_held_fire"] == true {
                let to_the_grid = |one: &[Key], menus: &mut Menus| {
                    menus.pads.poll_ports(one, other);
                    menus.step_tick();
                    menus.pads.poll_ports(&[], other);
                    menus.step_tick();
                };
                // TWO PLAYERS, then the first character.
                to_the_grid(&[Key::D], &mut menus);
                to_the_grid(&[Key::S], &mut menus);
                assert_eq!(menus.menu.page(), Page::Character { seat: 0 });
                menus.pads.poll_ports(&[Key::S], other);
                menus.step_tick();
                assert_eq!(menus.menu.page(), Page::Character { seat: 1 });
                // No new report: the fire held since the credits takes it,
                // and both characters are chosen.
                let chosen = menus.step_tick().map(|s| s.kind);
                assert_eq!(chosen, Some(GameType::TwoPlayers), "{line}");
            }
            checked.push(case);
        }
        assert_eq!(checked, ["title", "hold", "result_joy1", "result_joy2"]);
    }

    /// A fire taken as read ([`Controllers::settle`]) chooses nothing until it
    /// goes up.
    #[test]
    fn a_key_held_as_the_menus_open_is_not_a_report() {
        let mut menus = Menus::new(Menu::new(true), Session::default());
        menus.pads.settle(|k| k == Key::Space);
        hold(&mut menus, &[Key::Space], &[Key::Space]);
        for _ in 0..50 {
            menus.step_tick();
        }
        assert_eq!(menus.menu.page(), Page::PlayerCount);
        hold(&mut menus, &[Key::Space], &[]);
        menus.step_tick();
        tap(&mut menus, &[Key::Space], 10);
        assert_eq!(menus.menu.page(), Page::Character { seat: 0 });
    }

    /// `$9514`, `$951c`: either joystick's fire leaves a result.
    #[test]
    fn either_fire_leaves_a_result() {
        for key in [Key::S, Key::Enter, Key::KeypadEnter, Key::Space] {
            assert!(Controllers::either_fire(|k| k == key), "{key:?}");
        }
        assert!(!Controllers::either_fire(|k| k == Key::Right));
    }
}
