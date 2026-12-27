//! `disc-core` -- the game rules of Disc (Loriciel, 1990, Atari ST),
//! re-implemented from the evidence in `docs/disc-notes.md`.
//!
//! # Contract
//!
//! * State mirrors the ST records field for field, so a trace dumped from
//!   Hatari or the oracle compares directly. The authoritative field-by-field
//!   mapping is `docs/state-schema.md`.
//! * Integer arithmetic only. No fixed point, no floats, anywhere.
//! * No dependencies. `serde` is optional and exists only so the tracecheck
//!   tool can serialize these types.
//!
//! # Who plays player 2
//!
//! The caller, through `inputs[1]` -- a second human, or a replay feeding the
//! recorded byte -- unless [`GameState::opponent`] is set. Then the computer
//! does, deciding inside each pass, and `inputs[1]` is ignored.
//!
//! # Frame order
//!
//! [`GameState::tick`] runs one PAL VBL, in the order the ST does:
//!
//! 1. `$8198` -- the VBL handler's first instruction is `addq.w #1,$6ab4`,
//!    so the frame counter advances first. The exception is the first tick of
//!    a match from [`GameState::new_match`]: the original runs its first
//!    iteration in set-up's frame, before any VBL ([`GameState::in_setup_frame`]).
//!    That iteration lasts two video frames, so none starts on the second tick
//!    ([`GameState::starts_iteration`]).
//! 2. Once per game pass:
//!    * `$a4ea` -- the disc update loop (`lea $6e3e,a5`), once per slot. Tile
//!      damage happens *inside* this loop at `$a31c`-`$a360`, so
//!      [`tile::damage`] is called from [`disc::step`] rather than from
//!      `tick`. There is no per-frame tile pass on the ST: cells change only
//!      when a disc hits one.
//!    * `$10eac` -- player 1's state dispatch, then the opponent's decision
//!      (`$d2cc`) if the computer plays, then player 2's dispatch.
//!
//! The match clock runs in step 1 (`$81dc`). The match's own end test
//! (`$9746`) and the pause (`$9732`) close an iteration, so they come before
//! the next one's passes; see [`round`].
//!    * `$9c52` -- the bonus gate ([`bonus`]).

#![forbid(unsafe_code)]

pub mod ai;
pub mod bonus;
pub mod career;
pub mod disc;
pub mod effects;
mod latch;
pub mod match_setup;
pub mod player;
pub mod powers;
pub mod round;
pub mod tile;

mod types;

pub use ai::{Ai, Opponent};
pub use bonus::{Bonus, Held};
pub use latch::FireLatch;
pub use match_setup::{MatchConfig, MatchRecord, Mode};
pub use round::Outcome;
pub use tile::{COLLAPSE_SLOTS, Collapse};
pub use types::{
    COLUMN_TABLE_LEN, COLUMN_WIDTH, Cue, DISC_SLOTS, DirBits, DiscSlot, Event, FACING_LEFT,
    FACING_RIGHT, FAR_ROW_Y, GRID_CELL_BASE, GRID_CELL_FAR_ROW, Input, Player, PlayerId, SteerHook,
    TILE_CELLS, TILE_TYPE_DESTROYED, Tile, VEL_CLAMP, WALK_STEP, WALK_X_MAX, WALK_X_MIN,
};

/// The complete simulated state of one match.
///
/// `Default` is all zeroes, for a replay to fill in from a trace. A match to
/// be played starts from [`GameState::new_match`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GameState {
    /// ST `$6ca0` and `$6d20` (stride `$80`).
    pub players: [Player; 2],
    /// ST `$6e3e`, 8 records of stride `$42`.
    pub discs: [DiscSlot; DISC_SLOTS],
    /// ST `$7616`, 17 entries of stride 8 (the near bank, player 1's floor).
    /// Cells 1..8 are the records a disc's damage path writes and 9..16 the
    /// copies the movement code reads -- the same eight tiles twice, see
    /// [`tile`]. Entry 0 is unused: its words are `tiles_far[16]`'s, and
    /// nothing reads or writes it here (see [`TILE_CELLS`]).
    pub tiles: [Tile; TILE_CELLS],
    /// ST `$7596`, the other bank: player 2's floor, the one `$9f5e` damages
    /// and `$cc0a` tests for walkability. Its entry 16 is the word at `$7616`,
    /// tile 8's walk copy.
    pub tiles_far: [Tile; TILE_CELLS],
    /// ST `$779e`/`$77ae`/`$77be`/`$77ce`: the four collapses the near bank
    /// ([`Self::tiles`]) can have in flight at once (Part 11h, `discr-pu8`).
    pub collapse: [Option<tile::Collapse>; COLLAPSE_SLOTS],
    /// ST `$775e`..`$778e`: the far bank's own four slots, claimed at `$a13a`
    /// and advanced by `$a1f0`. A slot's bank is the pool it sits in.
    pub collapse_far: [Option<tile::Collapse>; COLLAPSE_SLOTS],
    /// ST `$6c83`: how many end sequences have finished (`$10abe`, `$c3b6`),
    /// the loser's and then the winner's. The match loop ends at 2 (1 in
    /// training), see [`round`].
    pub finished: u8,
    /// **Retired in Part 11g**: the number of passes is `passes.len()`, and each
    /// pass carries its own input, because `$10ec6 bsr $d2cc` rewrites `$6da1`
    /// inside the repeat loop. Kept only as documentation of what a frame is.
    ///
    /// The main loop at `$96ba` pushes it and loops:
    ///
    /// ```text
    /// $96ba  move.w $6ab8,-(a7)     ; the repeat count
    /// $96be  bsr $a4ea              ; the disc loop
    /// $96c2  bsr $10eac             ; the player control dispatcher
    /// $96c6  bsr $9c52
    /// $96ca  subq.w #1,(a7)
    /// $96cc  bpl $96be              ; again while it is still >= 0
    /// ```
    ///
    /// so one pass of that loop is `$6ab8 + 1` updates -- but `$96ba` sits in the
    /// **main loop, not in the VBL handler**, and the sampling point is the VBL.
    /// Between two samples the main loop may therefore complete **0, 1 or 2**
    /// passes depending on what else the frame had to do. Measured:
    ///
    /// ```text
    /// golden       1 pass on every one of its 99 ticks
    /// tile_damage  1 pass on every one of its 214
    /// p1_walk      1 on 200 ticks, 2 on 37, and 0 on 37
    /// ```
    ///
    /// "One tick is one update" was a model of the *sampling*, not of the game,
    /// and it survived eleven parts because both clean fixtures happen to run
    /// exactly one pass per frame.
    ///
    /// How many passes an iteration runs follows from [`Self::loop_frames`].
    /// What makes an iteration slow is CPU time, which is not modelled.
    pub updates: u16,
    /// Video frames the current main-loop iteration has lasted so far. ST
    /// `-$6ab6` while the iteration runs; `$9726` turns it into `$6ab8`, the
    /// extra passes the next one owes. 0 is the unloaded loop, and what
    /// `$9690` leaves on entry: the next iteration runs one pass.
    pub loop_frames: u16,
    /// ST `$6ab4` `vbl_frame_counter`, which is a *word* and wraps. Held here
    /// as a `u32` so the simulation has an unambiguous frame number; compare
    /// against the ST word as `frame as u16`.
    pub frame: u32,
    /// ST `$6c5d`, the one random byte the game shares. Every draw adds the low
    /// byte of [`Self::frame`] (`$6ab5`) to it; [`Self::seed_rng`] starts it.
    /// The opponent and the bonus roll draw from it.
    pub rng: u8,
    /// The bonus tile or barrier in play, and the powers held.
    pub bonus: Bonus,
    /// The computer's side of player 2, `None` when the caller supplies player
    /// 2's joystick (two humans, or a replay feeding `$6da1`).
    pub opponent: Option<Opponent>,
    /// Mode, clock and score. [`Self::new_match`] sets it up.
    pub match_record: MatchRecord,
    /// Trails, wall marks and the barrier's cursor: pictures only.
    pub effects: effects::Effects,
    /// The next video frame is match set-up's own: the original runs its first
    /// loop iteration (`$969e`-`$96cc`) straight after set-up, with no VBL
    /// handler in between (`$99a8` starts the clock just before). Set by
    /// [`Self::new_match`]; that frame counts neither the frame counter nor the
    /// clock and the timed powers.
    #[cfg_attr(feature = "serde", serde(default))]
    pub in_setup_frame: bool,
    /// The iteration of set-up's frame is still running: it lasts two video
    /// frames in every recorded set-up (the draws into both screen buffers),
    /// so the second starts none and the iteration after it runs two passes.
    /// Set by [`Self::new_match`]; [`Self::tick`] heeds it, declared timing
    /// ([`Self::tick_timed`]) says for itself.
    #[cfg_attr(feature = "serde", serde(default))]
    pub in_first_iteration: bool,
    /// A VBL that lands inside a pass of the frame being run.
    #[cfg_attr(feature = "serde", serde(default))]
    pub vbl: PassVbl,
}

/// A VBL that lands between two draws of one update pass moves `$6ab5` under
/// them. Where it lands is CPU time, which the simulation does not have, so a
/// replay declares it ([`GameState::declare_vbl`]). The one case the game
/// itself forces is `$da0e`'s loop, which only a VBL can end.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PassVbl {
    /// The pass of the next frame run, the draws of `$d2cc` before the VBL,
    /// and whether it falls inside the draw after them.
    declared: Option<(usize, u32, bool)>,
    /// Draws left in the pass being run.
    after: Option<u32>,
    /// The VBL of that pass falls inside the draw after them.
    inside: bool,
    /// `$6c5d` as the VBL found it, in the last frame run; `None` when none
    /// landed inside a pass. A trace row sampled by that VBL shows it.
    pub sample: Option<u8>,
    /// The last frame's `$da0e` spin ran into the next video frame, so no
    /// iteration starts there ([`GameState::starts_iteration`]).
    spun: bool,
}

impl GameState {
    /// ST `$968a`, `move.b $6ab5,$6c5d`: at match start the generator takes the
    /// low byte of the frame counter. Set [`Self::frame`] first; the same value
    /// with the same inputs gives the same match.
    pub fn seed_rng(&mut self) {
        self.rng = self.frame as u8;
    }

    /// `$10ec0`-`$10ece` against the computer: `$d2cc` leaves a joystick byte
    /// that `$abb2` reads like a human's. `None` while the opponent is out of
    /// play, when the original runs neither.
    fn opponent_input(&mut self) -> Option<Input> {
        let mut opponent = self.opponent.filter(|o| o.in_play)?;
        let mut env = ai::Surroundings {
            rng: self.rng,
            // The row a pass is counted in: `reports/main-loop-pacing.md`.
            stride: self.stride(),
            vbl_after: self.vbl.after,
            vbl_inside: self.vbl.inside,
            vbl_sample: None,
            spun: false,
            bonus_code: self.bonus.held[PlayerId::Two.index()].code as i16,
            bonus_cell: self.bonus.tile_cell(),
        };
        let stick = opponent.ai.p2_policy(self, &mut env);
        let fire = stick & 0x80 != 0;
        let input = Input {
            dir: DirBits(stick & 0x0f),
            fire_held: fire,
        };
        opponent.stick = stick;
        self.rng = env.rng;
        self.vbl.after = env.vbl_after;
        self.vbl.sample = self.vbl.sample.or(env.vbl_sample);
        self.vbl.spun |= env.spun;
        self.opponent = Some(opponent);
        Some(input)
    }

    /// The release of a throw, for either player. ST `$10770`/`$10806` for
    /// player 1 and `$c068`/`$c0fe` for player 2 (the running throws are
    /// `$fa2e`, `$fae0` and their mirrors).
    ///
    /// Each handler compares the animation cursor with one exact value before
    /// its own tail moves it, so the state and the cursor are those of
    /// `before`, the player as this dispatch found it.
    fn release(&mut self, who: PlayerId, input: Input, before: Player, events: &mut Vec<Event>) {
        let i = who.index();
        let Some((x_offset, step)) = disc::release_at(who, before.state_index, before.anim_cursor)
        else {
            return;
        };
        let mut thrower = self.players[i];
        thrower.throw_dir_kind =
            powers::throw_speed(self.bonus.held[i], who, thrower.throw_dir_kind);
        if disc::serve(
            &mut self.discs,
            who,
            &thrower,
            input,
            x_offset,
            step,
            events,
        )
        .is_some()
        {
            // $a9aa / $a8cc: addq.w #$01,$6d8a / $6d0a.
            self.players[i].discs_out += 1;
        }
        // $107cc / $c0c4: state 17 on this frame, whether or not a slot was
        // free.
        self.players[i].state_index = disc::STATE_AFTER_THROW;
    }

    /// One player's handler, `$f104` or `$abb2`, and what it tells the match.
    fn dispatch(
        &mut self,
        who: PlayerId,
        input: Input,
        own_bank: &[Tile; TILE_CELLS],
        events: &mut Vec<Event>,
    ) {
        let i = who.index();
        let p = &mut self.players[i];
        let was_done = p.end_done;
        // $1012e / $baca: a held shield looks for its disc before its own
        // tail runs.
        let swing = (!was_done)
            .then(|| player::shield_watch(p, who, &self.discs))
            .flatten();
        let was = p.state_index;
        let before = *p;
        player::step_on(p, who, input, own_bank, &self.tiles, events);
        if let Some(right) = effects::side_bump(&before, p) {
            self.effects.bump(right, p.world_y);
        }
        self.effects.dispatched(who, &before, p);
        if let Some(anim) = swing {
            player::shield_swing(p, anim);
        }
        // A stumble that stays pushed ends in the fall ($10682, $bf7c).
        if was != player::STATE_FALLING && p.state_index == player::STATE_FALLING {
            events.push(Event::PlayerFell { player: who });
            events.push(Event::Sound(Cue::Fall(who)));
        }
        // $f122 / $abd0 and $f170, both on the idle path.
        if was != player::STATE_WON && p.state_index == player::STATE_WON {
            events.push(Event::Sound(Cue::Victory(who)));
        }
        if who == PlayerId::One && was != player::STATE_DEAD && p.state_index == player::STATE_DEAD
        {
            events.push(Event::Sound(Cue::KnockedOut));
        }
        let entering = !was_done && p.end_done;
        // ST $f1b4 (entering the death state) and $10de0 / $c6a0 (the falling
        // handler): `st` the won flag of the OTHER player, and the disc loop
        // reads it to clear the board. Set here, between the two dispatches,
        // because `$10eac` runs player 1 first: player 2 sees player 1's flag
        // in the same pass.
        // A stumble or a knock over the back edge enters state 31 without
        // having run its handler, which is what sets `down` and the flag; a
        // player out of energy is `down` before it runs.
        let fell = was == player::STATE_FALLING && p.state_index == player::STATE_FALLING;
        // A player whose end sequence has finished is not dispatched ($10eb2),
        // so neither handler runs for it: a winner that then stumbles off the
        // floor and is struck there costs the other side nothing
        // (tests/fixtures/window_p1_wins_st.ndjson, the run's row 385).
        if !was_done && (p.state_index == player::STATE_DEAD || (fell && p.down)) {
            self.players[1 - i].round_over = true;
        }
        // $10abe / $c3b6: one more end sequence finished.
        if entering {
            self.finished = self.finished.wrapping_add(1);
            // $6d2b turns positive: `$10ec0` stops running the AI too.
            if who == PlayerId::Two
                && let Some(opponent) = &mut self.opponent
            {
                opponent.in_play = false;
            }
        }
    }

    /// One pass of `$96be`-`$96c6`: the disc loop, the player dispatcher and
    /// each player's throw release. Run `$6ab8 + 1` times per loop iteration.
    fn update(&mut self, inputs: [Input; 2], events: &mut Vec<Event>) {
        // ST $a4ea: the disc update loop walks all 8 records.
        for slot in 0..DISC_SLOTS {
            self.effects.trail_pass(slot, &self.discs[slot]);
            let simulated = self.discs[slot].simulated();
            let reported = events.len();
            let strike = disc::step(
                &mut self.discs[slot],
                slot,
                &mut self.players,
                &mut self.tiles,
                &mut self.collapse,
                &mut self.tiles_far,
                &mut self.collapse_far,
                &mut self.match_record,
                &mut self.bonus,
                events,
            );
            self.effects.strike(strike, &self.discs[slot]);
            // Only the player at the disc's end of the court can have been hit.
            if events[reported..].contains(&Event::Sound(Cue::Struck)) {
                let near = self.discs[slot].world_z < 40;
                let who = if near { PlayerId::One } else { PlayerId::Two };
                self.effects
                    .struck(who, self.players[who.index()].state_index);
            }
            if simulated {
                self.effects.projected(slot, &self.discs[slot]);
            }
        }

        // ST $10eac: player 1's dispatch, then the opponent's decision, then
        // player 2's. A player's "own bank" is the one their movement code
        // indexes: $7616 for player 1, $7596 for player 2. `tiles` is the
        // walkability gate for both, because only player 1's movement reads it.
        let (near, far) = (self.tiles, self.tiles_far);
        let [p1_input, supplied] = inputs;
        let before = self.players[0];
        self.dispatch(PlayerId::One, p1_input, &near, events);
        self.release(PlayerId::One, p1_input, before, events);
        let p2_input = if self.opponent.is_some() {
            self.opponent_input()
        } else {
            Some(supplied)
        };
        if let Some(input) = p2_input {
            let before = self.players[1];
            let seen = events.len();
            self.dispatch(PlayerId::Two, input, &far, events);
            // The computer's byte, `$6da1`, is cleared like a human's.
            if events[seen..].contains(&Event::FireUsed {
                player: PlayerId::Two,
            }) && let Some(opponent) = &mut self.opponent
            {
                opponent.stick &= 0x7f;
            }
            self.release(PlayerId::Two, input, before, events);
        }

        // ST $96c6 bsr $9c52: bonus tiles and the barrier, after the players.
        if self.vbl.after == Some(0) {
            self.vbl_lands();
        }
        let stride = self.stride();
        self.bonus.gate(
            &mut self.rng,
            stride,
            self.match_record.training_stage(),
            &mut self.tiles,
            &mut self.tiles_far,
        );
    }

    /// `$6ab5` as the draws of the frame being run read it.
    fn stride(&self) -> u8 {
        (self.frame as u8).wrapping_add(u8::from(self.vbl.sample.is_some()))
    }

    fn vbl_lands(&mut self) {
        self.vbl.after = None;
        self.vbl.sample = self.vbl.sample.or(Some(self.rng));
    }

    /// For a replay: in the next frame run, a VBL lands in pass `pass` after
    /// `draws` draws of the opponent's decision. [`PassVbl::sample`] then holds
    /// the generator as it stood there. `inside`: the VBL falls within the
    /// next draw of the `$da0e` spin, between its add and its store.
    pub fn declare_vbl(&mut self, pass: usize, draws: u32, inside: bool) {
        self.vbl.declared = Some((pass, draws, inside));
    }

    /// Run one PAL VBL with no timing supplied: a loop iteration starts in it,
    /// so an unloaded match gets one pass and one collapse step per frame. The
    /// exception is the second frame of a match set up here
    /// ([`Self::in_first_iteration`]).
    ///
    /// `inputs` is indexed by [`PlayerId::index`]; player 2's is ignored when
    /// [`Self::opponent`] is set. See the module docs for the
    /// frame order and the ST sites it mirrors.
    pub fn tick(&mut self, inputs: [Input; 2]) -> Vec<Event> {
        self.tick_timed(self.starts_iteration(), |_| inputs)
    }

    /// Whether [`Self::tick`] starts a loop iteration in the next frame.
    #[must_use]
    pub const fn starts_iteration(&self) -> bool {
        self.in_setup_frame || !(self.in_first_iteration || self.vbl.spun)
    }

    /// Passes a main-loop iteration starting in the next frame would run: as
    /// many as the frames the current one will then have lasted
    /// (`$9698`, `$9716`-`$972e`, `$96ba`-`$96cc`).
    pub fn passes_due(&self) -> usize {
        usize::from(self.loop_frames) + 1
    }

    /// Run one PAL VBL under declared timing, for replaying a run that fell
    /// behind. The caller says only whether a loop iteration starts in this
    /// frame; an iteration that spans several frames is declared by passing
    /// `false` for the rest of them. The pass count follows: [`Self::passes_due`].
    ///
    /// `inputs(k)` gives pass `k` its own joystick bytes, because
    /// `$10ec6 bsr $d2cc` rewrites `$6da1` inside the repeat loop (a replay
    /// supplies each; with [`Self::opponent`] set the simulation decides each).
    /// It is not called in a frame with no iteration.
    pub fn tick_timed(
        &mut self,
        iteration_starts: bool,
        inputs: impl FnMut(usize) -> [Input; 2],
    ) -> Vec<Event> {
        // A paused or finished match starts no iteration, and the pause adds
        // nothing to the one before it (`$9726` is above `$9732`).
        if self.match_record.paused || self.match_record.result.is_some() {
            return self.tick_frame(&[], 0);
        }
        if !iteration_starts {
            self.loop_frames = self.loop_frames.saturating_add(1);
            return self.tick_frame(&[], 0);
        }
        let passes: Vec<_> = (0..self.passes_due()).map(inputs).collect();
        self.loop_frames = 0;
        self.tick_frame(&passes, 1)
    }

    /// Run one PAL VBL that contained `passes.len()` update passes and `outer`
    /// iterations of the outer main loop, both as the caller says. It neither
    /// reads nor writes [`Self::loop_frames`]; [`Self::tick`] and
    /// [`Self::tick_timed`] apply the original's rule on top of it.
    ///
    /// **They are different counts.** `$96cc bpl` branches back to `$96be`, not
    /// to `$96b6`, so the collapse advance at `$96b6` runs once per *outer*
    /// iteration while the disc loop and the dispatcher inside it run once per
    /// pass. And an outer iteration is not once per sample either: measured 237
    /// of them over the 275 sampled frames of `walkleft`, missing on exactly the
    /// frames that carry two passes.
    ///
    /// The size of the error: `p1_walk` destroys cell 6 at frame 188, and one
    /// collapse step per frame clears its walkability copy 48 frames later. The
    /// ST takes **85**, because 38 of those frames ran no outer iteration.
    pub fn tick_frame(&mut self, passes: &[[Input; 2]], outer: usize) -> Vec<Event> {
        let mut events = Vec::new();
        let declared = self.vbl.declared.take();
        self.vbl = PassVbl::default();

        // No VBL has come before the first iteration of a match set up here
        // (`in_setup_frame`).
        if !std::mem::take(&mut self.in_setup_frame) {
            // Any later frame is past the second of the first iteration.
            self.in_first_iteration = false;
            // ST $8198: addq.w #1,$6ab4 is the VBL handler's first instruction.
            self.frame = self.frame.wrapping_add(1);
            // ST $81dc, the clock; then $8230 in the same handler, where the
            // timed powers run out.
            let reaches_8230 = self.match_record.clock_tick();
            self.bonus.frame_tick(reaches_8230);
        }
        // ST $9732-$97e2: a pause or the end of the match stops the loop here.
        let rung = self.match_record.gong_rung;
        let running = self.loop_may_run(outer > 0);
        if self.match_record.gong_rung != rung {
            events.push(Event::Sound(Cue::TimeUp));
        }
        if !running {
            return events;
        }

        // What the last draw left up is a pass older ($12b2a, $14d74).
        for _ in 0..outer {
            self.effects.age();
        }

        // ST $96ae `bsr $a1d4` (far), $96b6 `bsr $a4bc` (near): the floor
        // collapses step where an outer iteration opens, above the $96be
        // repeat target, so once however many passes it runs, and the passes
        // already see a floor this clears (tests/fixtures/match_walk.ndjson,
        // row 201: the walk probe holds the animation at a tile cleared by this
        // iteration).
        for _ in 0..outer {
            tile::collapse_step(&mut self.collapse_far, &mut self.tiles_far, &mut events);
            tile::collapse_step(&mut self.collapse, &mut self.tiles, &mut events);
        }

        // ST $96be-$96c6, once per pass. A fire used up in one pass is absent
        // from the next: the byte was cleared, and only a report writes it
        // again, which is a pass whose input differs from the one before.
        let mut used = [false; 2];
        let mut last = passes.first().copied().unwrap_or_default();
        for (pass, &inputs) in passes.iter().enumerate() {
            let due = declared.filter(|d| d.0 == pass);
            self.vbl.after = due.map(|d| d.1);
            self.vbl.inside = due.is_some_and(|d| d.2);
            let mut read = inputs;
            for i in 0..2 {
                used[i] &= inputs[i] == last[i];
                read[i].fire_held &= !used[i];
            }
            last = inputs;
            let before = events.len();
            self.update(read, &mut events);
            // Due after the pass's last draw.
            if self.vbl.after.is_some() {
                self.vbl_lands();
            }
            for event in &events[before..] {
                if let Event::FireUsed { player } = event {
                    used[player.index()] = true;
                }
            }
        }

        // ST $96d0 / $96d4, once per outer iteration after the passes.
        if outer > 0 {
            self.check_floors(&mut events);
        }
        // ST $012582: the render pass counts every retired slot down, once per
        // iteration however many passes it ran. After the disc loop, so a disc
        // caught in this one already reads one lower.
        for _ in 0..outer {
            disc::retire_tick(&mut self.discs);
        }
        // ST $96e0 bsr $9d9c: the barrier's animation steps as it is drawn.
        for _ in 0..outer {
            self.effects.drawn(self.bonus.barrier);
            self.effects.draw_bodies(&self.players);
        }
        // ST $96dc bsr $9c36, once per outer iteration too.
        for _ in 0..outer {
            self.bonus.removal_draw();
        }

        events
    }

    /// `$10f16` then `$c76c`: see [`player::floor_check`].
    fn check_floors(&mut self, events: &mut Vec<Event>) {
        for (i, who, bank) in [
            (0, PlayerId::One, &self.tiles),
            (1, PlayerId::Two, &self.tiles_far),
        ] {
            if player::floor_check(&mut self.players[i], who, bank) {
                self.effects.floor_gone(who, self.players[i].grid_cell);
                events.push(Event::PlayerFell { player: who });
                events.push(Event::Sound(Cue::Fall(who)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// A blind throw that only a VBL can end costs the video frame: the next
    /// one starts no iteration and the one after runs two passes.
    #[test]
    fn a_spun_blind_throw_costs_the_frame() {
        use crate::ai::{Latch, Test};
        let mut opponent = (1..=18)
            .map(crate::ai::Opponent::new)
            .find(|o| o.ai.rows().iter().any(|r| r.test == Test::ThrowBlind))
            .expect("a blind thrower");
        let row = opponent
            .ai
            .rows()
            .iter()
            .find(|r| r.test == Test::ThrowBlind);
        opponent.ai.latch = Some((Latch::Move, row.expect("its row").priority - 1));
        let mut state = crate::GameState {
            // The pass runs under frame 256: a stride of 0.
            frame: 255,
            rng: 0x0c,
            opponent: Some(opponent),
            ..crate::GameState::default()
        };
        state.players[1].disc_cap = 1;
        let _ = state.tick(Default::default());
        assert_eq!(state.vbl.sample, Some(0x0c));
        assert!(!state.starts_iteration());
        let _ = state.tick(Default::default());
        assert!(state.starts_iteration());
        assert_eq!(state.passes_due(), 2);
    }

    use super::*;

    #[test]
    fn joystick_bits_match_st_6c58() {
        // $6c58: $01 up $02 down $04 left $08 right, ORed.
        assert_eq!(DirBits::UP.0 | DirBits::RIGHT.0, 0x09);
        let d = DirBits::UP.or(DirBits::RIGHT);
        assert!(d.has(DirBits::UP) && d.has(DirBits::RIGHT));
        assert!(!d.has(DirBits::DOWN) && !d.has(DirBits::LEFT));
    }

    #[test]
    fn tick_advances_the_frame_counter_by_one() {
        // An all-zero floor is a hole under both players, so lay one.
        let floor = [Tile {
            tile_type: 1,
            hp: 1,
        }; TILE_CELLS];
        let mut st = GameState {
            tiles: floor,
            tiles_far: floor,
            ..GameState::default()
        };
        assert!(st.tick([Input::default(); 2]).is_empty());
        assert_eq!(st.frame, 1);
        st.tick([Input::default(); 2]);
        assert_eq!(st.frame, 2);
    }

    /// `$9716`-`$972e` then `$96ba`-`$96cc`: after an iteration that spanned
    /// two frames, the next runs two passes and one collapse step (`$96b6` is
    /// above the repeat target). Measured: `reports/main-loop-pacing.md`.
    #[test]
    fn a_two_frame_iteration_makes_the_next_run_two_passes() {
        let mut st = GameState::default();
        st.collapse[0] = Some(tile::Collapse {
            busy: 0xff,
            cell: 0,
            frames_left: 10,
        });
        let mut passes = 0;
        let mut frame = |st: &mut GameState, starts| {
            let (before, left) = (passes, st.collapse[0].unwrap().frames_left);
            st.tick_timed(starts, |_| {
                passes += 1;
                [Input::default(); 2]
            });
            (passes - before, left - st.collapse[0].unwrap().frames_left)
        };
        // (passes, collapse steps)
        assert_eq!(frame(&mut st, true), (1, 1), "an iteration starts");
        assert_eq!(
            frame(&mut st, false),
            (0, 0),
            "and runs into a second frame"
        );
        assert_eq!(frame(&mut st, true), (2, 1), "the next one catches up");
        assert_eq!(frame(&mut st, true), (1, 1), "and is back on time");
        assert_eq!(st.frame, 4);
    }

    #[test]
    fn untimed_play_runs_one_pass_and_one_iteration_per_frame() {
        let mut st = GameState::default();
        st.collapse[0] = Some(tile::Collapse {
            busy: 0xff,
            cell: 0,
            frames_left: 200,
        });
        for _ in 0..100 {
            assert_eq!(st.passes_due(), 1);
            st.tick([Input::default(); 2]);
        }
        assert_eq!(st.collapse[0].unwrap().frames_left, 100);
        assert_eq!(st.frame, 100);
    }

    #[test]
    fn tile_type_zero_is_unwalkable() {
        // $a354 clears the type word when HP hits 0; the movement code tst.w's it.
        assert!(
            !Tile {
                tile_type: 0,
                hp: 0
            }
            .walkable()
        );
        assert!(
            Tile {
                tile_type: 1,
                hp: 4
            }
            .walkable()
        );
        assert!(
            Tile {
                tile_type: 2,
                hp: 4
            }
            .walkable()
        );
    }

    #[test]
    fn record_shapes_match_the_st_arrays() {
        let st = GameState::default();
        assert_eq!(st.discs.len(), 8); // $6e3e, 8 x $42
        assert_eq!(st.tiles.len(), 17); // $7616: unused 0, then cells 1..16
        assert_eq!(st.tiles_far.len(), 17); // $7596, the other bank
        assert_eq!(st.players.len(), 2); // $6ca0 / $6d20
    }
}
