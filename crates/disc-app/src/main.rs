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
//! without opening a window ([`dump`]).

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

use std::mem;

use disc_core::career::{GameType, Step, character_name};
use disc_core::{Event, GameState, Input, MatchConfig};
use macroquad::prelude::*;

use audio::Sfx;
use backdrop::Backdrop;
use controls::Controllers;
use flow::{BANNER_VBLS, Session, WIPE_VBLS};
use frame::{Fade, LineColours};
use front::show::Show as FrontShow;
use gfx::{Art, SpriteAtlas};
use menu::{Menu, Page, Setup};
use opening::{Movie, Show};
use screen::Canvas;
use status::{Name, StatusArt};
use tiles::TileArt;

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
    /// It has a result; this many VBLs of the original's screen wipe are left
    /// before the result is applied.
    Wipe(u8),
    /// The result is applied and shown. With a next match, `hold` counts down
    /// to it; without one, the player dismisses it.
    Banner { step: Step, hold: u16 },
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
    /// A match began since the drawing last looked, so it opens from black.
    opened: bool,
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
    /// The versus screen, while it is up.
    versus: Option<FrontShow>,
}

impl MatchState {
    /// The game the menus chose.
    fn new(mut session: Session, setup: Setup) -> Self {
        let config = session.start(setup).expect("a game the menus offer");
        let cur = GameState::new_match_after(config, session.vbl, &session.career.carried);
        let names = match_names(&session, setup, &cur);
        MatchState {
            config,
            versus: None,
            seats: session.career.game.map_or(setup.seats, |g| g.seats),
            names,
            status: StatusArt::default(),
            prev: cur.clone(),
            cur,
            session,
            setup,
            phase: Phase::Playing,
            opened: true,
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
                    self.phase = Phase::Wipe(WIPE_VBLS);
                }
            }
            Phase::Wipe(left) => {
                self.idle_vbl();
                if left > 1 {
                    self.phase = Phase::Wipe(left - 1);
                } else {
                    self.apply_result();
                }
            }
            Phase::Banner { step, hold } => {
                self.idle_vbl();
                if let Some(config) = step.next {
                    if hold > 1 {
                        self.phase = Phase::Banner {
                            step,
                            hold: hold - 1,
                        };
                    } else {
                        self.open(config);
                    }
                }
            }
            Phase::Menu => {}
        }
        self.session.vbl = self.cur.frame;
    }

    /// A tick after the match loop was left: only the frame counter moves.
    fn idle_vbl(&mut self) {
        self.cur.tick([Input::default(); 2]);
    }

    /// `$11782`: update ratings and the game, and decide what follows. The
    /// original shows no screen after training or an abandoned match, so
    /// neither does this.
    fn apply_result(&mut self) {
        self.session.career.keep(&self.cur);
        let step = self.session.finish(&self.cur).unwrap_or_default();
        self.phase = if step.next.is_none() && step.screen.is_none() {
            Phase::Menu
        } else {
            Phase::Banner {
                step,
                hold: BANNER_VBLS,
            }
        };
    }

    /// Set up the next match of the game.
    fn open(&mut self, config: MatchConfig) {
        self.config = config;
        self.cur = GameState::new_match_after(config, self.cur.frame, &self.session.career.carried);
        self.seats = self.session.career.game.map_or(self.seats, |g| g.seats);
        self.names = match_names(&self.session, self.setup, &self.cur);
        self.prev = self.cur.clone();
        self.phase = Phase::Playing;
        self.opened = true;
    }

    /// Show the versus screen, if this match has one, before it is played.
    fn show_versus(&mut self) {
        self.versus = front::versus_view(&self.session.career, self.cur.match_record.opponent)
            .map(FrontShow::new);
    }

    /// One VBL of the versus screen, which `fire` on either joystick leaves.
    /// The frame counter runs on, and the match is set up from where it has got
    /// to, as the original seeds it after the screen (`$968a`).
    fn versus_vbl(&mut self, fire: bool, colours: &LineColours) {
        let Some(show) = &mut self.versus else { return };
        self.session.vbl = self.session.vbl.wrapping_add(1);
        let wanted = (!fire && !show.leaving())
            .then(|| front::versus_view(&self.session.career, self.cur.match_record.opponent))
            .flatten();
        if show.vbl(wanted, colours) {
            self.versus = None;
            self.cur = GameState::new_match_after(
                self.config,
                self.session.vbl,
                &self.session.career.carried,
            );
            self.prev = self.cur.clone();
        }
    }

    /// Escape. In a match this is the original's abandon key; between matches
    /// it gives up the rest of the game, after applying a result already won
    /// or lost.
    fn escape(&mut self) {
        match self.phase {
            Phase::Playing => {
                self.cur.set_paused(false);
                self.cur.abandon();
            }
            Phase::Wipe(_) => {
                self.apply_result();
                self.leave();
            }
            Phase::Banner { .. } | Phase::Menu => self.leave(),
        }
    }

    /// The result's line.
    fn result_text(&self, step: &Step) -> String {
        let series = (self.setup.kind == GameType::TwoPlayers).then_some(hud::Series {
            sides: self.seats,
            starters: self.setup.seats,
        });
        hud::banner(&self.cur.match_record, step, series.as_ref())
    }

    /// Fire on a result with no next match: back to the menu.
    fn dismiss(&mut self) {
        if matches!(self.phase, Phase::Banner { step, .. } if step.next.is_none()) {
            self.leave();
        }
    }

    fn leave(&mut self) {
        self.session.career.game = None;
        self.phase = Phase::Menu;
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

/// Draws the latest tick: the native frame, enlarged, and over it the front
/// end's own text: the game, the keys and the banners.
fn draw_match(ms: &MatchState, canvas: &Canvas, backdrop: &Backdrop, opening: &Fade) {
    let cur = &ms.cur;
    let frame = compose::match_frame(
        cur,
        backdrop,
        &ms.sprites,
        &ms.gfx,
        Some(opening),
        (&ms.status, ms.names),
    );
    canvas.show(&frame);

    let record = &cur.match_record;
    // Not the original's: which game this is. Kept off the status display.
    draw_text(
        hud::title_line(
            ms.session.career.game.as_ref(),
            ms.setup.kind,
            record.opponent,
        ),
        12.0,
        screen_height() - 26.0,
        16.0,
        GRAY,
    );
    let keys = ms
        .setup
        .seats
        .map(|c| character_name(usize::from(c)).unwrap_or("?"));
    draw_text(ms.pads.help(keys), 12.0, screen_height() - 10.0, 14.0, GRAY);
    let banner = match ms.phase {
        Phase::Banner { step, .. } => Some(ms.result_text(&step)),
        // Nothing is drawn over a paused match (`$1208a`).
        _ => None,
    };
    if let Some(banner) = banner {
        let w = measure_text(&banner, None, 24, 1.0).width;
        draw_rectangle(
            screen_width() * 0.5 - w * 0.5 - 10.0,
            screen_height() * 0.5 - 20.0,
            w + 20.0,
            40.0,
            Color::new(0.0, 0.0, 0.0, 0.7),
        );
        draw_text(
            banner,
            screen_width() * 0.5 - w * 0.5,
            screen_height() * 0.5 + 6.0,
            24.0,
            WHITE,
        );
    }
}

/// The menus between two games, worked by the two joystick ports.
struct Menus {
    menu: Menu,
    session: Session,
    clock: Clock,
    pads: Controllers,
    /// Escape was pressed since the last tick.
    escape: bool,
    /// The screen on show, its fade and its animation.
    show: FrontShow,
    /// The game chosen, while its last screen fades out.
    chosen: Option<Setup>,
}

impl Menus {
    fn new(menu: Menu, session: Session) -> Self {
        Menus {
            show: FrontShow::new(front::menu_view(&menu, &session.career)),
            chosen: None,
            menu,
            session,
            clock: Clock::default(),
            pads: Controllers::menus(),
            escape: false,
        }
    }

    /// One VBL: the frame counter runs and the menu takes one step at most.
    /// Returns the game to play once everything is chosen.
    fn step_tick(&mut self) -> Option<Setup> {
        self.session.vbl = self.session.vbl.wrapping_add(1);
        let escape = mem::take(&mut self.escape);
        self.menu
            .vbl(&mut self.pads, escape, &mut self.session.career)
    }

    /// One VBL as it is shown: [`Menus::step_tick`] between the fades. No
    /// control is read while a screen fades out, nor by the credits except
    /// while a card is held. Returns the game to play once its screen is black.
    fn shown_tick(&mut self, colours: &LineColours) -> Option<Setup> {
        let deaf = self.chosen.is_some()
            || self.show.leaving()
            || (self.menu.page() == Page::Credits && !self.show.card_held());
        if deaf {
            self.session.vbl = self.session.vbl.wrapping_add(1);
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
    Ok(Assets {
        image,
        art,
        backdrops,
        movie,
        front,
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
    audio::run_silent_without_a_device();
    let window = Conf {
        window_title: "Disc (1990, Loriciel) -- disc-core front end".into(),
        // Three times the ST's 320x200.
        window_width: 960,
        window_height: 600,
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
    // The fade in of the match being shown; the game waits for it, as the
    // original opens a match before its main loop runs.
    let mut opening = Fade::from_black();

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
        ms.show_versus();
        ms.opened = false;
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
                    if show.vbl(&assets.movie, skip) {
                        let menus = Menus::new(Menu::credits(true), *session);
                        next_screen = Some(Screen::Menu(Box::new(menus)));
                        break;
                    }
                }
                canvas.show(show.picture(&assets.movie));
            }
            Screen::Menu(menus) => {
                menus
                    .pads
                    .poll(|k| is_key_down(k.code()), |k| is_key_pressed(k.code()));
                menus.escape |= is_key_pressed(KeyCode::Escape)
                    // Any key leaves the credits (`$9568`).
                    || (menus.menu.page() == Page::Credits && get_last_key_pressed().is_some());
                for _ in 0..menus.clock.feed(f64::from(get_frame_time())) {
                    if let Some(setup) = menus.shown_tick(&assets.front.colours) {
                        next_screen = Some(start(menus.session, setup));
                        break;
                    }
                }
                let picture = assets.front.draw(&menus.show.view());
                canvas.show(&menus.show.faded(picture));
            }
            Screen::Match(ms) if ms.versus.is_some() => {
                // Either fire, as the versus screen waits for it (`$93fa`).
                let fire = Controllers::either_fire(|k| is_key_pressed(k.code()));
                let mut fire = fire;
                for _ in 0..ms.clock.feed(f64::from(get_frame_time())) {
                    ms.versus_vbl(mem::take(&mut fire), &assets.front.colours);
                }
                if let Some(show) = &ms.versus {
                    let picture = assets.front.draw(&show.view());
                    canvas.show(&show.faded(picture));
                } else {
                    // The keys held now are not the match's first report.
                    ms.pads.settle(|k| is_key_down(k.code()));
                    opening = Fade::from_black();
                }
            }
            Screen::Match(ms) => {
                ms.pads
                    .poll(|k| is_key_down(k.code()), |k| is_key_pressed(k.code()));
                if is_key_pressed(KeyCode::Escape) {
                    ms.escape();
                }
                if Controllers::either_fire(|k| is_key_pressed(k.code())) {
                    ms.dismiss();
                }
                if is_key_pressed(KeyCode::Tab) && ms.phase == Phase::Playing {
                    ms.toggle_pause();
                }
                if is_key_pressed(KeyCode::R) {
                    next_screen = Some(start(ms.session, ms.setup));
                } else {
                    if mem::take(&mut ms.opened) {
                        opening = Fade::from_black();
                        ms.show_versus();
                        if ms.versus.is_some() {
                            continue;
                        }
                    }
                    let opponent = usize::from(ms.cur.match_record.opponent);
                    let backdrop = &assets.backdrops[opponent - 1];
                    for _ in 0..ms.clock.feed(f64::from(get_frame_time())) {
                        if opening.running() {
                            opening.vbl(&backdrop.table);
                        } else {
                            ms.step_tick();
                        }
                    }
                    draw_match(ms, &canvas, backdrop, &opening);
                    if ms.phase == Phase::Menu {
                        let after = Menu::after(ms.setup, true);
                        next_screen = Some(Screen::Menu(Box::new(Menus::new(after, ms.session))));
                    }
                }
            }
        }
        if let Some(mut s) = next_screen {
            // A key still held is not a new report to what opens.
            let down = |k: controls::Key| is_key_down(k.code());
            match &mut s {
                Screen::Menu(menus) => menus.pads.settle(down),
                Screen::Match(ms) => ms.pads.settle(down),
                Screen::Opening { .. } => {}
            }
            screen = s;
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            ms.versus_vbl(false, &colours);
        }
        assert!(ms.versus.is_some(), "the screen waits for fire");
        ms.versus_vbl(true, &colours);
        for _ in 0..40 {
            ms.versus_vbl(false, &colours);
        }
        assert!(ms.versus.is_none());
        assert!(ms.cur.frame > menus.session.vbl + 100);
        assert_eq!(ms.cur.frame, ms.session.vbl);
        assert_eq!(ms.cur.match_record.opponent, 14);
    }

    /// Training goes to its match with no versus screen (`$92b6`).
    #[test]
    fn training_has_no_versus_screen() {
        let mut ms = game(GameType::Training);
        ms.show_versus();
        assert!(ms.versus.is_none());
    }

    /// The keys down from now on.
    fn press(ms: &mut MatchState, keys: &[Key]) {
        ms.pads.poll(|k| keys.contains(&k), |_| false);
    }

    use disc_core::career::{CHAMPION, RATING_CAP, Screen as AfterScreen, opponent_rating};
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

    /// Play the match to its result, then the wipe.
    fn finish_match(ms: &mut MatchState) -> Phase {
        play_out(ms);
        for _ in 0..WIPE_VBLS {
            ms.step_tick();
        }
        ms.phase
    }

    /// Win the current match and go on to the next, which the result shows for
    /// a while first.
    fn win_and_go_on(ms: &mut MatchState) {
        knock_out_opponent(ms);
        let Phase::Banner { step, .. } = finish_match(ms) else {
            panic!("{:?}", ms.phase)
        };
        assert!(step.won && step.next.is_some(), "{step:?}");
        for _ in 0..BANNER_VBLS {
            ms.step_tick();
        }
        assert_eq!(ms.phase, Phase::Playing);
        assert_eq!(ms.cur.result(), None);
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
    /// by its own decisions, the simulation ends the match, the result screen
    /// is the only thing left and the rating stays.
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
        let Phase::Banner { step, .. } = finish_match(&mut ms) else {
            panic!("{:?}", ms.phase)
        };
        assert_eq!(
            (step.next, step.screen),
            (None, Some(AfterScreen::AfterGame))
        );
        assert!(!step.won);
        // The result waits for the player.
        for _ in 0..1000 {
            ms.step_tick();
        }
        assert!(matches!(ms.phase, Phase::Banner { .. }));
        ms.dismiss();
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
        let Phase::Banner { step, .. } = finish_match(&mut ms) else {
            panic!("{:?}", ms.phase)
        };
        assert_eq!(
            (step.next, step.screen),
            (None, Some(AfterScreen::AfterGame))
        );
        assert!(step.won);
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
        let Phase::Banner { step, .. } = finish_match(&mut ms) else {
            panic!("{:?}", ms.phase)
        };
        assert_eq!((step.next, step.screen), (None, Some(AfterScreen::Victory)));
        assert_eq!(ms.session.career.ratings[0], CHAMPION);
    }

    /// A tournament or championship match lost ends the game.
    #[test]
    fn a_lost_match_ends_a_knockout() {
        for kind in [GameType::Tournament, GameType::Championship] {
            let mut ms = game(kind);
            win_and_go_on(&mut ms);
            let Phase::Banner { step, .. } = finish_match(&mut ms) else {
                panic!("{:?}", ms.phase)
            };
            assert_eq!((step.next, step.won), (None, false), "{kind:?}");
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
            for _ in 0..BANNER_VBLS {
                ms.step_tick();
            }
        }
        assert_eq!(stages, [16, 17, 18]);
        assert_eq!(ms.phase, Phase::Menu);
    }

    /// Escape abandons: nothing is applied and the game is over (`$97d0`,
    /// `$11782`). Paused or not.
    #[test]
    fn escape_abandons_the_game() {
        let mut ms = game(GameType::Championship);
        win_and_go_on(&mut ms);
        let rating = ms.session.career.ratings[0];
        ms.toggle_pause();
        ms.step_tick();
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
        assert!(ms.cur.frame > u32::from(WIPE_VBLS) + u32::from(BANNER_VBLS));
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
            let Phase::Banner { step, .. } = phase else {
                panic!("{what}: {phase:?}")
            };
            state = record["out"].clone();
            assert_eq!(step.next.is_some(), record["next_match"] == true, "{what}");
            assert_eq!(step.screen.is_some(), record["screen"] == true, "{what}");
            let text = ms.result_text(&step);
            if let Some(p) = winner {
                assert!(text.starts_with(&format!("{} WINS  ", NAMES[p])), "{text}");
            } else {
                assert!(text.starts_with("ABANDONED"), "{text}");
            }
            if step.next.is_some() {
                let game = ms.session.career.game.expect("the series goes on");
                assert_eq!(serde_json::json!(game.wins), state["series"], "{what}");
                assert_eq!(game.swapped, state["swapped"] != 0, "{what}");
                assert!(!text.contains("SERIES"), "{text}");
                for _ in 0..BANNER_VBLS {
                    ms.step_tick();
                }
                assert_eq!(ms.phase, Phase::Playing, "{what}");
            } else {
                assert_eq!(ms.session.career.game, None, "{what}");
                // $9496: the screen shows $6d18's character if $6cad, else
                // $6d96's, after the seats are restored.
                assert_eq!(state["side_one"], "MACDO", "{what}");
                let shown = NAMES[usize::from(record["out_won"] == 0)];
                assert_eq!(step.won, record["out_won"] != 0, "{what}");
                assert!(text.contains(&format!("{shown} WINS THE SERIES")), "{text}");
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
        menus.pads.poll(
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
        tap(&mut menus, &[Key::Space], 10);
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

    /// The fire that dismissed a result, still held, chooses nothing.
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
