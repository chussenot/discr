//! `disc-app` -- a playable macroquad front end over [`disc_core`].
//!
//! This crate owns **no game rules**. Everything here is clock, keyboard,
//! menu/round bookkeeping and drawing; movement, clamping, disc steering
//! and tile damage all live in `disc-core` (see `docs/state-schema.md`). If
//! something needed here is not exposed by `disc-core`, that is a contract
//! gap to be filed, not something to reimplement locally. Two exceptions,
//! both clearly labelled at their own definitions because `disc-core` itself
//! documents them as gaps it does not model:
//!
//! * [`round`] -- round/match bookkeeping. `disc-core::round`'s own module
//!   docs say round init, round-over and win/loss are "not modelled here";
//!   seeing a menu through to a match and a match through to game over
//!   (discr-13v item 1) has to happen somewhere, and core is explicit that it
//!   is not there.
//! * Player 2 is driven by the original opponent AI, which the simulation runs
//!   itself ([`GameState::opponent`]). The app adds no behaviour of its own.
//! * [`MatchState::serve_workaround`] -- a stand-in serve from when nothing
//!   advanced player 2's `anim_cursor` live. `disc-core` does now, and group 4
//!   of `live-opponent-animation` deletes the stand-in; see its own doc.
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
mod frame;
mod gfx;
mod hud;
mod round;
mod screen;
mod tiles;

use std::mem;

use disc_core::{DirBits, Event, GameState, Input, Opponent};
use macroquad::prelude::*;

use audio::{Cue, Sfx};
use backdrop::{Backdrop, opponent_for};
use frame::Fade;
use gfx::{Art, SpriteAtlas};
use round::{Match, Mode, Phase};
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

/// Keyboard state for player 1, latched between ticks.
///
/// Fire is an EDGE, mirroring the ST's `bclr #7,(a0)` at `$f606`/`$f81a`/
/// `$fb90`: it is true for exactly one tick per physical key press. The latch
/// is what makes that survive a render frame rate that differs from 50 Hz --
/// a press during a render frame that runs no tick is remembered, and a render
/// frame that runs three ticks spends the edge on the first of them only.
#[derive(Default)]
struct Pad {
    /// Direction bits as of the last poll; a level, not an edge.
    dir: DirBits,
    /// A key-down seen since the last tick consumed one.
    fire_pending: bool,
    /// Fire as of the last poll: a **level**, not an edge.
    ///
    /// The ST reads the bit both ways. The walk handlers consume it with `bclr`
    /// and so see an edge; `$c1b4 btst #$7,(a0)` in player 2's intercept wants
    /// it still held, so it sees a level. `Input` carries both.
    fire_held: bool,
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

    /// Consumes one tick's worth of input, clearing the fire edge.
    ///
    /// Reads only fields [`Pad::poll`] set, so it stays callable outside the
    /// macroquad runtime -- which is what the tests below need.
    fn take(&mut self) -> Input {
        let held = self.fire_held;
        Input {
            dir: self.dir,
            fire_edge: mem::take(&mut self.fire_pending),
            fire_held: held,
        }
    }
}

/// One playable match: simulation state (the opponent included), its
/// predecessor for interpolation, the clock, player 1's pad and the round/match
/// bookkeeping.
struct MatchState {
    cur: GameState,
    prev: GameState,
    clock: Clock,
    pad: Pad,
    m: Match,
    paused: bool,
    /// Ticks left before [`Self::serve_workaround`] will act again. See that
    /// method's docs.
    p2_serve_cooldown: u16,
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

/// Ticks between [`MatchState::serve_workaround`] attempts: a pacing choice
/// so a continuously-eligible AI does not fill all four disc slots in four
/// ticks. Not a decoded value -- roughly 4/5 of a second at 50 Hz.
const SERVE_COOLDOWN_TICKS: u16 = 40;

/// ST `$6c60`: which of the 15 roster opponents' rule tables player 2 plays
/// by. 15 is the table the committed traces were captured against.
const OPPONENT: u8 = 15;

impl MatchState {
    fn new(mode: Mode) -> Self {
        let mut gs = Match::fresh_round_state();
        gs.opponent = Some(Opponent::new(OPPONENT));
        gs.seed_rng();
        MatchState {
            cur: gs.clone(),
            prev: gs,
            clock: Clock::default(),
            pad: Pad::default(),
            m: Match::new(mode),
            paused: false,
            p2_serve_cooldown: 0,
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

    /// Stand in for the opponent's throw release.
    ///
    /// Written when nothing advanced player 2's `anim_cursor` outside a trace
    /// replay, so `GameState::update`'s gate on `disc::THROW_STATES` could not
    /// open. `disc-core` now computes the cursor; this still fires first, on
    /// the throw's first tick, and is to be deleted (`live-opponent-animation`
    /// group 4).
    ///
    /// This calls the exact same public `disc::serve` `GameState::update`
    /// calls, with the same standing-throw constants from
    /// `disc::THROW_STATES` (states 15/16, chosen by facing -- not the
    /// running smashes at 3/4, which wind up over several held frames this
    /// workaround does not attempt to reconstruct), and repeats the same two
    /// lines of bookkeeping `GameState::update` does on a successful serve
    /// (`state_index` to [`disc_core::disc::STATE_AFTER_THROW`],
    /// `discs_out` incremented). It calls `disc-core`'s own decoded function
    /// with `disc-core`'s own decoded constants; the only thing "worked
    /// around" is WHEN it fires, not what it does.
    ///
    /// Deliberately independent of the `Input` fed to `GameState::tick`:
    /// `movement` supplies only the sideways step / pop-up `disc::serve`
    /// itself reads off `Input::dir`, and `want_serve` is
    /// [`Self::p2_wants_to_throw`]: the AI's own fire press, seen once core
    /// has put player 2 in a standing-throw state.
    fn serve_workaround(&mut self, movement: Input, want_serve: bool) {
        if self.p2_serve_cooldown > 0 {
            self.p2_serve_cooldown -= 1;
            return;
        }
        let p2 = self.cur.players[1];
        if !want_serve || p2.discs_out >= p2.disc_cap {
            return;
        }
        // disc::THROW_STATES[2] is state 15, [3] is state 16 -- see that
        // constant's own table.
        let (_, step, sides) = if p2.facing == disc_core::FACING_LEFT {
            disc_core::disc::THROW_STATES[2]
        } else {
            disc_core::disc::THROW_STATES[3]
        };
        let (_, x_offset) = sides[disc_core::PlayerId::Two.index()];
        let mut scratch = Vec::new();
        let served = disc_core::disc::serve(
            &mut self.cur.discs,
            disc_core::PlayerId::Two,
            &p2,
            movement,
            x_offset,
            step,
            &mut scratch,
        );
        if served.is_some() {
            self.cur.players[1].state_index = disc_core::disc::STATE_AFTER_THROW;
            self.cur.players[1].discs_out += 1;
            self.p2_serve_cooldown = SERVE_COOLDOWN_TICKS;
            // Bypasses `disc-core`'s own event list (this calls `disc::serve`
            // directly, per this method's own doc) -- cue it here instead.
            self.sfx.play(Cue::Serve);
        }
    }

    /// The joystick the opponent held in the last pass (`$6da1`), as far as
    /// [`Self::serve_workaround`] reads it.
    fn p2_stick(&self) -> Input {
        let stick = self.cur.opponent.map_or(0, |o| o.stick);
        Input {
            dir: DirBits(stick & 0x0f),
            fire_edge: false,
            fire_held: stick & 0x80 != 0,
        }
    }

    /// The opponent is holding fire in one of its standing-throw states: the
    /// point at which the ST releases a disc once the wind-up animation reaches
    /// its release frame. [`Self::serve_workaround`] stands in for the release.
    fn p2_wants_to_throw(&self, input: Input) -> bool {
        input.fire_held && matches!(self.cur.players[1].state_index, 15 | 16)
    }

    /// Advance exactly one 50 Hz tick.
    fn step_tick(&mut self) {
        match self.m.phase {
            Phase::Playing => {
                self.prev = self.cur.clone();
                let p1 = self.pad.take();
                // The simulation decides for player 2 itself.
                let events = self.cur.tick([p1, Input::default()]);
                self.wall_hits
                    .observe(&self.prev.tiles_far, &self.cur.tiles_far, 1);
                self.cue_core_events(&events);
                self.cue_state_edges();
                let p2 = self.p2_stick();
                self.serve_workaround(p2, self.p2_wants_to_throw(p2));
                let was_game_over = matches!(self.m.phase, Phase::GameOver { .. });
                self.m.observe(&mut self.cur.players);
                if !was_game_over && matches!(self.m.phase, Phase::GameOver { .. }) {
                    self.sfx.play(Cue::Win);
                }
            }
            Phase::RoundOver { .. } => {
                if self.m.observe(&mut self.cur.players) {
                    let mut fresh = Match::fresh_round_state();
                    // The VBL counter and the generator run on into the next
                    // round; `$ce7e` starts the opponent's rules again.
                    fresh.frame = self.cur.frame;
                    fresh.rng = self.cur.rng;
                    fresh.opponent = Some(Opponent::new(OPPONENT));
                    self.prev = fresh.clone();
                    self.cur = fresh;
                    self.p2_serve_cooldown = 0;
                    self.wall_hits = WallHits::default();
                    self.m.start_round();
                    self.sfx.play(Cue::Round);
                }
            }
            Phase::GameOver { .. } => {}
        }
    }

    /// Cue the four `disc-core` [`Event`]s this crate has a sample for. See
    /// [`Cue`]'s own doc for exactly why each mapping was picked.
    fn cue_core_events(&self, events: &[Event]) {
        for event in events {
            match event {
                Event::TileDamaged { .. } => self.sfx.play(Cue::Impact),
                Event::TileDestroyed { .. } => self.sfx.play(Cue::TileDestroyed),
                Event::DiscReflected { .. } => self.sfx.play(Cue::Block),
                // In practice never emitted live -- `GameState::update`'s own
                // auto-serve gate can't open outside a replayed trace (see
                // `serve_workaround`'s doc) -- but cued here too so a future
                // core fix that makes it fire is not silently unheard.
                Event::DiscServed { .. } => self.sfx.play(Cue::Serve),
                _ => {}
            }
        }
    }

    /// Cue the app-level state transitions `disc-core` does not surface as
    /// events -- death, fall, and a defended catch -- by comparing this
    /// tick's `state_index` against the one `self.prev` (this tick's
    /// pre-tick snapshot, see [`Self::step_tick`]) captured just before.
    fn cue_state_edges(&self) {
        use disc_core::player::{
            STATE_CATCH19, STATE_DEAD, STATE_INTERCEPT, STATE_STRUCK_DOWN, STATE_STRUCK_UP,
        };
        for (prev, cur) in self.prev.players.iter().zip(&self.cur.players) {
            let entered = |states: &[u8]| {
                states.contains(&cur.state_index) && !states.contains(&prev.state_index)
            };
            if entered(&[STATE_DEAD]) {
                self.sfx.play(Cue::Death);
            }
            if entered(&[STATE_STRUCK_DOWN, STATE_STRUCK_UP]) {
                self.sfx.play(Cue::Fall);
            }
            if entered(&[STATE_INTERCEPT, STATE_CATCH19]) {
                self.sfx.play(Cue::DefendedHit);
            }
        }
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
    draw_text(hud::score_line(&ms.m), left, at.y + 20.0, 20.0, LIGHTGRAY);
    draw_text(
        format!(
            "discs out  P1 {}/{}   P2 {}/{}",
            cur.players[0].discs_out,
            cur.players[0].disc_cap,
            cur.players[1].discs_out,
            cur.players[1].disc_cap
        ),
        left,
        at.y + 40.0,
        16.0,
        GRAY,
    );
    for (i, player) in cur.players.iter().enumerate() {
        draw_text(
            format!("P{} {}", i + 1, hud::energy_bar(player.energy, 5, 10)),
            left,
            at.y + 58.0 + 16.0 * i as f32,
            14.0,
            LIGHTGRAY,
        );
    }
    draw_text(
        "arrows: move   space: fire   P: pause   R: restart   Esc: menu",
        12.0,
        screen_height() - 10.0,
        14.0,
        GRAY,
    );
    if let Some(banner) = hud::phase_banner(ms.m.phase) {
        let w = banner.len() as f32 * 12.0;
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
    if ms.paused {
        draw_text(
            "PAUSED",
            screen_width() * 0.5 - 40.0,
            screen_height() * 0.5,
            28.0,
            WHITE,
        );
    }
}

fn draw_menu(selected: Mode) {
    clear_background(Color::new(0.05, 0.05, 0.08, 1.0));
    let cx = screen_width() * 0.5;
    draw_text(
        hud::menu_title(),
        cx - 40.0,
        screen_height() * 0.35,
        48.0,
        WHITE,
    );
    for (i, mode) in [Mode::Training, Mode::Challenge].into_iter().enumerate() {
        draw_text(
            hud::menu_option_line(mode, selected),
            cx - 70.0,
            screen_height() * 0.5 + i as f32 * 32.0,
            28.0,
            if mode == selected { YELLOW } else { GRAY },
        );
    }
    draw_text(
        "up/down: select   space: start",
        cx - 110.0,
        screen_height() * 0.7,
        16.0,
        GRAY,
    );
}

enum Screen {
    Menu { selected: Mode },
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
    /// The training and the challenge match's, in that order.
    backdrops: [Backdrop; 2],
}

/// Read and decode the image at `path`. The error names the path: there is no
/// other source to fall back to.
fn load_assets(path: &std::path::Path) -> Result<Assets, String> {
    let fail = |err: String| format!("cannot load the disk image {}: {err}", path.display());
    let image = disc_assets::DiskImage::open(path).map_err(|e| fail(e.to_string()))?;
    let art = Art::decode(&image).map_err(fail)?;
    let memory = image.resident_image().map_err(|e| fail(e.to_string()))?;
    let backdrop = |mode| Backdrop::load(&image, &memory, opponent_for(mode)).map_err(fail);
    let backdrops = [backdrop(Mode::Training)?, backdrop(Mode::Challenge)?];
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
        selected: Mode::Training,
    };

    loop {
        let mut next_screen = None;
        match &mut screen {
            Screen::Menu { selected } => {
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::Down) {
                    *selected = match *selected {
                        Mode::Training => Mode::Challenge,
                        Mode::Challenge => Mode::Training,
                    };
                }
                if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
                    next_screen = Some(Screen::Match(Box::new(
                        MatchState::new(*selected)
                            .with_sfx(sfx.clone())
                            .with_gfx(gfx.clone())
                            .with_sprites(sprites.clone()),
                    )));
                }
                draw_menu(*selected);
            }
            Screen::Match(ms) => {
                ms.pad.poll();
                if is_key_pressed(KeyCode::Escape) {
                    next_screen = Some(Screen::Menu {
                        selected: ms.m.mode,
                    });
                } else if is_key_pressed(KeyCode::R) {
                    next_screen = Some(Screen::Match(Box::new(
                        MatchState::new(ms.m.mode)
                            .with_sfx(sfx.clone())
                            .with_gfx(gfx.clone())
                            .with_sprites(sprites.clone()),
                    )));
                } else {
                    if is_key_pressed(KeyCode::P) {
                        ms.paused = !ms.paused;
                    }
                    let backdrop = match ms.m.mode {
                        Mode::Training => &assets.backdrops[0],
                        Mode::Challenge => &assets.backdrops[1],
                    };
                    if !ms.paused {
                        for _ in 0..ms.clock.feed(f64::from(get_frame_time())) {
                            if opening.running() {
                                opening.vbl(&backdrop.table);
                            } else {
                                ms.step_tick();
                            }
                        }
                    }
                    draw_match(ms, &canvas, backdrop, &opening);
                }
            }
        }
        if let Some(s) = next_screen {
            if matches!(s, Screen::Match(_)) {
                opening = Fade::from_black();
            }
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
            fire_edge: n.is_multiple_of(7),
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

    /// Fire mirrors `bclr #7`: one edge per press, however long it is held and
    /// however the render frames line up against the ticks.
    #[test]
    fn fire_is_an_edge_not_a_level() {
        // Held down across many polls -- `is_key_pressed` only latches once.
        let mut pad = Pad {
            fire_pending: true,
            ..Default::default()
        };
        assert!(pad.take().fire_edge, "the press frame fires");
        assert!(!pad.take().fire_edge, "holding must not fire again");
        assert!(!pad.take().fire_edge);

        // A press landing on a render frame that runs three catch-up ticks is
        // spent on the first of them only.
        pad.fire_pending = true;
        let edges = [pad.take(), pad.take(), pad.take()];
        assert_eq!(edges.iter().filter(|i| i.fire_edge).count(), 1);
    }

    #[test]
    fn a_stall_cannot_spiral() {
        let mut clock = Clock::default();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cap = (MAX_FRAME_SECS / TICK_SECS) as u32;
        assert_eq!(clock.feed(30.0), cap, "a 30 s stall owes at most the cap");
    }

    #[test]
    fn serve_workaround_puts_a_disc_in_play_when_p2_wants_to_serve() {
        let mut ms = MatchState::new(Mode::Training);
        assert!(
            ms.cur.discs.iter().all(|d| !d.simulated()),
            "nothing served yet"
        );
        ms.serve_workaround(Input::default(), true);
        assert_eq!(
            ms.cur.discs.iter().filter(|d| d.simulated()).count(),
            1,
            "one disc now in play"
        );
        assert_eq!(ms.cur.players[1].discs_out, 1);
    }

    #[test]
    fn serve_workaround_respects_the_cooldown_and_the_disc_cap() {
        let mut ms = MatchState::new(Mode::Training);
        // Wanting to serve every tick for far longer than the cooldown must
        // not exceed the disc cap (4, `round::P2_FRESH_DISC_CAP`).
        for _ in 0..(u32::from(SERVE_COOLDOWN_TICKS) * 6) {
            ms.serve_workaround(Input::default(), true);
        }
        let in_play = ms.cur.discs.iter().filter(|d| d.simulated()).count();
        assert!(in_play <= 4, "never exceeds the disc cap, got {in_play}");
        assert!(in_play >= 1, "still served at least one");
    }

    #[test]
    fn serve_workaround_does_nothing_when_not_wanted() {
        let mut ms = MatchState::new(Mode::Training);
        ms.serve_workaround(Input::default(), false);
        assert!(ms.cur.discs.iter().all(|d| !d.simulated()));
    }

    /// Fire and LEFT on player 1's pad launches a disc through `disc-core`'s
    /// own release. The disc is given by hand: the round starts with none.
    #[test]
    fn player_one_throws_from_the_pad() {
        let mut ms = MatchState::new(Mode::Training);
        ms.cur.players[0].disc_cap = 1;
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

    /// A fresh round starts the opponent's rules again but not the random
    /// sequence.
    #[test]
    fn a_new_round_keeps_the_random_sequence_going() {
        let mut ms = MatchState::new(Mode::Training);
        for _ in 0..100 {
            ms.step_tick();
        }
        ms.cur.players[0].state_index = disc_core::player::STATE_DEAD;
        ms.step_tick();
        let Phase::RoundOver { hold, .. } = ms.m.phase else {
            unreachable!()
        };
        let (frame, rng) = (ms.cur.frame, ms.cur.rng);
        for _ in 0..=hold {
            ms.step_tick();
        }
        assert_eq!(ms.m.phase, Phase::Playing);
        assert_eq!((ms.cur.frame, ms.cur.rng), (frame, rng));
        assert_eq!(ms.cur.opponent, Some(Opponent::new(OPPONENT)));
    }

    /// A whole headless round against an idle player 1: the opponent has to
    /// move and throw by its own decisions, and the round has to end.
    #[test]
    fn the_decoded_opponent_plays_a_round_on_its_own() {
        let mut ms = MatchState::new(Mode::Challenge);
        let start_x = ms.cur.players[1].world_x;
        let (mut moved, mut thrown) = (false, 0);
        for _ in 0..3000 {
            if !matches!(ms.m.phase, Phase::Playing) {
                break;
            }
            let before = ms.cur.players[1].discs_out;
            ms.step_tick();
            moved |= ms.cur.players[1].world_x != start_x;
            thrown += usize::from(ms.cur.players[1].discs_out > before);
        }
        assert!(moved, "the opponent never walked");
        assert!(thrown >= 2, "the opponent threw {thrown} disc(s)");
        assert!(
            !matches!(ms.m.phase, Phase::Playing),
            "an idle player 1 should have lost the round"
        );
    }

    #[test]
    fn step_tick_deals_a_fresh_round_after_the_round_over_hold_elapses() {
        let mut ms = MatchState::new(Mode::Training);
        ms.cur.players[0].state_index = disc_core::player::STATE_DEAD;
        ms.step_tick(); // Playing -> observe sees the death -> RoundOver.
        assert!(matches!(ms.m.phase, Phase::RoundOver { .. }));
        let Phase::RoundOver { hold, .. } = ms.m.phase else {
            unreachable!()
        };
        // `hold` more ticks bring the counter to 0; one more is the tick
        // that actually observes 0 and deals the fresh round (see
        // `round::Match::observe`'s `RoundOver` arm).
        for _ in 0..=hold {
            ms.step_tick();
        }
        assert_eq!(ms.m.phase, Phase::Playing, "a fresh round was dealt");
        assert!(ms.cur.tiles.iter().all(|t| t.walkable()), "fresh floor");
    }

    #[test]
    fn an_unattended_challenge_match_reaches_game_over() {
        let ticks_per_second = 50;
        let generous_budget = ticks_per_second * 120; // two minutes at 50 Hz
        let reaches_game_over = |start: u32| {
            let mut ms = MatchState::new(Mode::Challenge);
            ms.cur.frame = start;
            ms.cur.seed_rng();
            (0..generous_budget).any(|_| {
                ms.step_tick();
                matches!(ms.m.phase, Phase::GameOver { .. })
            })
        };
        assert!(
            (0..64).any(reaches_game_over),
            "no start value of 64 reached game over within {generous_budget} ticks"
        );
    }
}
