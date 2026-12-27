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
//! itself ([`GameState::opponent`]). The app adds no behaviour of its own.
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
mod dump;
mod flow;
mod frame;
mod gfx;
mod hud;
mod marks;
mod menu;
mod menu_view;
mod players;
mod project;
mod screen;
mod tiles;

use std::mem;

#[cfg(test)]
use disc_core::career::GameType;
use disc_core::career::Step;
use disc_core::player::STATE_WON;
use disc_core::{DirBits, Event, FireLatch, GameState, Input, MatchConfig, PlayerId};
use macroquad::prelude::*;

use audio::{Cue, Sfx};
use backdrop::Backdrop;
use flow::{BANNER_VBLS, Session, WIPE_VBLS};
use frame::Fade;
use gfx::{Art, SpriteAtlas};
use menu::{Menu, Setup};
use screen::Canvas;
use tiles::{TileArt, WallHits};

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

/// Keyboard state for player 1, between render frames and ticks.
///
/// What the game reads is a [`FireLatch`], as on the ST: the keys report when
/// they change, a walk with no disc to throw uses fire up, and any change with
/// the key still down brings it back. A press that is over before a tick runs
/// still reaches one tick.
#[derive(Default)]
struct Pad {
    /// Direction bits as of the last poll.
    dir: DirBits,
    /// A key-down seen since the last tick consumed one.
    fire_pending: bool,
    /// Fire as of the last poll.
    fire_held: bool,
    /// The byte the simulation reads.
    latch: FireLatch,
}

impl Pad {
    /// Reads the keyboard. Called once per *render* frame.
    fn poll(&mut self) {
        let mut dir = DirBits::NONE;
        if is_key_down(KeyCode::Up) {
            dir = dir.or(DirBits::UP);
        }
        if is_key_down(KeyCode::Down) {
            dir = dir.or(DirBits::DOWN);
        }
        if is_key_down(KeyCode::Left) {
            dir = dir.or(DirBits::LEFT);
        }
        if is_key_down(KeyCode::Right) {
            dir = dir.or(DirBits::RIGHT);
        }
        self.dir = dir;

        // `is_key_pressed` is already the key-down edge; latch it so no press
        // is lost between ticks. Holding the key never sets it again.
        if is_key_pressed(KeyCode::Space) {
            self.fire_pending = true;
        }
        self.fire_held = is_key_down(KeyCode::Space);
    }

    /// One tick's input.
    ///
    /// Reads only fields [`Pad::poll`] set, so it stays callable outside the
    /// macroquad runtime -- which is what the tests below need.
    fn take(&mut self) -> Input {
        let pressed = mem::take(&mut self.fire_pending);
        let device = Input {
            dir: self.dir,
            fire_held: self.fire_held || pressed,
        };
        // A new press is a report even if the last tick saw the key down too.
        if pressed {
            self.latch.report(device);
        } else {
            self.latch.poll(device);
        }
        self.latch.byte()
    }
}

/// A two player match needs a second joystick (`input-devices`) and the series'
/// exchange of sides (`game-modes-and-progression` group 6).
const TWO_PLAYERS_AVAILABLE: bool = false;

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
/// predecessor for the sounds and wall flashes, the clock and player 1's pad.
struct MatchState {
    cur: GameState,
    prev: GameState,
    session: Session,
    /// What the menus chose.
    setup: Setup,
    phase: Phase,
    /// A match began since the drawing last looked, so it opens from black.
    opened: bool,
    clock: Clock,
    pad: Pad,
    /// The original `.SPL` samples, silent by default -- see [`Self::with_sfx`].
    sfx: Sfx,
    /// The original floors and walls, unloaded by default -- see
    /// [`Self::with_gfx`].
    gfx: TileArt,
    /// The far wall's recent hits, which only the drawing reads.
    wall_hits: WallHits,
    /// The original PLAYER01/ENEMY01 sprite textures, unloaded by default --
    /// see [`Self::with_sprites`].
    sprites: SpriteAtlas,
}

impl MatchState {
    /// The game the menus chose. A two player series is not offered, so every
    /// choice has a first match.
    fn new(mut session: Session, setup: Setup) -> Self {
        let config = session.start(setup).expect("a game the menus offer");
        let cur = GameState::new_match(config, session.vbl);
        MatchState {
            prev: cur.clone(),
            cur,
            session,
            setup,
            phase: Phase::Playing,
            opened: true,
            clock: Clock::default(),
            pad: Pad::default(),
            sfx: Sfx::default(),
            gfx: TileArt::default(),
            wall_hits: WallHits::default(),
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
    /// shape as [`Self::with_gfx`] and the same reason: every `#[cfg(test)]`
    /// call site keeps working against [`SpriteAtlas::default`]'s "unloaded,
    /// fall back to placeholder shapes" state.
    fn with_sprites(mut self, sprites: SpriteAtlas) -> Self {
        self.sprites = sprites;
        self
    }

    /// Advance exactly one 50 Hz tick.
    fn step_tick(&mut self) {
        self.sfx.tick();
        match self.phase {
            Phase::Playing => {
                self.prev = self.cur.clone();
                let p1 = self.pad.take();
                // The simulation decides for player 2 itself.
                let events = self.cur.tick([p1, Input::default()]);
                if events.contains(&Event::FireUsed {
                    player: PlayerId::One,
                }) {
                    self.pad.latch.used();
                }
                self.wall_hits
                    .observe(&self.prev.tiles_far, &self.cur.tiles_far, 1);
                let cues = events.iter().filter_map(audio::event_cue);
                for cue in cues.chain(audio::state_cues(&self.prev.players, &self.cur.players)) {
                    self.sfx.play(cue);
                }
                self.end_cues();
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

    /// The sounds of a match's end: a victory sequence starts (`$f144`,
    /// `$abf0`), time runs out (`$9792`).
    fn end_cues(&self) {
        for (i, who) in [PlayerId::One, PlayerId::Two].into_iter().enumerate() {
            if self.cur.players[i].state_index == STATE_WON
                && self.prev.players[i].state_index != STATE_WON
            {
                self.sfx.play(Cue::Victory(who));
            }
        }
        if self.cur.match_record.time_up && !self.prev.match_record.time_up {
            self.sfx.play(Cue::TimeUp);
        }
    }

    /// `$11782`: update ratings and the game, and decide what follows. The
    /// original shows no screen after training or an abandoned match, so
    /// neither does this.
    fn apply_result(&mut self) {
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
        self.cur = GameState::new_match(config, self.cur.frame);
        self.prev = self.cur.clone();
        self.wall_hits = WallHits::default();
        self.phase = Phase::Playing;
        self.opened = true;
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

    /// The `P` key.
    fn toggle_pause(&mut self) {
        self.cur.set_paused(!self.cur.match_record.paused);
    }
}

/// Draws the latest tick: the native frame, enlarged, and over it the front
/// end's own text (the original's status area is `match-hud-and-screens`').
fn draw_match(ms: &MatchState, canvas: &Canvas, backdrop: &Backdrop, opening: &Fade) {
    let cur = &ms.cur;
    let frame = compose::match_frame(
        cur,
        backdrop,
        &ms.sprites,
        &ms.gfx,
        &ms.wall_hits,
        Some(opening),
    );
    let at = canvas.show(&frame);

    let left = at.x + 12.0;
    let record = &cur.match_record;
    draw_text(
        hud::title_line(
            ms.session.career.game.as_ref(),
            ms.setup.kind,
            record.opponent,
        ),
        left,
        at.y + 20.0,
        20.0,
        LIGHTGRAY,
    );
    draw_text(hud::score_line(record), left, at.y + 40.0, 20.0, LIGHTGRAY);
    draw_text(
        format!(
            "discs out  P1 {}/{}   P2 {}/{}",
            cur.players[0].discs_out,
            cur.players[0].disc_cap,
            cur.players[1].discs_out,
            cur.players[1].disc_cap
        ),
        left,
        at.y + 58.0,
        16.0,
        GRAY,
    );
    for (i, player) in cur.players.iter().enumerate() {
        draw_text(
            hud::energy_line(i, player.energy),
            left,
            at.y + 74.0 + 16.0 * i as f32,
            14.0,
            LIGHTGRAY,
        );
    }
    draw_text(
        "arrows: move   space: fire   P: pause   R: restart   Esc: abandon",
        12.0,
        screen_height() - 10.0,
        14.0,
        GRAY,
    );
    let banner = match ms.phase {
        Phase::Banner { step, .. } => Some(hud::banner(record, &step)),
        _ if record.paused => Some("PAUSED".to_string()),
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

enum Screen {
    Menu {
        menu: Menu,
        session: Session,
        clock: Clock,
    },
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
    Ok(Assets {
        image,
        art,
        backdrops,
    })
}

fn exit_without_assets(err: &str) -> ! {
    eprintln!("disc-app: {err} (set DISCR_DSC to the path of the DSC disk image)");
    std::process::exit(1);
}

fn main() {
    let assets = load_assets(&disk_image_path()).unwrap_or_else(|err| exit_without_assets(&err));
    if let Some(request) = dump::Request::from_args(std::env::args().skip(1)) {
        let done = request.and_then(|r| r.write(&assets.art, &assets.backdrops));
        if let Err(err) = done {
            eprintln!("disc-app: {err}");
            std::process::exit(2);
        }
        return;
    }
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

    let canvas = Canvas::new();
    // The fade in of the match being shown; the game waits for it, as the
    // original opens a match before its main loop runs.
    let mut opening = Fade::from_black();

    let mut screen = Screen::Menu {
        menu: Menu::new(TWO_PLAYERS_AVAILABLE),
        session: Session::default(),
        clock: Clock::default(),
    };
    let start = |session, setup| {
        Screen::Match(Box::new(
            MatchState::new(session, setup)
                .with_sfx(sfx.clone())
                .with_gfx(gfx.clone())
                .with_sprites(sprites.clone()),
        ))
    };

    loop {
        let mut next_screen = None;
        match &mut screen {
            Screen::Menu {
                menu,
                session,
                clock,
            } => {
                session.vbl = session
                    .vbl
                    .wrapping_add(clock.feed(f64::from(get_frame_time())));
                for button in menu_view::pressed(menu) {
                    if let Some(setup) = menu.press(button, &mut session.career) {
                        next_screen = Some(start(*session, setup));
                        break;
                    }
                }
                menu_view::draw(menu, &session.career);
            }
            Screen::Match(ms) => {
                ms.pad.poll();
                if is_key_pressed(KeyCode::Escape) {
                    ms.escape();
                }
                if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
                    ms.dismiss();
                }
                if is_key_pressed(KeyCode::P) && ms.phase == Phase::Playing {
                    ms.toggle_pause();
                }
                if is_key_pressed(KeyCode::R) {
                    next_screen = Some(start(ms.session, ms.setup));
                } else {
                    if mem::take(&mut ms.opened) {
                        opening = Fade::from_black();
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
                        next_screen = Some(Screen::Menu {
                            menu: Menu::after(ms.setup, TWO_PLAYERS_AVAILABLE),
                            session: ms.session,
                            clock: Clock::default(),
                        });
                    }
                }
            }
        }
        if let Some(s) = next_screen {
            screen = s;
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The latch of `$6c58` (`input-devices`): a level until a walk uses it,
    /// back on any change, and a tap is not lost between ticks.
    #[test]
    fn fire_is_a_latch_until_a_walk_uses_it() {
        let mut pad = Pad {
            fire_held: true,
            fire_pending: true,
            ..Default::default()
        };
        assert!(pad.take().fire_held);
        assert!(pad.take().fire_held, "held stays held until used");
        pad.latch.used();
        assert!(!pad.take().fire_held, "no change, no report");
        pad.dir = DirBits::LEFT;
        assert!(pad.take().fire_held, "any change brings it back");
        pad.latch.used();
        pad.fire_pending = true;
        assert!(pad.take().fire_held, "and so does a new press");

        // Pressed and released before the tick: one tick sees it.
        pad.fire_held = false;
        pad.fire_pending = true;
        assert!(pad.take().fire_held);
        assert!(!pad.take().fire_held);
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
        ms.pad.dir = DirBits::RIGHT;
        for _ in 0..8 {
            ms.step_tick();
        }
        assert_eq!(ms.cur.players[0].state_index, 2, "walking right");
        ms.pad.fire_held = true;
        ms.pad.fire_pending = true;
        ms.step_tick();
        assert!(!ms.pad.latch.byte().fire_held);
    }

    #[test]
    fn a_stall_cannot_spiral() {
        let mut clock = Clock::default();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cap = (MAX_FRAME_SECS / TICK_SECS) as u32;
        assert_eq!(clock.feed(30.0), cap, "a 30 s stall owes at most the cap");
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
        ms.pad.dir = DirBits::LEFT;
        ms.pad.fire_held = true;
        ms.step_tick();
        assert!(matches!(ms.cur.players[0].state_index, 15 | 16));
        ms.pad.fire_held = false;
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
        assert_eq!(stuck, [], "no result within {budget} ticks");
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
        let mut menu = Menu::new(TWO_PLAYERS_AVAILABLE);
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
}
