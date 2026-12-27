//! `tracecheck --computed-opponent`: player 2's joystick byte and the random
//! generator (ST `$6c5d`) are computed by the simulation and compared with the
//! recording instead of being fed from it.
//!
//! # What is compared
//!
//! * `opponent.pass[k]`: the byte `$d2cc` leaves in `$6da1` in pass `k` of the
//!   frame, against the trace's `pass_ai[k]`.
//! * `rng`: `$6c5d` at the sample, against `rng_6c5d`. The traces sample it
//!   once per frame, not once per pass.
//!
//! # A VBL inside a pass
//!
//! `$6ab5`, the generator's stride, moves at the VBL. Where one falls between
//! two draws of a pass is CPU time: `<trace>.vbl.json`
//! (`scripts/vbl_draws.py`) gives, for each such pass, the draws before it.
//! The row then shows the generator as it stood there, and the next row what
//! the whole pass left; both are compared with the simulation's.
//!
//! # What is taken from the recording, once, to start
//!
//! The first row's `rng_6c5d`, `$6da1`, latch (`latch_id`,
//! `latch_prio`), `opp_6c60` and `$6d2b` (`end_flags`). The latched plan
//! (`$6dac`, its cursor and the watched disc) has no trace column: a trace that
//! starts in a manoeuvre needs it in a file beside it, `<trace>.ai.json`, whose
//! `source` says where each value came from.
//!
//! Nothing here reads the recording's opponent bytes or random values to drive
//! the simulation after that.

use std::path::Path;

use disc_core::ai::{Latch, PLAN_LEN, Step};
use disc_core::{GameState, Input, Opponent};
use serde::Deserialize;

use super::Check;

/// The columns of a trace row that only this mode reads.
#[derive(Deserialize)]
struct Row {
    #[serde(default)]
    rng_6c5d: Option<u8>,
    #[serde(default)]
    ai_6da1: u8,
    #[serde(default)]
    pass_ai: Vec<u8>,
    #[serde(default)]
    latch_id: Option<u32>,
    #[serde(default)]
    latch_prio: u8,
    /// `$6c60`. Only the match traces carry it.
    #[serde(default)]
    opp_6c60: Option<u8>,
    /// `+$0b`..`+$0d` of each player. Only the match traces carry it.
    #[serde(default)]
    end_flags: Option<[[u8; 3]; 2]>,
}

/// `<trace>.ai.json`: the part of the opponent's state at the first row that
/// the trace has no column for.
#[derive(Deserialize)]
struct Sidecar {
    /// The opponent number, for a trace with no `opp_6c60` column.
    #[serde(default)]
    opponent: Option<u8>,
    /// `$6dac` from the cursor's plan start; missing steps are [`Step::End`].
    plan: Vec<Step>,
    /// `$6dfc` as a step index into `plan`.
    #[serde(default)]
    at: usize,
    /// `$6e00` as a disc slot.
    #[serde(default)]
    watched: Option<usize>,
}

pub struct Computed {
    rows: Vec<Row>,
    start: Opponent,
    vbls: Vbls,
}

/// One pass a VBL fell inside: `<trace>.vbl.json`.
#[derive(Deserialize)]
struct Vbl {
    /// The trace row the pass is counted in.
    row: usize,
    /// Its number in that row's iteration.
    pass: usize,
    /// Draws of the opponent's decision before the VBL.
    draws: u32,
    /// The VBL falls inside the draw after those: after the `$da0e` spin's
    /// add, before its store.
    #[serde(default)]
    mid: bool,
}

/// The declared timing of a trace's VBLs inside passes: the only thing about
/// the generator that is not computed.
#[derive(Default)]
pub struct Vbls(Vec<Vbl>);

impl Vbls {
    /// The file beside the trace at `path`; none means none fell inside one.
    pub fn load(path: &Path) -> Result<Self, String> {
        let file = path.with_extension("vbl.json");
        match std::fs::read_to_string(&file) {
            Ok(s) => serde_json::from_str(&s)
                .map(Self)
                .map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    /// Before the frame that row `n` records is run.
    pub fn declare(&self, n: usize, state: &mut GameState) {
        if let Some(v) = self.0.iter().find(|v| v.row == n) {
            state.declare_vbl(v.pass, v.draws, v.mid);
        }
    }
}

/// `$6c5d` as the row's sample shows it: part way through the pass when the VBL
/// that took it fell inside one.
pub fn sampled_rng(state: &GameState) -> u8 {
    state.vbl.sample.unwrap_or(state.rng)
}

/// `$6da6`'s identity routine, as [`Latch`].
fn latch(id: u32) -> Result<Option<Latch>, String> {
    Ok(match id {
        0 => None,
        0xe222 => Some(Latch::Strike),
        0xe244 => Some(Latch::Shadow),
        0xe274 => Some(Latch::Throw),
        0xe290 => Some(Latch::Move),
        other => return Err(format!("unknown latch identity ${other:x}")),
    })
}

impl Computed {
    /// Read the mode's columns from the trace `text`, and the sidecar next to
    /// `path` if there is one.
    pub fn load(path: &Path, text: &str) -> Result<Self, String> {
        let rows: Vec<Row> = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
            .collect::<Result<_, _>>()?;
        let first = rows.first().ok_or("empty trace")?;
        if rows.iter().any(|r| r.rng_6c5d.is_none()) {
            return Err(format!(
                "{}: --computed-opponent needs the rng_6c5d column",
                path.display()
            ));
        }
        let id = first
            .latch_id
            .ok_or("--computed-opponent needs the latch_id column")?;

        let file = path.with_extension("ai.json");
        let sidecar: Option<Sidecar> = match std::fs::read_to_string(&file) {
            Ok(s) => {
                Some(serde_json::from_str(&s).map_err(|e| format!("{}: {e}", file.display()))?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let number = first
            .opp_6c60
            .or_else(|| sidecar.as_ref().and_then(|s| s.opponent))
            .ok_or_else(|| {
                format!(
                    "no opp_6c60 column and no \"opponent\" in {}",
                    file.display()
                )
            })?;

        let mut start = Opponent::new(number);
        start.stick = first.ai_6da1;
        start.in_play = first.end_flags.is_none_or(|f| f[1][0] & 0x80 != 0);
        if let Some(latch) = latch(id)? {
            let s = sidecar.ok_or_else(|| {
                format!(
                    "the trace starts in a manoeuvre (latch ${id:x}) and {} \
                     does not give its plan",
                    file.display()
                )
            })?;
            if s.plan.len() > PLAN_LEN {
                return Err(format!("{}: plan longer than {PLAN_LEN}", file.display()));
            }
            start.ai.latch = Some((latch, first.latch_prio));
            start.ai.plan[..s.plan.len()].copy_from_slice(&s.plan);
            start.ai.at = s.at;
            start.ai.watched = s.watched;
        }
        let vbls = Vbls::load(path)?;
        Ok(Computed { rows, start, vbls })
    }

    /// Hand the opponent and the generator to the simulation.
    pub fn seed(&self, state: &mut GameState) {
        state.rng = self.rows[0].rng_6c5d.unwrap_or_default();
        state.opponent = Some(self.start);
        // With every draw from `$6c5d` made, the bonus roll can be too.
        state.bonus.no_placement = false;
    }

    /// [`Vbls::declare`].
    pub fn declare(&self, n: usize, state: &mut GameState) {
        self.vbls.declare(n, state);
    }

    /// The comparisons for the frame that row `n` records. `before` is the
    /// state that frame started from, `passes` what it was driven with and
    /// `after` what it produced.
    ///
    /// The simulation only shows the last pass's byte, so earlier passes are
    /// read off a copy that runs that far and no further.
    pub fn checks(
        &self,
        n: usize,
        before: &GameState,
        passes: &[[Input; 2]],
        after: &GameState,
    ) -> Vec<Check> {
        let row = &self.rows[n];
        let mut v: Vec<Check> = (0..passes.len())
            .filter_map(|k| {
                let expected = *row.pass_ai.get(k)?;
                let got = if k + 1 == passes.len() {
                    after.opponent?.stick
                } else {
                    let mut probe = before.clone();
                    probe.tick_frame(&passes[..=k], 0);
                    probe.opponent?.stick
                };
                Some(Check {
                    field: format!("opponent.pass[{k}]"),
                    expected: expected.into(),
                    got: got.into(),
                })
            })
            .collect();
        v.push(Check {
            field: "rng".into(),
            expected: row.rng_6c5d.unwrap_or_default().into(),
            got: sampled_rng(after).into(),
        });
        v
    }

    /// `--resync rng`: take `$6c5d` from row `n`, so that draws by parts of the
    /// game the simulation does not have (the bonus mint) do not end the run.
    /// The opponent's bytes are still computed.
    pub fn resync_rng(&self, n: usize, state: &mut GameState) {
        state.rng = self.rows[n].rng_6c5d.unwrap_or(state.rng);
    }

    /// The latched manoeuvre on both sides at row `n`, for a divergence report.
    pub fn context(&self, n: usize, after: &GameState) -> String {
        let row = &self.rows[n];
        let got = after
            .opponent
            .and_then(|o| o.ai.latch)
            .map_or("none".into(), |(l, p)| format!("{l:?}/{p}"));
        let want = match latch(row.latch_id.unwrap_or(0)) {
            Ok(Some(l)) => format!("{l:?}/{}", row.latch_prio),
            _ => "none".into(),
        };
        format!(
            "latch at this frame: the ST {want}, disc-core {got}; $6c5d: the ST {}, disc-core {}",
            row.rng_6c5d.unwrap_or_default(),
            after.rng
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Computed;
    use crate::{Frame, drive, feed_disc_inputs, seed_from};
    use disc_core::GameState;
    use std::path::Path;

    const PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/match_idle.ndjson"
    );

    fn replay(text: &str, ticks: usize) -> GameState {
        let frames: Vec<Frame> = text
            .lines()
            .take(ticks + 1)
            .map(|l| serde_json::from_str(l).expect("fixture line"))
            .collect();
        let mut state = seed_from(&frames);
        Computed::load(Path::new(PATH), text)
            .expect("mode loads")
            .seed(&mut state);
        for w in frames.windows(2) {
            feed_disc_inputs(&mut state, &w[0].seed());
            drive(&mut state, &w[1], false).expect("pacing");
        }
        state
    }

    /// reference-validation, "Computed opponent": past the first row, what the
    /// recording holds for the opponent and the generator changes nothing.
    #[test]
    fn the_recorded_opponent_bytes_are_never_read() {
        let text = std::fs::read_to_string(PATH).expect("fixture");
        let spoiled: Vec<String> = text
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let mut row: serde_json::Value = serde_json::from_str(l).expect("json");
                if i > 0 {
                    let n = row["pass_ai"].as_array().expect("pass_ai").len();
                    row["pass_ai"] = vec![0x8a; n].into();
                    row["ai_6da1"] = 0x8a.into();
                    row["rng_6c5d"] = 1.into();
                }
                row.to_string()
            })
            .collect();
        assert_eq!(replay(&text, 100), replay(&spoiled.join("\n"), 100));
    }
}

#[cfg(test)]
mod training_stages {
    use super::{Computed, Vbls, sampled_rng};
    use crate::{Frame, checks, drive, feed_disc_inputs, seed_from};
    use disc_core::career::{Career, MatchResult};
    use disc_core::{GameState, MatchConfig, Mode};

    /// Under ST timing a match's first row can fall after `$96b6` and before
    /// that iteration's pass: it counts the pass in `updates` and records no
    /// byte for it. The replay has run the pass, so the row is not comparable;
    /// the next one shows what the pass left.
    fn sampled_before_the_first_pass(row: &serde_json::Value) -> bool {
        row["updates"] != 0 && row["pass_joy"].as_array().is_some_and(Vec::is_empty)
    }

    /// [`drive`] of row `n`, for a set-up match. Where row 0 precedes the
    /// first pass, the pass still runs under row 0's `$6ab4`, with the byte
    /// row 1 records for it.
    fn drive_set_up(
        state: &mut GameState,
        frames: &[Frame],
        mid: bool,
        n: usize,
    ) -> Vec<[disc_core::Input; 2]> {
        match n {
            0 if mid => {
                let passes = frames[1].passes(1);
                state.tick_frame(&passes, 1);
                passes
            }
            1 if mid => {
                state.tick_frame(&[], 0);
                state.loop_frames += 1;
                frames[1].passes(1)
            }
            _ => drive(state, &frames[n], false).expect("pacing").0,
        }
    }

    /// A row that opens a two-frame iteration can be sampled part way through
    /// its pass (ST timing only). A value that differs there is accepted when
    /// the next row, of the same iteration, shows the replay's.
    fn torn(timing: &str, frames: &[Frame], n: usize, state: &GameState, field: &str) -> bool {
        !timing.is_empty()
            && frames[n].outer != 0
            && frames.get(n + 1).is_some_and(|next| {
                next.outer == 0
                    && checks(next, state)
                        .iter()
                        .any(|c| c.field == field && c.expected == c.got)
            })
    }

    /// A retired disc's count (`$012582`) and a leaving barrier's (`$01243e`,
    /// in its draw `$12438`) are taken down by the draw, late in an iteration,
    /// so the row that opens a two-frame iteration can still hold the count
    /// before it: `tracecheck`'s `sampled_before_draw`, for a set-up match.
    /// Only one higher than the replay's, and only when the next row, of the
    /// same iteration, shows the replay's.
    fn before_draw(frames: &[Frame], n: usize, state: &GameState, c: &crate::Check) -> bool {
        (c.field.starts_with("discs[") && c.field.ends_with("].active")
            || c.field == "bonus.barrier")
            && c.expected == c.got + 1
            && torn("_st", frames, n, state, &c.field)
    }

    std::thread_local! {
        /// The counts [`before_draw`] has accepted on this thread.
        static EARLY_COUNTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// The generator as row `n` samples it. No tolerance: a VBL inside a pass
    /// is declared (`<trace>.vbl.json`), and the sample is then the value part
    /// way.
    fn assert_rng(rows: &[&str], n: usize, state: &GameState, stage: u8) {
        let row: serde_json::Value = serde_json::from_str(rows[n]).expect("json");
        assert_eq!(
            Some(u64::from(sampled_rng(state))),
            row["rng_6c5d"].as_u64(),
            "stage {stage} row {n}: rng"
        );
    }

    /// The training recordings made again under the oracle's ST timing
    /// (`training_st.provenance.md`), through the same checks.
    #[test]
    fn the_training_recordings_under_st_timing_replay() {
        stages_set_up_here("_st");
        stages_inherit("_st");
        stage_inherits_the_side("_st");
        target_practice("_st");
    }

    /// game-modes / "Training stages": stages 2 and 3 as `new_match` sets them
    /// up, driven with the recording's joystick from the first pass, against
    /// every compared value and the generator of every row of the original.
    /// Nothing of the state comes from the recording but what a replay always
    /// feeds (the disc owner byte) and the two inputs of the set-up: the frame
    /// counter and player 1's rating. Stage 1's trace starts mid-match, where
    /// only `tracecheck` can follow it.
    #[test]
    fn a_stage_set_up_here_plays_as_the_originals() {
        stages_set_up_here("");
    }

    fn stages_set_up_here(timing: &str) {
        let mut player_two_side = None;
        for stage in [2u8, 3] {
            let path = format!(
                "{}/../../tests/fixtures/training_stage{stage}{timing}.ndjson",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).expect("fixture");
            let rows: Vec<serde_json::Value> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("json"))
                .collect();
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("fixture line"))
                .collect();
            let vbl = u32::from(frames[0].vbl_6ab4);
            let mut state = GameState::new_match(MatchConfig::new(Mode::Training, 15 + stage), vbl);
            // What set-up does not write stays from the stage before: the
            // disc records ($aa50 only idles them, none in flight) and the
            // last mark's position, `$6e36`.
            state.bonus.pos = frames[0].seed().bonus.pos;
            state.discs = frames[0].seed().discs;
            assert!(state.discs.iter().all(|d| d.active == 0));
            // Nor player two's last side (`$6d28`), which the traces do not
            // hold: the stage before, as replayed here, left it.
            if let Some(side) = player_two_side {
                state.players[1].threw_left = side;
            }
            let lines: Vec<&str> = text.lines().collect();
            let mid = sampled_before_the_first_pass(&rows[0]);
            let path = format!(
                "{}/../../tests/fixtures/training_stage{stage}{timing}.ndjson",
                env!("CARGO_MANIFEST_DIR")
            );
            let vbls = Vbls::load(std::path::Path::new(&path)).expect("vbl sidecar");
            for (n, (row, frame)) in rows.iter().zip(&frames).enumerate() {
                if n > 0 {
                    feed_disc_inputs(&mut state, &frames[n - 1].seed());
                }
                vbls.declare(n, &mut state);
                drive_set_up(&mut state, &frames, mid, n);
                if n == 0 && sampled_before_the_first_pass(row) {
                    // Only a VBL inside the pass makes the generator comparable.
                    if state.vbl.sample.is_some() {
                        assert_rng(&lines, n, &state, stage);
                    }
                    continue;
                }
                for c in checks(frame, &state) {
                    if torn(timing, &frames, n, &state, &c.field) {
                        continue;
                    }
                    assert_eq!(c.got, c.expected, "stage {stage} row {n}: {}", c.field);
                }
                assert_rng(&lines, n, &state, stage);
            }
            player_two_side = Some(state.players[1].threw_left);
            // Training's one end sequence has ended the match.
            assert_eq!(state.finished, 1, "stage {stage}");
            assert!(state.result().is_some(), "stage {stage}");
        }
    }

    /// Opponent 15's challenge match set up by `GameState::new_match` and
    /// driven with the recorded joystick and timing: every compared value, the
    /// frame counter, the opponent's byte and the generator of every row. From
    /// the recording: the frame counter at set-up and the disc records the
    /// match before left. Returns the state after the last row.
    fn replay_from_set_up(rows: &[&str]) -> GameState {
        replay_set_up_paced(rows, false)
    }

    /// [`replay_from_set_up`], with `own_pacing` under `GameState::tick` alone:
    /// no recorded timing.
    fn replay_set_up_paced(rows: &[&str], own_pacing: bool) -> GameState {
        replay_against(15, &Vbls::default(), rows, own_pacing)
    }

    /// [`replay_set_up_paced`] against another computer player, with the VBLs
    /// inside passes declared.
    fn replay_against(opponent: u8, vbls: &Vbls, rows: &[&str], own_pacing: bool) -> GameState {
        let frames: Vec<Frame> = rows
            .iter()
            .map(|l| serde_json::from_str(l).expect("fixture line"))
            .collect();
        let vbl = u32::from(frames[0].vbl_6ab4);
        let mut state = GameState::new_match(MatchConfig::new(Mode::Challenge, opponent), vbl);
        state.discs = frames[0].seed().discs;
        // `$6cb0` / `$6d30`, which set-up leaves (`Carried::cells`). A first
        // match after a boot holds none, which is what `new_match` gives.
        for (player, before) in state.players.iter_mut().zip(frames[0].seed().players) {
            if before.grid_cell != 0 {
                player.grid_cell = before.grid_cell;
            }
        }
        let mid = sampled_before_the_first_pass(&serde_json::from_str(rows[0]).expect("json"));
        for (n, (line, frame)) in rows.iter().zip(&frames).enumerate() {
            let row: serde_json::Value = serde_json::from_str(line).expect("json");
            if n > 0 {
                feed_disc_inputs(&mut state, &frames[n - 1].seed());
            }
            // The rest of a pass a VBL fell inside shows in this row.
            let cut = state.vbl.sample.is_some();
            vbls.declare(n, &mut state);
            let passes = if mid {
                drive_set_up(&mut state, &frames, mid, n)
            } else {
                drive(&mut state, frame, own_pacing).expect("pacing").0
            };
            // Under ST timing set-up is longer: its first VBL falls inside the
            // first iteration, before the pass, so row 0 is half set up and
            // there is nothing in it to compare.
            if n == 0 && mid {
                continue;
            }
            for c in checks(frame, &state) {
                // A row whose VBL fell inside a pass holds what the rest of the
                // pass has not yet written; the next row must show it.
                if state.vbl.sample.is_some() && torn("_st", &frames, n, &state, &c.field) {
                    continue;
                }
                if before_draw(&frames, n, &state, &c) {
                    EARLY_COUNTS.set(EARLY_COUNTS.get() + 1);
                    continue;
                }
                assert_eq!(c.got, c.expected, "row {n}: {}", c.field);
            }
            assert_eq!(state.frame, u32::from(frame.vbl_6ab4), "row {n}");
            assert_eq!(
                u64::from(sampled_rng(&state)),
                row["rng_6c5d"].as_u64().expect("rng"),
                "row {n}: rng"
            );
            let bytes = row["pass_ai"].as_array().expect("pass_ai");
            if let Some(last) = bytes.last() {
                if !(cut && passes.is_empty()) {
                    assert_eq!(passes.len(), bytes.len(), "row {n}");
                }
                let stick = state.opponent.expect("computer").stick;
                assert_eq!(Some(u64::from(stick)), last.as_u64(), "row {n}: stick");
            }
        }
        state
    }

    /// round-rules / match set-up: the entrance of the set-up recording, the
    /// two-frame first iteration included.
    #[test]
    fn a_match_set_up_here_enters_as_the_originals() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_entrance.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        // Row 39 is set-up's frame: the rows before are the old match.
        let rows: Vec<&str> = text.lines().skip(39).collect();
        replay_from_set_up(&rows);
    }

    /// The same under ST timing (`match_st.provenance.md`): set-up's frame is
    /// row 38.
    #[test]
    fn a_match_set_up_here_enters_as_the_originals_under_st_timing() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_entrance_st.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let rows: Vec<&str> = text.lines().skip(38).collect();
        replay_from_set_up(&rows);
    }

    /// A whole match, set-up to exit: the generator as the match leaves it and
    /// the stride twenty frames later are what `$11782` finds, and what
    /// `Career::finish` is given.
    #[test]
    fn a_whole_match_set_up_here_leaves_the_originals_generator() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_whole.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let rows: Vec<&str> = text.lines().collect();
        let at = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_whole.progression.json"
        );
        let at: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(at).expect("fixture")).expect("json");
        let state = replay_from_set_up(&rows);
        assert!(state.result().is_some());
        assert_eq!(Some(u64::from(state.rng)), at["rng_6c5d"].as_u64());
        // The rows end three past the one that leaves the loop; the screen
        // wipe then takes twenty frames (`$97ee`-`$980e`).
        let exit = state.frame - 3;
        assert_eq!(Some(u64::from(exit) + 20), at["vbl_6ab4"].as_u64());
    }

    /// The screen wipe Hatari measures, in VBLs from the loop's exit to
    /// `$11782`, over the endings `tag` names
    /// (`tests/fixtures/wipe_hatari.ndjson`).
    fn hatari_wipe(tag: &str) -> u64 {
        include_str!("../../../tests/fixtures/wipe_hatari.ndjson")
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
            .find(|r| r["tag"] == tag)
            .and_then(|r| r["next"].as_u64())
            .expect("the ending")
    }

    /// Whole matches recorded under ST timing (`match_whole_st*.provenance.md`):
    /// three input seeds, set-up to exit, as
    /// [`a_whole_match_set_up_here_leaves_the_originals_generator`].
    #[test]
    fn whole_matches_under_st_timing_replay_from_set_up() {
        // The screen wipe (`$97ee`-`$980e`) takes what it takes on Hatari:
        // 20 VBLs when no sample plays at the exit, 28 when one plays all
        // through. None does in these three.
        let (silent, playing) = (hatari_wipe("time_up"), hatari_wipe("escape_in_a_sound"));
        assert_eq!((silent, playing), (20, 28));
        for name in ["match_whole_st", "match_whole_st_11", "match_whole_st_5"] {
            let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");
            let text = std::fs::read_to_string(format!("{dir}/{name}.ndjson")).expect("fixture");
            let at: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(format!("{dir}/{name}.progression.json"))
                    .expect("fixture"),
            )
            .expect("json");
            let state = replay_from_set_up(&text.lines().collect::<Vec<_>>());
            assert!(state.result().is_some(), "{name}");
            assert_eq!(
                Some(u64::from(state.rng)),
                at["rng_6c5d"].as_u64(),
                "{name}"
            );
            let exit = u64::from(state.frame - 3);
            assert_eq!(Some(exit + silent), at["vbl_6ab4"].as_u64(), "{name}");
        }
    }

    /// Rows on which a catch's countdown is sampled before the draw
    /// ([`before_draw`]), which stopped a replay: input seeds 36 (rows 270 to
    /// 274) and 38 (row 198), and the same for the barrier leaving in input
    /// seed 15 (row 340). Seeds 6 and 21, which used to hold them, are
    /// still replayed to their last row (`match_whole_st.provenance.md`).
    #[test]
    fn a_count_sampled_before_the_draw_does_not_stop_a_match() {
        for (name, text, sampled_early) in [
            (
                "match_whole_st_15",
                include_str!("../../../tests/fixtures/match_whole_st_15.ndjson"),
                true,
            ),
            (
                "match_whole_st_36",
                include_str!("../../../tests/fixtures/match_whole_st_36.ndjson"),
                true,
            ),
            (
                "match_whole_st_38",
                include_str!("../../../tests/fixtures/match_whole_st_38.ndjson"),
                true,
            ),
            (
                "match_whole_st_6",
                include_str!("../../../tests/fixtures/match_whole_st_6.ndjson"),
                false,
            ),
            (
                "match_whole_st_21",
                include_str!("../../../tests/fixtures/match_whole_st_21.ndjson"),
                false,
            ),
        ] {
            let rows: Vec<&str> = text.lines().collect();
            let before = EARLY_COUNTS.get();
            replay_from_set_up(&rows);
            assert!(!sampled_early || EARLY_COUNTS.get() > before, "{name}");
        }
    }

    /// Input seed 32's first 390 rows: at row 381 fire alone, after down is
    /// let go with a disc in hand, only runs the tail (`$f30a`), and the
    /// down sequence running out there puts the player back to idle.
    #[test]
    fn a_depth_sequence_runs_out_with_fire_held() {
        let text = include_str!("../../../tests/fixtures/match_whole_st_32.ndjson");
        replay_from_set_up(&text.lines().collect::<Vec<_>>());
    }

    /// Opponent 18's blind throw spins on a stride of `$20` in this match, at
    /// row 796 (`match_spin_st.provenance.md`): with the draws before the VBL
    /// declared, the generator and the stick after are the simulation's own,
    /// on that row and every later one.
    #[test]
    fn a_match_whose_blind_throw_spins_replays_from_set_up() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_spin_st.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let rows: Vec<&str> = text.lines().collect();
        let vbls = Vbls::load(std::path::Path::new(path)).expect("vbl sidecar");
        replay_against(18, &vbls, &rows, false);
        // With a wrong count the generator cannot follow. (No count at all
        // takes the simulation's default, which is now close enough to this
        // spin's to give the same generator.)
        let wrong = Vbls(vec![crate::computed::Vbl {
            row: 796,
            pass: 0,
            draws: 1,
            mid: false,
        }]);
        assert!(std::panic::catch_unwind(|| replay_against(18, &wrong, &rows, false)).is_err());
    }

    /// Opponent 18's spin at row 796 of input seed 206, 1,760 draws before the
    /// VBL: the one VBL ends it, and no second one is supplied a draw or two
    /// short of the count that stands for an undeclared one.
    #[test]
    fn a_declared_spin_takes_one_vbl() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_whole_st_18_206.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let vbls = Vbls::load(std::path::Path::new(path)).expect("vbl sidecar");
        replay_against(18, &vbls, &text.lines().collect::<Vec<_>>(), false);
    }

    /// Opponent 18, input seed 205, row 876: the VBL falls between the blind
    /// spin's `add.b` and its store, so that draw keeps the old stride and the
    /// row's sample holds the generator from before it. Between two draws, the
    /// same count does not follow the original.
    #[test]
    fn a_vbl_inside_a_spin_s_draw_keeps_the_old_stride() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_whole_st_18_205.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let rows: Vec<&str> = text.lines().collect();
        let vbls = Vbls::load(std::path::Path::new(path)).expect("vbl sidecar");
        replay_against(18, &vbls, &rows, false);
        let mut between = Vbls::load(std::path::Path::new(path)).expect("vbl sidecar");
        let inside: Vec<usize> = between.0.iter().filter(|v| v.mid).map(|v| v.row).collect();
        assert_eq!(inside, [876]);
        for v in &mut between.0 {
            v.mid = false;
        }
        assert!(std::panic::catch_unwind(|| replay_against(18, &between, &rows, false)).is_err());
    }

    /// Opponent 14, input seed 204: at row 356 player one is struck down again
    /// with the knockdown's first cell already copied (`$6ce4`), so the handler
    /// finds nothing new (`$10562`) and does not sink them a row (row 359).
    #[test]
    fn a_second_knockdown_does_not_sink_on_the_cell_already_shown() {
        let text = include_str!("../../../tests/fixtures/match_whole_st_14_204.ndjson");
        replay_against(
            14,
            &Vbls::default(),
            &text.lines().collect::<Vec<_>>(),
            false,
        );
    }

    /// The first match after a boot: `$6cb0` and `$6d30` are 0 at its set-up,
    /// and the opponent's first decision reads them. Nothing of the cells comes
    /// from the recording (`replay_against` takes none where its row holds 0).
    #[test]
    fn a_first_match_finds_no_cell_stored() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_whole_st_first.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let vbls = Vbls::load(std::path::Path::new(path)).expect("vbl sidecar");
        replay_against(15, &vbls, &text.lines().collect::<Vec<_>>(), false);
    }

    /// `match_walk`'s recipe under ST timing (`match_walk_st.provenance.md`).
    #[test]
    fn another_match_under_st_timing_replays_from_set_up() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_walk_st.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        replay_from_set_up(&text.lines().collect::<Vec<_>>());
    }

    /// The first iteration's two frames are the simulation's own: with no
    /// recorded timing, both matches set up here keep every value and the
    /// generator up to the next iteration the original takes two frames over.
    #[test]
    fn own_pacing_from_set_up_holds_until_the_loop_falls_behind() {
        for name in ["match_whole", "match_walk"] {
            let path = format!(
                "{}/../../tests/fixtures/{name}.ndjson",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).expect("fixture");
            let rows: Vec<&str> = text.lines().collect();
            // Row 1 is the first iteration's second frame; the next row with no
            // iteration of its own is the first the CPU's load made long.
            let outer = |line: &&str| {
                serde_json::from_str::<serde_json::Value>(line).expect("json")["outer"] != 0
            };
            assert!(!outer(&rows[1]), "{name}");
            let long = 2 + rows[2..]
                .iter()
                .position(|l| !outer(l))
                .expect("a long one");
            assert!(long > 100, "{name}: {long}");
            replay_set_up_paced(&rows[..long], true);
        }
    }

    /// A joystick report that lands while the player dispatcher runs: the
    /// trace's `pass_joy` is the byte after it, `pass_read` the byte the
    /// player read. The replay follows the original with the second, and
    /// leaves it on that row with the first.
    #[test]
    fn a_report_landing_in_the_dispatcher_replays_from_the_byte_read() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_report.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let rows: Vec<&str> = text.lines().collect();
        replay_from_set_up(&rows);

        let spoiled: Vec<String> = rows
            .iter()
            .map(|l| {
                let mut row: serde_json::Value = serde_json::from_str(l).expect("json");
                row.as_object_mut().expect("a row").remove("pass_read");
                row.to_string()
            })
            .collect();
        let spoiled: Vec<&str> = spoiled.iter().map(String::as_str).collect();
        assert!(std::panic::catch_unwind(|| replay_from_set_up(&spoiled)).is_err());
    }

    /// Another match's first 230 rows: player 1 walks left toward a tile that
    /// collapses on the way, and the walk probe of the iteration that clears it
    /// already holds the animation (row 201).
    #[test]
    fn a_walk_probe_sees_the_floor_its_own_iteration_cleared() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/match_walk.ndjson"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        replay_from_set_up(&text.lines().collect::<Vec<_>>());
    }

    /// One session's three training stages. The first, which the recording
    /// enters mid-match, is seeded from its first row; the other two are set up
    /// by [`Career`] from what the simulation's own stage before left, with
    /// nothing from the recording but the frame counter.
    #[test]
    fn each_stage_inherits_what_the_one_before_left() {
        stages_inherit("");
    }

    fn stages_inherit(timing: &str) {
        let read = |stage: u8| {
            let path = format!(
                "{}/../../tests/fixtures/training_chain{stage}{timing}.ndjson",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(&path).expect("fixture");
            (path, text)
        };
        let mut career = Career::default();
        career.start_training(0).expect("a character");
        for stage in 1..=3u8 {
            let (path, text) = read(stage);
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("fixture line"))
                .collect();
            let computed = Computed::load(std::path::Path::new(&path), &text).expect("mode loads");
            let mut state = if stage == 1 {
                let mut state = seed_from(&frames);
                computed.seed(&mut state);
                state
            } else {
                career
                    .set_up(u32::from(frames[0].vbl_6ab4))
                    .expect("a game in progress")
            };
            let mid = stage > 1
                && sampled_before_the_first_pass(
                    &serde_json::from_str(text.lines().next().expect("a row")).expect("json"),
                );
            let lines: Vec<&str> = text.lines().collect();
            for (n, (line, frame)) in text.lines().zip(&frames).enumerate() {
                if stage == 1 && n == 0 {
                    continue;
                }
                if n > 0 {
                    feed_disc_inputs(&mut state, &frames[n - 1].seed());
                }
                computed.declare(n, &mut state);
                let before = state.clone();
                let passes = drive_set_up(&mut state, &frames, mid, n);
                let mut all = checks(frame, &state);
                // Where the first pass ran at row 0, the state before row 1
                // is not the one the opponent decided from.
                if !(mid && n == 1) {
                    all.extend(computed.checks(n, &before, &passes, &state));
                }
                let row: serde_json::Value = serde_json::from_str(line).expect("json");
                if n == 0 && sampled_before_the_first_pass(&row) {
                    if state.vbl.sample.is_some() {
                        assert_rng(&lines, n, &state, stage);
                    }
                    continue;
                }
                for c in all {
                    if torn(timing, &frames, n, &state, &c.field) {
                        continue;
                    }
                    assert_eq!(c.got, c.expected, "stage {stage} row {n}: {}", c.field);
                }
                assert_rng(&lines, n, &state, stage);
            }
            // The third stage's rows stop after the serves.
            if stage < 3 {
                let result = MatchResult::from_record(&state.match_record).expect("a result");
                career.keep(&state);
                let mut rng = state.rng;
                career.finish(result, &mut rng, state.frame as u8);
            }
        }
    }

    /// Two stages of one session in which player 1's last side (`$6ca8`)
    /// shows: stage 1 leaves it to the right, and stage 2 opens with up and
    /// fire before any walk. Set up from the simulation's own stage 1.
    #[test]
    fn a_stage_inherits_player_ones_last_side() {
        stage_inherits_the_side("");
    }

    fn stage_inherits_the_side(timing: &str) {
        let read = |stage: u8| {
            let path = format!(
                "{}/../../tests/fixtures/training_side{stage}{timing}.ndjson",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(&path).expect("fixture");
            (path, text)
        };
        let mut career = Career::default();
        career.start_training(0).expect("a character");
        for stage in 1..=2u8 {
            let (path, text) = read(stage);
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("fixture line"))
                .collect();
            let computed = Computed::load(std::path::Path::new(&path), &text).expect("mode loads");
            let mut state = if stage == 1 {
                let mut state = seed_from(&frames);
                computed.seed(&mut state);
                state
            } else {
                assert!(career.carried.last_right[0], "stage 1 ends to the right");
                career
                    .set_up(u32::from(frames[0].vbl_6ab4))
                    .expect("a game in progress")
            };
            let lines: Vec<&str> = text.lines().collect();
            for (n, (line, frame)) in text.lines().zip(&frames).enumerate() {
                if stage == 1 && n == 0 {
                    continue;
                }
                if n > 0 {
                    feed_disc_inputs(&mut state, &frames[n - 1].seed());
                }
                computed.declare(n, &mut state);
                let before = state.clone();
                let (passes, _) = drive(&mut state, frame, false).expect("pacing");
                let mut all = checks(frame, &state);
                all.extend(computed.checks(n, &before, &passes, &state));
                let row: serde_json::Value = serde_json::from_str(line).expect("json");
                if n == 0 && sampled_before_the_first_pass(&row) {
                    continue;
                }
                for c in all {
                    if torn(timing, &frames, n, &state, &c.field) {
                        continue;
                    }
                    assert_eq!(c.got, c.expected, "stage {stage} row {n}: {}", c.field);
                }
                assert_rng(&lines, n, &state, stage);
            }
            if stage == 1 {
                let result = MatchResult::from_record(&state.match_record).expect("a result");
                career.keep(&state);
                let mut rng = state.rng;
                career.finish(result, &mut rng, state.frame as u8);
            }
        }
    }

    /// The target practice stage, which the recording enters mid-match: seeded
    /// from its first row, every compared value and the generator to the end.
    /// A mark goes out, is claimed for a point and the player falls.
    #[test]
    fn the_target_practice_stage_replays() {
        target_practice("");
    }

    fn target_practice(timing: &str) {
        let path = format!(
            "{}/../../tests/fixtures/training_stage1{timing}.ndjson",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).expect("fixture");
        let frames: Vec<Frame> = text
            .lines()
            .map(|l| serde_json::from_str(l).expect("fixture line"))
            .collect();
        let computed = Computed::load(std::path::Path::new(&path), &text).expect("mode loads");
        let mut state = seed_from(&frames);
        computed.seed(&mut state);
        for (n, w) in frames.windows(2).enumerate() {
            feed_disc_inputs(&mut state, &w[0].seed());
            computed.declare(n + 1, &mut state);
            let before = state.clone();
            let (passes, _) = drive(&mut state, &w[1], false).expect("pacing");
            let mut all = checks(&w[1], &state);
            all.extend(computed.checks(n + 1, &before, &passes, &state));
            for c in all {
                if torn(timing, &frames, n + 1, &state, &c.field) {
                    continue;
                }
                assert_eq!(c.got, c.expected, "row {}: {}", n + 1, c.field);
            }
        }
        assert_eq!(state.match_record.score, [1, 0]);
        assert!(state.result().is_some());
    }
    #[test]
    #[ignore]
    fn zz_scan() {
        let dir = std::env::var("SCAN_DIR").expect("SCAN_DIR");
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .expect("dir")
            .map(|e| e.expect("e").path())
            .filter(|p| p.extension().is_some_and(|x| x == "ndjson"))
            .collect();
        names.sort();
        std::panic::set_hook(Box::new(|_| {}));
        for path in names {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let opp: u8 = stem
                .split('_')
                .find_map(|x| x.strip_prefix('o'))
                .map_or(15, |x| x.parse().expect("opp"));
            let text = std::fs::read_to_string(&path).expect("t");
            let rows: Vec<&str> = text.lines().collect();
            let vbls = Vbls::load(&path).expect("vbl");
            let r = std::panic::catch_unwind(|| {
                replay_against(opp, &vbls, &rows, false);
            });
            if let Err(e) = r {
                let m = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                println!("FAIL {stem} rows={} {}", rows.len(), m.replace('\n', " | "));
            } else {
                println!("ok {stem} rows={}", rows.len());
            }
        }
    }
}
