//! What a match does around its players: score, clock, time-up, the end of
//! the match, and the four possession counters the wall handlers move.
//!
//! # Clock and end (`discr-1e1.2.3.4`)
//!
//! | ST | here |
//! | --- | --- |
//! | `$81dc`-`$822e`, in the VBL handler | [`MatchRecord::clock_tick`], once per video frame |
//! | `$9732`-`$9742`, the pause | [`GameState::set_paused`] |
//! | `$9746`-`$975c`, leave on finished end sequences | 2 of them, 1 in training |
//! | `$9760`-`$97cc`, time-up | higher score wins; a tie plays on; training is player 1's |
//! | `$97d0`-`$97e2`, escape | [`GameState::abandon`] |
//! | `$97ea`, the exit | [`MatchRecord::result`], and the state stops changing |
//! | `$949a`, who the result screen names | [`Outcome::Winner`] |
//!
//! The order within a video frame: the handler's clock runs first. The end of
//! a loop iteration (pause, then end test) follows the wait for a VBL
//! (`$9716`), so it runs after the handler and before the next iteration's
//! passes. Measured: `tests/fixtures/match_{clock,end,timeup}*`.
//!
//! # The four counters
//!
//! ST `$6d8a`/`$6d8c` (player 2's own outstanding-disc count and its cap,
//! [`crate::Player::discs_out`]/[`crate::Player::disc_cap`] at index 1) and
//! their mirror `$6d0a`/`$6d0c` (player 1's, index 0). Three kinds of writer,
//! per `reports/part12-owner.md`:
//!
//! * **Serve** (`$a9aa` for player 2, `$a8cc` for player 1): bumps the
//!   thrower's own `discs_out`. [`crate::GameState`]'s own update loop does
//!   this, right next to [`crate::disc::serve`]'s call site.
//! * **Catch** (`$caae`/`$cb1e` then `$cab2`/`$cb22`): decrements the
//!   catcher's own `discs_out` when a hit test's catch window closes over a
//!   disc -- [`crate::player::p2_hit_test`] (and `hit_test`, mirrored)
//!   already do this, at the same [`crate::disc::ACTIVE_RETIRE_STEP`] site.
//! * **Wall transfer** (`$a5d0`-`$a5fa` far wall, `$a612`-`$a63c` near wall):
//!   this module. A disc that reaches a wall UNCAUGHT (the owner byte still
//!   reads the thrower's own value) moves out of the thrower's ledger and
//!   into the other player's -- `discs_out` and `disc_cap` both move, in
//!   lockstep, for BOTH players, in the same tick the owner byte flips.
//!
//! [`transfer_at_far_wall`] and [`transfer_at_near_wall`] are the third kind,
//! called from [`crate::disc::step`]'s two wall-bound match arms.
//!
//! # Measured
//!
//! `tests/fixtures/p1_walk.ndjson` frame 220 (the far wall, disc 0's owner
//! flipping 0 -> 255): `players[1]` (P2) `discs_out`/`disc_cap` 4,4 -> 3,3 and
//! `players[0]` (P1) 0,0 -> 1,1, in the SAME tick. `tracecheck`'s replay
//! reaches this frame live (the fixture's own gate is `--min-agree 274`, the
//! whole trace) once `discs_out`/`disc_cap` are compared rather than fed or
//! silently unchecked -- see `crates/disc-tools/src/main.rs`'s `checks()`.
//!
//! `tests/fixtures/handover.ndjson` records BOTH directions on one disc slot
//! (frames 259 far wall, 339 near wall -- see `reports/part12-owner.md`), but
//! `disc-core`'s own replay of that fixture diverges earlier (an unrelated
//! `discs[0].active` gap, tick 21 bare / 222 skip-waived) on a different
//! field, so [`transfer_at_near_wall`] is measured against the fixture's own
//! recorded columns rather than against a tracecheck run that reaches frame
//! 339. A future fixture that survives past the active-byte gap would let
//! tracecheck confirm it directly.
//!
//! # Not modelled here
//!
//! What follows `$97ea`, which is the front end's: the screen wipe (`$12092`,
//! 20 VBLs before the colours are cleared), the result screen and the load
//! from floppy. Escape's `clr.b $6ca0` (`$97da`) has no state of its own:
//! [`Outcome::Abandoned`] says it, and [`crate::career`] applies nothing
//! (`$11972`).

use crate::{GameState, MatchRecord, Mode, Player, PlayerId};

/// How a match ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Outcome {
    /// The fighter the original's result screen names (`$949a tst.b $6cad`):
    /// player 1 if their won flag is set, else player 2. **ST bug**: with both
    /// flags set, after both have fallen, that is player 1.
    Winner(PlayerId),
    /// Escape left the match; nobody is credited.
    Abandoned,
}

impl MatchRecord {
    /// One video frame of the clock, ST `$81dc`-`$822e`. Returns whether the
    /// handler goes on to `$8230`: not while the clock is stopped, and not on
    /// the frame it reports time-up (`$81f8 bra $8250`).
    ///
    /// A second is 50 frames (`$6c81`, 49 down to 0). Time is up at the first
    /// second boundary that finds 0:00, `50 * (seconds + 1)` frames from a
    /// fresh clock.
    pub fn clock_tick(&mut self) -> bool {
        if !self.clock_running {
            return false;
        }
        if let Some(left) = self.clock_sub.checked_sub(1) {
            self.clock_sub = left;
            return true;
        }
        self.clock_sub = 49;
        if self.clock == [0; 4] {
            self.time_up = true;
            return false;
        }
        // mm:ss, one digit a byte, borrowing from the right.
        let [min_tens, min_units, sec_tens, sec_units] = &mut self.clock;
        for (digit, top) in [(sec_units, 9), (sec_tens, 5), (min_units, 9), (min_tens, 9)] {
            match digit.checked_sub(1) {
                Some(less) => {
                    *digit = less;
                    break;
                }
                None => *digit = top,
            }
        }
        true
    }

    /// One point for `who`. ST `$9938` (player 1) and `$9956` (player 2), the
    /// one routine every score goes through: a body hit (`$c9ac`, `$11174`), a
    /// destroyed tile (`$a0b4`, `$a382`) and, once bonuses are modelled, a
    /// claimed one (`$9fb6`, `$a2a8`).
    ///
    /// The word is two decimal digits, a tens byte and a ones byte: ones 9
    /// carries. The tens byte is not bounded. `$9938` also counts player 1's
    /// points in binary at `$6d14`, which nothing here reads.
    pub fn award_point(&mut self, who: PlayerId) {
        let [tens, ones] = self.score[who.index()].to_be_bytes();
        let (tens, ones) = match ones.wrapping_add(1) {
            10 => (tens.wrapping_add(1), 0),
            ones => (tens, ones),
        };
        self.score[who.index()] = u16::from_be_bytes([tens, ones]);
    }
}

impl GameState {
    /// Pause or resume. ST `$6c57`, toggled by the `P` key (scancode `$19`).
    /// Nothing moves and the clock does not count while paused; the clock
    /// stops and restarts in the loop, after the VBL handler of the frame the
    /// key is seen in.
    pub fn set_paused(&mut self, paused: bool) {
        self.match_record.paused = paused;
    }

    /// The abandon key, escape. The match loop is left at the end of the
    /// current iteration with [`Outcome::Abandoned`] (`$97d0`), unless it was
    /// about to be left anyway.
    pub fn abandon(&mut self) {
        self.match_record.abandoning = true;
    }

    /// How the match ended, `None` while it runs.
    pub fn result(&self) -> Option<Outcome> {
        self.match_record.result
    }

    /// The main loop between the VBL handler and the passes: `$9732`-`$97e2`.
    /// False when nothing further happens this frame.
    pub(crate) fn loop_may_run(&mut self, iteration_starts: bool) -> bool {
        let record = &mut self.match_record;
        if record.result.is_some() {
            return false;
        }
        if record.paused {
            record.clock_held |= record.clock_running;
            record.clock_running = false;
            return false;
        }
        if record.clock_held {
            record.clock_running = true;
            record.clock_held = false;
        }
        // The end test closes an iteration. That is the frame the next one
        // starts in; an exit starts none, so it is also taken on the first
        // frame after the pass that earned it. An original whose last
        // iteration spans several frames leaves that much later.
        if iteration_starts || self.leaving() {
            self.end_test();
        }
        self.match_record.result.is_none()
    }

    /// `$9746`-`$975c` or `$97d0`: the next end test leaves the loop.
    fn leaving(&self) -> bool {
        self.sequences_done() || self.match_record.abandoning
    }

    /// `$9746`: one sequence in training. `$9756`: two, in every mode.
    fn sequences_done(&self) -> bool {
        self.finished
            >= if self.match_record.mode == Mode::Training {
                1
            } else {
                2
            }
    }

    /// ST `$9746`-`$97e2`, once per loop iteration.
    fn end_test(&mut self) {
        if !self.match_record.in_match {
            return;
        }
        let training = self.match_record.mode == Mode::Training;
        let finished = self.sequences_done();
        if !finished {
            // $9760-$9770: once a sequence has finished, time no longer counts.
            if self.match_record.time_up && self.finished == 0 {
                self.match_record.gong_rung = true; // $97a2
                self.time_up_verdict(training);
            }
            if !self.match_record.abandoning {
                return;
            }
        }
        // $949a. Escape also sets $6c5a, so no winner is shown.
        let winner = if self.players[0].round_over {
            PlayerId::One
        } else {
            PlayerId::Two
        };
        self.match_record.result = Some(if finished {
            Outcome::Winner(winner)
        } else {
            Outcome::Abandoned
        });
        // $97ea, $97f4.
        self.match_record.clock_running = false;
        self.match_record.in_match = false;
    }

    /// ST `$97a8`-`$97cc`: the won flag of one side and the lost flag of the
    /// other. The score words compare signed; equal ones leave both playing.
    fn time_up_verdict(&mut self, training: bool) {
        let [p1, p2] = self.match_record.score.map(|s| s as i16);
        let winner = match p1.cmp(&p2) {
            _ if training => PlayerId::One,
            std::cmp::Ordering::Greater => PlayerId::One,
            std::cmp::Ordering::Less => PlayerId::Two,
            std::cmp::Ordering::Equal => return,
        };
        self.players[winner.index()].round_over = true;
        self.players[1 - winner.index()].down = true;
    }
}

/// Far wall transfer: the thrower's own disc reaches the far bound uncaught
/// and possession passes to the other player. ST `$a5ea`-`$a5fa`
/// (`disc::Z_FAR`). The original skips it in training (`$a5e2`); the caller,
/// [`crate::disc::step`], holds that gate.
///
/// `players[1]` (P2) is the only one who ever serves in this game mode, so
/// the far wall (crossed outbound) is always P2's own disc transferring to
/// P1: `discs_out`/`disc_cap` move DOWN for `players[1]` and UP for
/// `players[0]`, in lockstep. `tests/fixtures/p1_walk.ndjson` frame 220:
/// `players[1]` 4,4 -> 3,3 and `players[0]` 0,0 -> 1,1 in the same tick as
/// `disc[0].own` flips 0 -> 255.
pub fn transfer_at_far_wall(players: &mut [Player; 2]) {
    players[1].discs_out = players[1].discs_out.saturating_sub(1);
    players[1].disc_cap = players[1].disc_cap.saturating_sub(1);
    players[0].discs_out = players[0].discs_out.saturating_add(1);
    players[0].disc_cap = players[0].disc_cap.saturating_add(1);
}

/// Near wall transfer: the exact mirror, ST `$a62c`-`$a63c`
/// (`disc::Z_NEAR`). A disc that transferred to player 1's ledger and
/// returns to the near wall uncaught passes back to player 2: `players[0]`
/// DOWN, `players[1]` UP.
///
/// Measured against `tests/fixtures/handover.ndjson`'s own recorded columns
/// (frame 339: `players[0]` 1,2 -> 0,1, `players[1]` 0,2 -> 1,3, as
/// `disc[1].own` flips 255 -> 0), not against a passing tracecheck replay --
/// see the module docs.
pub fn transfer_at_near_wall(players: &mut [Player; 2]) {
    players[0].discs_out = players[0].discs_out.saturating_sub(1);
    players[0].disc_cap = players[0].disc_cap.saturating_sub(1);
    players[1].discs_out = players[1].discs_out.saturating_add(1);
    players[1].disc_cap = players[1].disc_cap.saturating_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `p1_walk.ndjson` frame 220, the far wall: P2 4,4 -> 3,3, P1 0,0 -> 1,1.
    #[test]
    fn far_wall_moves_p2_down_and_p1_up() {
        let mut players = [Player::default(); 2];
        players[1].discs_out = 4;
        players[1].disc_cap = 4;
        transfer_at_far_wall(&mut players);
        assert_eq!((players[0].discs_out, players[0].disc_cap), (1, 1));
        assert_eq!((players[1].discs_out, players[1].disc_cap), (3, 3));
    }

    /// `handover.ndjson` frame 339, the near wall: P1 1,2 -> 0,1, P2 0,2 -> 1,3.
    #[test]
    fn near_wall_moves_p1_down_and_p2_up() {
        let mut players = [Player::default(); 2];
        players[0].discs_out = 1;
        players[0].disc_cap = 2;
        players[1].disc_cap = 2;
        transfer_at_near_wall(&mut players);
        assert_eq!((players[0].discs_out, players[0].disc_cap), (0, 1));
        assert_eq!((players[1].discs_out, players[1].disc_cap), (1, 3));
    }

    /// The two functions are exact mirrors of each other.
    #[test]
    fn far_and_near_are_mirrors() {
        let mut players = [Player::default(); 2];
        players[0].discs_out = 2;
        players[0].disc_cap = 3;
        players[1].discs_out = 5;
        players[1].disc_cap = 6;
        let before = players;
        transfer_at_far_wall(&mut players);
        transfer_at_near_wall(&mut players);
        assert_eq!(players, before);
    }
}
