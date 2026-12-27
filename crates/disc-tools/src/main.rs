//! `tracecheck` -- replay an Atari ST trace against `disc-core` and report the
//! **first** divergence.
//!
//! Bead `discr-3g6`.
//!
//! # What it does
//!
//! 1. Reads an NDJSON trace (one JSON object per line, one line per frame,
//!    sampled at `PC == $8198` -- i.e. *before* the VBL handler's
//!    `addq.w #1,$6ab4`, so a record is the state the tick is about to consume).
//! 2. Seeds a [`GameState`] from frame 0 of the trace.
//! 3. Drives [`GameState::tick`] forward, deriving each frame's [`Input`] from
//!    the trace's own `joy_6c58` history.
//! 4. Compares exactly the rows marked `compared` in `docs/state-schema.md`,
//!    reports the first mismatch as `(frame, field, expected, got)` and stops.
//!
//! Divergence-first, not a pass/fail tally: a tally over a diverged simulation
//! counts noise. The first mismatch is the only one with a cause you can chase,
//! which is the standard `reports/` sets for the oracle diffs.
//!
//! # Waived rows and `--skip-waived`
//!
//! `docs/state-schema.md` marks `players[1].*` `waived:discr-b6x`. Those rows
//! *cannot* match: `disc-core` takes player 2's `Input` from its caller and the
//! trace carries no `$6c59` column, so p2 stands still while the ST walks it.
//! By default they are still compared, and the run therefore always stops on
//! frame 1 -- which hides every number worth having.
//!
//! `--skip-waived` **resyncs** the waived rows from the trace after each tick
//! instead of comparing them, so a waived row can neither fail nor poison the
//! next tick, and the run continues to the first divergence among `compared`
//! rows. The default is unchanged and both modes say which one is in force.
//!
//! `--resync <FIELD>` extends that to any field path, for measuring past a
//! divergence that already has an owning bead. `--min-agree <N>` turns the
//! measured prefix into a regression gate -- exit 0 at or above `N` matched
//! ticks, still printing the divergence -- the same idiom
//! `scripts/oracle_diff.py` uses for the oracle's 275-frame boundary.
//!
//! # `--computed-opponent`
//!
//! By default player 2's joystick is the recording's `$6da1`. With this flag
//! the simulation runs `$d2cc` itself and draws from its own `$6c5d`, and both
//! are compared instead: see [`computed`].
//!
//! # Input decoding (ST `$6c58`)
//!
//! Direction bits are `$01` up, `$02` down, `$04` left, `$08` right, fire
//! `$80`, and a pass is fed the recorded byte as the original's dispatcher left
//! it: a fire that a walk used up (`bclr #7`) is already gone. `--latch` leaves
//! that to the simulation.
//!
//! Player 2 in a two-player trace is the other joystick (`pass_joy2`); against
//! the computer it is `$6da1`, or `--computed-opponent`.

#[cfg(test)]
mod bodies_runs;
mod computed;
#[cfg(test)]
mod effects_runs;
mod sounds;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use disc_core::bonus::{self, Bonus, Held};
use disc_core::{
    DISC_SLOTS, DirBits, DiscSlot, Event, FireLatch, GameState, Input, Mode, Player, TILE_CELLS,
    Tile,
};
use serde::Deserialize;

/// `docs/state-schema.md`, "Compared fields": 39 rows marked `compared`.
///
/// 18 through Part 10, +2 in Part 12 (discr-ovl.3, the far bank's
/// `tiles_far[n].tile_type`/`.hp`), +2 in Part 12 (discr-st8,
/// `players[0].discs_out`/`.disc_cap`), +3 in Part 12 (discr-rxx.1,
/// `players[0].anim_cursor`/`.x_delta`/`.hit_box`), +4 (falling group 3, the
/// end flags and `finished`), +1 (round-rules 3, `match_record.score`), +5
/// (bonus-system 2 and 3: the countdown, the code on offer and player 2's
/// held power), +4
/// (round-rules 4, the clock and time-up), +3 (bonus-system 6, the barrier and
/// the object's position and life). The
/// three animation rows cover both players since `live-opponent-animation`
/// group 3, which adds no row.
const SCHEMA_COMPARED: usize = 42;
/// `docs/state-schema.md`, "Waived and excluded": 10 rows marked `waived:`.
///
/// 17 through Part 10, -2 in Part 12 (discr-ovl.3: the far bank's rows moved
/// to compared), -1 in Part 12 (discr-st8: `disc_cap`'s standalone row folded
/// into compared/players[1].*), -3 in Part 12 (discr-rxx.1: the generic
/// `anim_cursor`/`hit_box`/`x_delta` rows split by player, player 1's moving
/// to compared and player 2's folding into `players[1].*`, same shape as
/// `disc_cap`'s fold), -1 in bonus-system 2 (what places a bonus is modelled).
const SCHEMA_WAIVED: usize = 10;
/// `docs/state-schema.md`, "Waived and excluded": 5 rows marked `excluded:`.
const SCHEMA_EXCLUDED: usize = 5;
/// The clock of a trace with no clock columns. Such a trace does not say how
/// much time was left, only, by being a match in play, that it had not run out:
/// its timed powers count on every frame (`bonus_code1.ndjson`, `code_6d9c`),
/// which `$8230` does not reach on the frame the clock finds 0:00. 0:00 here
/// would end time every 50th frame and skip that frame's count, so the replay
/// takes the longest clock the record holds, which no window reaches. Nothing
/// compares it: the clock rows are listed as not in the trace.
const CLOCK_NOT_RECORDED: [u8; 4] = [9, 9, 5, 9];
/// serde default for [`Frame::updates`]: a trace recorded before Part 11f has no
/// column, and every such trace ran exactly one pass per frame.
const fn one() -> u16 {
    1
}

/// The trace a bare invocation replays: the committed golden fixture, which is
/// the one `mise run core-check` gates on first and the only one guaranteed to
/// be present in a clean clone.
const DEFAULT_TRACE: &str = "tests/fixtures/golden.ndjson";

/// Compared rows a trace may carry no column for; see [`Frame`].
///
/// Part 10 added `vy` and `dmg` to the oracle's emitter, so a freshly generated
/// trace has both and this list is empty for it. A trace recorded before that
/// still loads -- the columns default -- and is reported as missing them, which
/// is why this is computed per trace rather than being a constant.
fn not_in_trace(f: &Frame) -> Vec<&'static str> {
    let mut v = Vec::new();
    if f.disc.iter().all(|d| d.dmg.is_none()) {
        v.push("discs[n].damage (disc+$16)");
    }
    // Part 12 (discr-ovl.3): the far bank ($7596) rides in on `banks`, which
    // Part 10e's oracle already emits unconditionally (both banks, 32 pairs)
    // -- but a trace minted before then has no column at all, same shape as
    // `dmg` above. Two rows, matching `tiles[n].tile_type`/`tiles[n].hp`'s
    // own split in docs/state-schema.md.
    if f.banks.is_empty() {
        v.push("tiles_far[n].tile_type (banks $7596)");
        v.push("tiles_far[n].hp (banks $7596)");
    }
    if f.grid.len() < TILE_CELLS {
        v.push("tiles[16] (walk copy at $7696)");
    }
    if f.end_flags.is_none() {
        v.push("players[n].down (+$0c)");
        v.push("players[n].round_over (+$0d)");
        v.push("players[n].end_done (+$0b)");
    }
    if f.finished.is_none() {
        v.push("finished ($6c83)");
    }
    if f.score.is_none() {
        v.push("match_record.score ($6d12, $6d92)");
    }
    if f.clock.is_none() {
        v.push("match_record.clock ($6c7c)");
        v.push("match_record.clock_sub ($6c81)");
        v.push("match_record.clock_running ($6c80)");
        v.push("match_record.time_up ($6c82)");
    }
    if f.gate_6e3c.is_none() {
        v.push("bonus.countdown ($6e3c)");
    }
    if f.mint_6e3a.is_none() {
        v.push("bonus.code ($6e3a)");
    }
    if f.barrier_6e17.is_none() {
        v.push("bonus.barrier ($6e17)");
    }
    if f.pos_6e36.is_none() {
        v.push("bonus.pos ($6e36)");
    }
    if f.life_6e38.is_none() {
        v.push("bonus.life ($6e38)");
    }
    if f.bonus_6d9a.is_none() {
        v.push("bonus.held[1].code ($6d9a)");
    }
    if f.code_6d9e.is_none() {
        v.push("bonus.held[1].uses ($6d9e)");
    }
    if f.code_6d9c.is_none() {
        v.push("bonus.held[1].frames ($6d9c)");
    }
    v
}

/// The `waived:` rows of `docs/state-schema.md` that name a field path this
/// tool builds a [`Check`] for, as `(field-path prefix, bead)`.
///
/// Nine of the other waived rows are `--` rows: ST behaviour `disc-core` does
/// not model at all, with no field of its own to resync. They shorten the run
/// (see `reports/core-report.md`) but there is nothing here to skip. The
/// remaining named rows (`discs[n].aim`, `anim_cursor`, `throw_dir_kind`/
/// `throw_damage`, `hit_box`, `reach`, `x_delta`) resync only via `--resync`,
/// naming their own path explicitly -- `players[0].discs_out`/`disc_cap`
/// came off this list entirely in discr-st8 (Part 12/round): both are
/// compared now, not waived.
const WAIVED: [(&str, &str); 1] = [("players[1].", "discr-b6x")];

/// ST `$6c58` direction bits (`$01` up, `$02` down, `$04` left, `$08` right).
const JOY_DIR_MASK: u8 = 0x0f;
/// ST `$6c58` fire bit, cleared on use by `bclr #7`.
const JOY_FIRE_BIT: u8 = 0x80;

#[derive(Parser)]
#[command(
    name = "tracecheck",
    about = "Replay an ST trace against disc-core and report the first divergence."
)]
struct Cli {
    /// NDJSON trace to replay. Defaults to the golden fixture, so a bare
    /// `cargo run -p disc-tools` replays it rather than failing on a missing
    /// argument -- the run's own header always says which trace it read.
    #[arg(default_value = DEFAULT_TRACE)]
    trace: PathBuf,
    /// Take no pass or iteration counts from the trace: every frame runs one
    /// pass and one loop iteration, as in play. Only a trace in which the
    /// original never fell behind can agree. Without it the trace's `outer`
    /// column declares which frames start an iteration.
    #[arg(long)]
    own_pacing: bool,
    /// Compute player 2's joystick byte and the random generator instead of
    /// taking them from the trace, and compare both. Needs `rng_6c5d` and
    /// `latch_id`, and `<trace>.ai.json` when the trace starts in a manoeuvre.
    #[arg(long)]
    computed_opponent: bool,
    /// Feed the two controller bytes as reports into a latch and leave the
    /// clearing of fire to the simulation, instead of taking the recorded
    /// byte with fire already cleared. Needs `pass_in` and `pass_out`, and a
    /// two-player trace.
    #[arg(long, conflicts_with_all = ["computed_opponent", "own_pacing"])]
    latch: bool,
    /// Stop after this many ticks instead of running the whole trace.
    #[arg(long, value_name = "N")]
    frames: Option<usize>,
    /// Resync the schema's waived rows from the trace each tick instead of
    /// comparing them, so the run reaches the first divergence among the
    /// `compared` rows. Off by default.
    #[arg(long)]
    skip_waived: bool,
    /// Also resync any field whose path starts with this, e.g.
    /// `players[0].state_index`. Repeatable. For measuring past a divergence
    /// that already has an owning bead.
    #[arg(long, value_name = "FIELD")]
    resync: Vec<String>,
    /// Exit 0 when at least N ticks matched, still printing the divergence.
    /// Without it any divergence exits 1.
    #[arg(long, value_name = "N")]
    min_agree: Option<usize>,
    /// Print every compared field whose path starts with this, ST value against
    /// `disc-core`'s, for each tick in the range given by `--from`/`--frames`.
    ///
    /// For localising a divergence rather than measuring one: a lag shows up as
    /// a column that is right but shifted, which a first-divergence report
    /// cannot distinguish from a wrong rule.
    #[arg(long, value_name = "FIELD")]
    dump: Option<String>,
    /// Start dumping at this tick. Only meaningful with `--dump`.
    #[arg(long, value_name = "N", default_value_t = 0)]
    from: usize,
    /// Also compare the sounds the simulation reports with the sample starts
    /// recorded in LOG (`scripts/sound_log.py --full`), in the rows replayed.
    /// Any difference fails the run.
    #[arg(long, value_name = "LOG", requires = "sounds_run")]
    sounds: Option<PathBuf>,
    /// Which run of the sound log the trace is.
    #[arg(long, value_name = "NAME")]
    sounds_run: Option<String>,
}

impl Cli {
    /// The bead a field is waived under, or `None` if it is compared.
    ///
    /// `--resync` paths report as `--resync` rather than inventing a bead.
    fn waiver(&self, field: &str) -> Option<&str> {
        if self.skip_waived
            && let Some((_, bead)) = WAIVED.iter().find(|(p, _)| field.starts_with(p))
        {
            return Some(bead);
        }
        self.resync
            .iter()
            .any(|p| field.starts_with(p.as_str()))
            .then_some("--resync")
    }
}

// ---------------------------------------------------------------------------
// Trace records
//
// Unknown fields are ignored, which is how `sx`/`sy` (disc `+$0c`/`+$0e`) and
// `state_sha256` are dropped: screen X/Y are projection, `excluded:projection`
// in the schema, and must never be compared.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct Frame {
    /// 0-based index within the trace, not an ST value.
    frame: u32,
    /// ST `$6ab4`, the VBL frame counter word.
    vbl_6ab4: u16,
    /// ST `$6c58`, player 1's decoded joystick byte.
    joy_6c58: u8,
    /// How many update passes ran between the previous sample and this one.
    /// Part 11f. Defaults to 1 so a pre-Part-11f trace replays as it used to.
    #[serde(default = "one")]
    updates: u16,
    /// `$6c58` as each pass consumed it, in order. Part 11g.
    #[serde(default)]
    pass_joy: Vec<u8>,
    /// `$6c59` per pass, and `$6da0`: with `$6da0 = 0` two humans play, and
    /// player 2's byte is the second joystick, not `$6da1`.
    #[serde(default)]
    pass_joy2: Vec<u8>,
    /// `[$6c58, $6c59]` of each pass as the player dispatcher first read
    /// them. Only a frame in which a joystick report landed during a dispatch
    /// has it: `pass_joy` and `pass_joy2` are sampled after the dispatcher and
    /// then hold bytes no player read (oracle/README.md).
    #[serde(default)]
    pass_read: Vec<[u8; 2]>,
    /// ST `$6c97`: nonzero in a two-player match whose ports are exchanged,
    /// player 1 then reading `$6c59` (`$10ed4`).
    #[serde(default)]
    swap_6c97: u8,
    /// `[$6c58, $6c59]` before and after each pass's player dispatcher: only
    /// the `input_latch_*` recordings carry them. See `--latch`.
    #[serde(default)]
    pass_in: Vec<[u8; 2]>,
    #[serde(default)]
    pass_out: Vec<[u8; 2]>,
    #[serde(default)]
    joy_6c59: u8,
    #[serde(default = "one_player")]
    mode_6da0: u8,
    /// `$6da1` as each pass consumed it. Part 11g.
    #[serde(default)]
    pass_ai: Vec<u8>,
    /// How many iterations of the OUTER main loop ran between the previous
    /// sample and this one -- `$96b6`, above the `$96be` repeat target, so it is
    /// not `updates` and it is not 1. Part 11h. Defaults to 1 so a pre-11h
    /// trace replays as it used to.
    #[serde(default = "one")]
    outer: u16,
    /// ST `$6da1`, the byte the one-player AI at `$d2cc` synthesises in place
    /// of player 2's joystick, consumed by `$abb2` at exactly the position
    /// `$6c59` occupies for a human. Part 10.
    ///
    /// Player 2's *policy* is waived (discr-b6x) and always will be until the
    /// 20-rule table at `$efa8` is decoded. Feeding the byte it produces is the
    /// same thing as feeding `$6c58` for player 1: an input, not state.
    #[serde(default)]
    ai_6da1: u8,
    player: [TracePlayer; 2],
    disc: [TraceDisc; DISC_SLOTS],
    /// `[tile_type, hp]` pairs from `$7616`: the near bank's entries 0..16
    /// (17 pairs, `$7616`..`$7696`). Entry 0 is the far bank's entry 16 and is
    /// compared there. Traces minted between discr-ovl.5 and this layout carry
    /// 16 pairs, without entry 16.
    #[serde(deserialize_with = "grid_column")]
    grid: Vec<(u16, i16)>,
    /// Pairs from `$7596`: the far bank's entries 0..16, then the near bank's
    /// from entry 1. New traces carry 33; older ones 32, which stops after
    /// near entry 15. Either way the first [`TILE_CELLS`] pairs are the far
    /// bank. Absent on a trace minted before Part 10e; empty here via
    /// `#[serde(default)]`, and `not_in_trace` reports the gap instead of
    /// comparing against nothing.
    #[serde(default)]
    banks: Vec<(u16, i16)>,
    /// `player+$0b`, `+$0c`, `+$0d` of each player. Absent on traces minted
    /// before the match-record columns.
    #[serde(default)]
    end_flags: Option<[[u8; 3]; 2]>,
    /// ST `$6c83`, the finished end sequences. Absent likewise.
    #[serde(default)]
    finished: Option<u8>,
    /// ST `$6c5d`, the random byte.
    #[serde(default)]
    rng_6c5d: Option<u8>,
    /// ST `$6c80`, the match clock runs.
    #[serde(default)]
    clock_run: Option<u8>,
    /// ST `$6c7c`-`$6c7f`, `$6c81` and `$6c82`. Absent on a trace minted
    /// before the match-record columns.
    #[serde(default)]
    clock: Option<[u8; 4]>,
    #[serde(default)]
    clock_sub: Option<u8>,
    #[serde(default)]
    time_up: Option<u8>,
    /// ST `$6c4a`: the match loop runs.
    #[serde(default)]
    in_match: Option<u8>,
    /// ST `$6c56` and `$6c57`, the keyboard: inputs, see [`feed_keys`].
    #[serde(default)]
    key_6c56: u8,
    #[serde(default)]
    pause_6c57: u8,
    /// ST `$6e3c`, the countdown to the next bonus roll.
    #[serde(default)]
    gate_6e3c: Option<u16>,
    /// ST `$6e3a`, the bonus code on offer.
    #[serde(default)]
    mint_6e3a: Option<u16>,
    /// ST `$6e17`, `$6e36`, `$6e38`: the barrier's state, and the position and
    /// life of whichever object is out. Absent on traces minted before them.
    #[serde(default)]
    barrier_6e17: Option<u8>,
    #[serde(default)]
    pos_6e36: Option<u16>,
    #[serde(default)]
    life_6e38: Option<u16>,
    /// ST `$6d9a`, `$6d9e`, `$6d9c`: player 2's power, its uses and frames.
    #[serde(default)]
    bonus_6d9a: Option<u16>,
    #[serde(default)]
    code_6d9e: Option<u16>,
    #[serde(default)]
    code_6d9c: Option<u16>,
    /// ST `$6d12`, `$6d92`, the two score words. Absent likewise.
    #[serde(default)]
    score: Option<[u16; 2]>,
    /// ST `$6ca0`, the game mode, which gates the wall transfer. Absent
    /// likewise, and then the replay is a challenge match.
    #[serde(default)]
    mode_6ca0: Option<u8>,
    #[serde(default)]
    opp_6c60: Option<u8>,
}

/// Deserialize [`Frame::grid`]: 16 or 17 pairs. Any other width is a malformed
/// trace, not a tolerable variant.
fn grid_column<'de, D>(de: D) -> Result<Vec<(u16, i16)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let pairs = Vec::<(u16, i16)>::deserialize(de)?;
    if pairs.len() != TILE_CELLS && pairs.len() != TILE_CELLS - 1 {
        return Err(serde::de::Error::invalid_length(
            pairs.len(),
            &"17 tile bank entries (or 16 in an older trace)",
        ));
    }
    Ok(pairs)
}

#[derive(Deserialize)]
struct TracePlayer {
    /// `player+$02`.
    x: i16,
    /// `player+$06`.
    y: i16,
    /// `player+$09`.
    facing: u8,
    /// `player+$0e`.
    state: u8,
    /// `player+$10`.
    cell: u16,
    /// `player+$3a`, the animation sequence cursor. Part 10b.
    #[serde(default)]
    anim: u32,
    /// `player+$6e`, the dir_kind this player's throws carry. Part 10b.
    #[serde(default)]
    throw_dk: i16,
    /// `player+$70`, the damage they do. Part 10b.
    #[serde(default)]
    throw_mag: i16,
    /// `player+$1c`..`+$22`, the hit box, copied out of the animation cell.
    /// Part 10d.
    #[serde(default)]
    #[serde(rename = "box")]
    hit_box: [i16; 4],
    /// `player+$76`, the energy a strike subtracts from. Part 10d.
    #[serde(default)]
    energy: i16,
    /// `player+$12`, how far ahead this player reaches for a disc. Part 10f.
    #[serde(default)]
    reach: i16,
    /// `player+$6a`, how many discs this player has in play. Part 10g.
    #[serde(default)]
    discs_out: i16,
    /// `player+$6c`, the cap on that count. Part 10g.
    #[serde(default)]
    disc_cap: i16,
    /// `player+$1a`, the animation-authored X delta. Part 10j.
    #[serde(default)]
    x_delta: i16,
}

#[derive(Deserialize)]
struct TraceDisc {
    /// `disc+$00`.
    wx: i16,
    /// `disc+$02`.
    wy: i16,
    /// `disc+$04`.
    wz: i16,
    /// `disc+$06`.
    vx: i16,
    /// `disc+$0a` `dir_kind`, emitted **unsigned**: `65533` is `-3`. The sign
    /// is the travel direction and the magnitude is the kind of disc; it is
    /// not a live flag, whatever the trace calls the column.
    flag: u16,
    /// `disc+$08` `vel_y`. Part 10; absent from pre-Part-10 traces.
    #[serde(default)]
    vy: i16,
    /// `disc+$10`, the active byte: `$ff` live, 1..3 occupied-but-frozen, 0
    /// free. Part 10. Absent from pre-Part-10 traces, where `flag != 0` was
    /// the only liveness proxy available.
    #[serde(default)]
    act: Option<u8>,
    /// `disc+$11`, the owner byte. Part 10.
    #[serde(default)]
    own: Option<u8>,
    /// `disc+$12`, the steering hook, as a raw ST address. Part 10.
    #[serde(default)]
    hook: Option<u32>,
    /// `disc+$16`, the damage this disc does to a tile. Part 10.
    #[serde(default)]
    dmg: Option<i16>,
}

/// Map `disc+$12`'s raw ST pointer onto the enum.
///
/// Only three routines are ever installed (`docs/disc-notes.md`, Part 10); an
/// unrecognised pointer is a fact about the trace, not something to paper over,
/// so it panics rather than silently steering at nothing.
/// The inverse of [`steer_hook`], so the row can be compared as the ST word.
fn hook_raw(h: disc_core::SteerHook) -> u32 {
    match h {
        disc_core::SteerHook::None => 0,
        disc_core::SteerHook::AtP1 => 0xa71a,
        disc_core::SteerHook::AtP1Wide => 0xa78e,
        disc_core::SteerHook::AtP2Wide => 0xa7d8,
        disc_core::SteerHook::AtP2Deep => 0xa816,
        disc_core::SteerHook::AtP2Right => 0xa88a,
        disc_core::SteerHook::AtP1Right => 0xa7cc,
    }
}

fn steer_hook(raw: u32) -> disc_core::SteerHook {
    match raw {
        0 => disc_core::SteerHook::None,
        0xa71a => disc_core::SteerHook::AtP1,
        0xa78e => disc_core::SteerHook::AtP1Wide,
        0xa7d8 => disc_core::SteerHook::AtP2Wide,
        0xa816 => disc_core::SteerHook::AtP2Deep,
        0xa88a => disc_core::SteerHook::AtP2Right,
        0xa7cc => disc_core::SteerHook::AtP1Right,
        other => panic!("trace has an unknown disc+$12 hook: ${other:x}"),
    }
}

// ---------------------------------------------------------------------------
// Seeding and stepping
// ---------------------------------------------------------------------------

/// Every trace before the column existed is a match against the computer.
fn one_player() -> u8 {
    0xff
}

impl Frame {
    /// The inputs for each of this frame's update passes, in order.
    ///
    /// A frame holds `n` passes and **each has its own pair of joystick
    /// bytes**, because `$d2cc` rewrites `$6da1` inside the repeat loop.
    ///
    /// A trace recorded before Part 11g has no per-pass columns; it falls back to
    /// one pass carrying the frame's own bytes, which is what those traces did.
    fn passes(&self, n: usize) -> Vec<[Input; 2]> {
        // The bytes come from the arrays where they exist and from the frame's
        // own sample where they do not. How many passes there are is `n`, the
        // caller's: an empty array alone cannot say "zero passes".
        (0..n)
            .map(|k| [stick(self.p1_byte(k)), stick(self.p2_byte(k))])
            .collect()
    }

    /// Which of `[$6c58, $6c59]` player 1 reads: `$10ed4` exchanges them in
    /// a two-player match while `$6c97` is nonzero.
    fn p1_port(&self) -> usize {
        usize::from(self.mode_6da0 == 0 && self.swap_6c97 != 0)
    }

    /// The byte of joystick port `port` in pass `k`.
    fn port_byte(&self, port: usize, k: usize) -> u8 {
        if let Some(read) = self.pass_read.get(k) {
            return read[port];
        }
        let (pass, sample) = match port {
            0 => (&self.pass_joy, self.joy_6c58),
            _ => (&self.pass_joy2, self.joy_6c59),
        };
        pass.get(k).copied().unwrap_or(sample)
    }

    /// Player 1's byte in pass `k`.
    fn p1_byte(&self, k: usize) -> u8 {
        self.port_byte(self.p1_port(), k)
    }

    /// Player 2's byte in pass `k`.
    fn p2_byte(&self, k: usize) -> u8 {
        if self.mode_6da0 == 0 {
            return self.port_byte(1 - self.p1_port(), k);
        }
        self.pass_ai.get(k).copied().unwrap_or(self.ai_6da1)
    }

    /// Build the `GameState` this record describes.
    fn seed(&self) -> GameState {
        let mut st = GameState {
            frame: u32::from(self.vbl_6ab4),
            updates: self.updates,
            ..GameState::default()
        };
        for (i, (p, t)) in st.players.iter_mut().zip(&self.player).enumerate() {
            *p = Player {
                world_x: t.x,
                world_y: t.y,
                facing: t.facing,
                state_index: t.state,
                grid_cell: t.cell,
                // `player+$0a` and `player+$42` have no trace column. They are
                // carried across ticks by disc-core rather than reseeded, so
                // these only set the value at frame 0 -- correct for a trace
                // that starts with the player idle, which both fixtures do.
                // A trace seeded mid-turn would need the columns.
                pending_state: 0,
                anim_hold: 0,
                // `player+$3a`'s cell index has no trace column; both fixtures
                // start with the player idle, so cell 0 is right at frame 0.
                anim_cell: 0,
                anim_shown: 0,
                // Both fixtures start with each player idle, so the sequence
                // running at frame 0 is the idle one.
                anim_base: disc_core::player::idle_anim(if i == 0 {
                    disc_core::PlayerId::One
                } else {
                    disc_core::PlayerId::Two
                })
                .start,
                anim_cursor: t.anim,
                throw_dir_kind: t.throw_dk,
                throw_damage: t.throw_mag,
                hit_box: t.hit_box,
                energy: t.energy,
                reach: t.reach,
                discs_out: t.discs_out,
                disc_cap: t.disc_cap,
                x_delta: t.x_delta,
                // `player+$08` records which way the last throw stepped; both
                // fixtures start before either player has thrown.
                threw_left: false,
                shield_box: [0; 3],
                round_over: false,
                down: false,
                end_done: false,
                // `player+$34` has no trace column; a jump writes it on entry.
                diag_step: 0,
            };
        }
        if let Some(flags) = self.end_flags {
            for (p, [done, lost, won]) in st.players.iter_mut().zip(flags) {
                p.end_done = done < 0x80;
                p.down = lost != 0;
                p.round_over = won != 0;
            }
        }
        st.finished = self.finished.unwrap_or(0);
        st.match_record.score = self.score.unwrap_or_default();
        st.match_record.mode = match self.mode_6ca0 {
            Some(0) => Mode::TwoPlayers,
            Some(1) => Mode::Training,
            _ => Mode::Challenge,
        };
        // Training's stage follows from the opponent; only the match traces
        // carry `$6c60`.
        st.match_record.opponent = self.opp_6c60.unwrap_or(0);
        for (d, t) in st.discs.iter_mut().zip(&self.disc) {
            *d = DiscSlot {
                // Part 10: `disc+$10` bit 7 is the ST's own liveness bit
                // ($a4f0 beq / $a534 bpl).  Pre-Part-10 traces have no `act`
                // column, and there `flag != 0` is the only proxy available.
                // `disc+$10` verbatim. A pre-Part-10 trace has no column, and
                // there a nonzero dir_kind is the only liveness proxy going.
                active: t.act.unwrap_or(if t.flag != 0 { 0xff } else { 0 }),
                // `disc+$11`. Part 12 (discr-ovl.2) settled which REAL player
                // owns which raw value: `$a9aa`/`$a9bc` (the serve routine,
                // called only from player 2's control routine `$abb2`) bump
                // `$6d8a` and clear the owner byte in the same instruction
                // pair, so a freshly served disc always reads owner 0 and is
                // charged to PLAYER 2's own throw-cap ledger. The wall
                // handlers confirm it dynamically: `tests/fixtures/
                // handover.ndjson` frame 259 (owner 0->255, the FAR wall)
                // moves `players[1]` (P2)'s `discs_out`/`disc_cap` DOWN and
                // `players[0]` (P1)'s UP in the same tick, and frame 339
                // (owner 255->0, the NEAR wall) reverses both -- exactly
                // `$6d8a--/$6d8c--/$6d0c++/$6d0a++` and its mirror, read live
                // off `$a5d0`-`$a63c`. So RAW owner 0 is PLAYER 2's disc and
                // raw 0xFF is PLAYER 1's. See reports/part12-owner.md for the
                // full chain (static + two independent trace confirmations).
                //
                // The mapping below IS flipped to match, as of discr-ovl.8
                // (Part 12): `disc_core::PlayerId::One`/`Two` as used for
                // `aim` used to be an internal-only convention (raw 0 <->
                // One) that disc.rs's and player.rs's own wall/cascade logic
                // was written against, self-consistent internally but
                // backwards against which REAL player raw 0 names. Flipping
                // only this arm (leaving the internal checks alone) was
                // tried first and measurably regressed `p1_walk` 274 -> 10
                // ticks (see reports/part12-owner.md) -- it desynced the two
                // sides of a convention that had never been compared against
                // each other before, because `aim` is fed every tick, never
                // compared (see `feed_disc_inputs`). The fix landed here is
                // the coordinated one: this arm AND every internal
                // `disc.aim == PlayerId::One`/`Two` use in disc.rs/player.rs
                // flipped together in the same commit, so `PlayerId::One`
                // now means real player 1 consistently everywhere, including
                // for this field. All nine tracecheck gates hold at their
                // pre-flip numbers or higher; see reports/part12-farbank.md.
                aim: match t.own {
                    Some(0) | None => disc_core::PlayerId::Two,
                    Some(_) => disc_core::PlayerId::One,
                },
                // `disc+$12`, the steering hook. Parsed here purely as the
                // trace's OWN value for `want`/comparison -- `disc-core`
                // installs the hook itself now (Part 10f/11j, bd discr-ovl.1
                // CLOSED: both hit tests' anticipation cascades are modelled),
                // so this is no longer fed into `state`; see
                // `feed_disc_inputs` below.
                hook: t.hook.map_or(disc_core::SteerHook::None, steer_hook),
                world_x: t.wx,
                world_y: t.wy,
                world_z: t.wz,
                vel_x: t.vx,
                vel_y: t.vy,
                dir_kind: t.flag as i16,
                damage: t.dmg.unwrap_or(0),
            };
        }
        // Entry 0 is not the near bank's to hold: it is `tiles_far[16]`.
        for (tile, &(tile_type, hp)) in st.tiles.iter_mut().zip(&self.grid).skip(1) {
            *tile = Tile { tile_type, hp };
        }
        // A 16-pair trace did not record near entry 16. While tile 8's record
        // stands its walk copy is in place (the copy is only cleared after the
        // record is destroyed), and every recorded one reads (1,1). It is
        // seeded so the floor is whole and is never compared.
        if self.grid.len() < TILE_CELLS && st.tiles[8].walkable() {
            st.tiles[16] = Tile {
                tile_type: 1,
                hp: 1,
            };
        }
        // The far bank, $7596's 17 entries, from the Part 10e column ($7596
        // comes first, so the zip takes exactly the far bank; its entry 16 is
        // the word at $7616). A trace recorded before it has none, and the
        // array stays all-zero, which makes every cell read as destroyed --
        // visible rather than silent. `checks()` compares this seed against
        // the trace's own recorded values every tick (discr-ovl.3); it is
        // never fed or resynced mid-run, the same as `tiles`.
        for (tile, &(tile_type, hp)) in st.tiles_far.iter_mut().zip(&self.banks) {
            *tile = Tile { tile_type, hp };
        }
        // The bonus state. A trace has no column for player 1's power. Without
        // the object's columns a tile is out where a position is marked, with
        // its whole life ahead of it, and no barrier is out.
        st.rng = self.rng_6c5d.unwrap_or(0);
        st.match_record.clock_running = self.clock_run.is_none_or(|r| r != 0);
        st.match_record.clock = self.clock.unwrap_or(CLOCK_NOT_RECORDED);
        st.match_record.clock_sub = self.clock_sub.unwrap_or_default();
        st.match_record.time_up = self.time_up.is_some_and(|t| t != 0);
        st.match_record.in_match = self.in_match.is_some_and(|m| m != 0);
        st.bonus = Bonus {
            code: self.mint_6e3a.unwrap_or(0),
            // The computer's byte is fed, so its draws from `$6c5d` never
            // happen and a roll could not give the original's outcome. Two
            // players draw nothing, so there the roll is the simulation's.
            no_placement: self.mode_6da0 != 0,
            ..Bonus::new_match(st.match_record.mode)
        };
        st.bonus.countdown = self.gate_6e3c.unwrap_or(st.bonus.countdown);
        // A trace has no column for player 1's power. In training it is the
        // shield, set up with player 2's and counted down with it (`$9a88`).
        let p1_held = if st.match_record.mode == Mode::Training {
            st.bonus.held[0]
        } else {
            Held::default()
        };
        st.bonus.held = [
            Held {
                frames: match p1_held.frames {
                    0 => 0,
                    _ => self.code_6d9c.unwrap_or(p1_held.frames),
                },
                ..p1_held
            },
            Held {
                code: self.bonus_6d9a.unwrap_or(0),
                uses: self.code_6d9e.unwrap_or(0),
                frames: self.code_6d9c.unwrap_or(0),
            },
        ];
        let marked = (1..=8).find(|&c| (st.tiles[c].hp | st.tiles_far[c].hp) & bonus::MARK != 0);
        if let Some(cell) = marked {
            st.bonus.tile = 0xff;
            st.bonus.pos = cell as u16 - 1;
            st.bonus.life = 250;
            st.bonus.grown = 7;
        }
        st.bonus.barrier = self.barrier_6e17.unwrap_or(0);
        if st.bonus.barrier != 0 {
            st.bonus.grown = 7;
        }
        st.bonus.pos = self.pos_6e36.unwrap_or(st.bonus.pos);
        st.bonus.life = self.life_6e38.unwrap_or(st.bonus.life);
        st
    }
}

/// The state a replay actually starts from: `frames[0].seed()`, corrected for
/// each player's `anim_cell`/`anim_hold` -- two fields with no trace column of
/// their own, which `seed()` otherwise assumes are `0` (freshly entered at
/// cell 0). That is wrong whenever the trace's own frame 0 does not happen to
/// catch the sequence at its very start: `golden.ndjson`'s frame 0 reads
/// `anim` = `$2c90`, `ANIM_P1_IDLE` cell 4 (one of the three 48-hold pauses),
/// with only 7 ticks left on it, not 48. `anim_cursor` (`t.anim`) DOES have a
/// column and every cursor this crate's tables produce is `base + 6*cell`, so
/// the true starting cell is recoverable from it; the true remaining hold is
/// recovered by counting how many of the FOLLOWING frames still show that
/// same cursor unchanged, which is exactly how many ticks `anim_tick` has
/// left to run before it advances -- the whole trace is on disk already, so
/// this is available at seed time, not a guess about the future.
///
/// Both players' `anim_cursor`/`x_delta`/`hit_box` are computed after the
/// seed, never fed, so both need the cell and the hold: player 2 often starts
/// a trace mid-walk or mid-throw, and a cursor on no transcribed table keeps
/// the plain `seed()`.
fn seed_from(frames: &[Frame]) -> GameState {
    let [first, ..] = frames else {
        panic!("seed_from: empty trace");
    };
    let mut st = first.seed();
    // Without the `mint_6e3a` column the code of a tile already out is only
    // known from who claims it: take it from the first row where player 2
    // holds one.
    if first.mint_6e3a.is_none() && st.bonus.tile != 0 {
        st.bonus.code = frames
            .iter()
            .filter_map(|f| f.bonus_6d9a)
            .find(|&c| c != 0)
            .unwrap_or(0);
    }
    for (i, p) in st.players.iter_mut().enumerate() {
        let cursor = first.player[i].anim;
        if let Some((anim, cell)) = disc_core::player::anim_cell_for_cursor(cursor) {
            // In passes, not rows: a pause or a slow iteration repeats rows.
            let change = frames
                .iter()
                .position(|f| f.player[i].anim != cursor)
                .unwrap_or(frames.len() - 1);
            let mut run: usize = frames[1..=change]
                .iter()
                .map(|f| usize::from(f.updates))
                .sum();
            // A change row of two passes does not say in which the cursor
            // moved. The row's frame block does: it is the next cell's only if
            // a second pass copied it, so the first one moved.
            let last = &frames[change];
            if let Some(next) = anim.frames.get(usize::from(cell) + 1)
                && last.updates == 2
                && last.player[i].anim != cursor
                && last.player[i].hit_box == next.hit_box
                && anim.frames.get(usize::from(cell)).map(|f| f.hit_box) != Some(next.hit_box)
            {
                run -= 1;
            }
            p.anim_base = anim.start;
            p.anim_cell = cell;
            p.anim_shown = disc_core::player::NO_CELL;
            p.anim_hold = run as u16;
        }
    }
    // ST `$6ab8`/`$6ab6` at the seed have no column: the capture may sit in a
    // loop that is already behind. The first iteration's recorded pass count
    // says how far (rows 1..k are inside the running iteration).
    if let Some((k, f)) = frames
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, f)| f.outer != 0)
    {
        st.loop_frames = f.updates.saturating_sub(k as u16);
    }
    st
}

/// Drive the frame that produces `expected`, returning what each of its passes
/// was given. `prev` holds the last consumed `$6c58`/`$6da1` bytes, which
/// compares against.
///
/// Recorded timing declares which frames start a loop iteration (`outer`) and
/// lets the simulation derive the pass count, which must then match the
/// What one replayed frame fed the passes, and what it reported.
type Driven = (Vec<[Input; 2]>, Vec<Event>);

/// trace's. Own pacing reads neither column.
fn drive(state: &mut GameState, expected: &Frame, own_pacing: bool) -> Result<Driven, String> {
    let n = if own_pacing {
        // A fresh or unloaded loop, or the first iteration of a match set up
        // here; never anything else on this path.
        if state.starts_iteration() {
            state.passes_due()
        } else {
            0
        }
    } else {
        let due = if expected.outer == 0 {
            0
        } else {
            state.passes_due()
        };
        if expected.outer > 1 || due != usize::from(expected.updates) {
            return Err(format!(
                "frame {}: the trace ran {} pass(es) and {} iteration(s), the catch-up rule gives {due} pass(es)",
                expected.frame, expected.updates, expected.outer
            ));
        }
        due
    };
    let passes = expected.passes(n);
    let events = if own_pacing {
        // Unread in a frame that starts no iteration.
        state.tick(passes.first().copied().unwrap_or_default())
    } else {
        state.tick_timed(expected.outer != 0, |k| passes[k])
    };
    Ok((passes, events))
}

/// `--latch`: the two controllers, fed from what the dispatcher found.
struct Latches {
    /// Indexed by player.
    pads: [FireLatch; 2],
    /// Each port's byte as the last pass left it. A pass that finds another
    /// value was preceded by a report, which wrote it.
    left: [u8; 2],
}

impl Latches {
    fn new(first: &Frame) -> Self {
        let left = [first.joy_6c58, first.joy_6c59];
        let mut pads = [FireLatch::default(); 2];
        for (i, pad) in pads.iter_mut().enumerate() {
            pad.report(stick(left[i ^ first.p1_port()]));
        }
        Self { pads, left }
    }

    /// One frame: the reports go into the latches, the simulation reads them
    /// and says which fire it used. Returns the passes' inputs and one check
    /// per player, the latch against the byte the ST was left with.
    fn drive(
        &mut self,
        state: &mut GameState,
        expected: &Frame,
    ) -> Result<(Driven, Vec<Check>), String> {
        let n = if expected.outer == 0 {
            0
        } else {
            state.passes_due()
        };
        if expected.mode_6da0 != 0
            || n != usize::from(expected.updates)
            || expected.pass_in.len() != n
            || expected.pass_out.len() != n
        {
            return Err(format!(
                "frame {}: --latch needs a two-player trace with pass_in and pass_out for each of the {n} pass(es)",
                expected.frame
            ));
        }
        let port = expected.p1_port();
        let mut passes = Vec::with_capacity(n);
        for (found, left) in expected.pass_in.iter().zip(&expected.pass_out) {
            for (i, pad) in self.pads.iter_mut().enumerate() {
                if found[i ^ port] != self.left[i ^ port] {
                    pad.report(stick(found[i ^ port]));
                }
            }
            self.left = *left;
            passes.push([self.pads[0].byte(), self.pads[1].byte()]);
        }
        let events = state.tick_timed(expected.outer != 0, |k| passes[k]);
        for event in &events {
            if let Event::FireUsed { player } = *event {
                self.pads[player.index()].used();
            }
        }
        let checks = (0..2)
            .map(|i| {
                let byte = self.pads[i].byte();
                let fire = if byte.fire_held { JOY_FIRE_BIT } else { 0 };
                Check {
                    field: format!("latch[{i}]"),
                    expected: self.left[i ^ port].into(),
                    got: (byte.dir.0 | fire).into(),
                }
            })
            .collect();
        Ok(((passes, events), checks))
    }
}

/// A recorded joystick byte as the simulation reads it.
fn stick(byte: u8) -> Input {
    Input {
        dir: DirBits(byte & JOY_DIR_MASK),
        fire_held: byte & JOY_FIRE_BIT != 0,
    }
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

/// One compared value: schema field path, what the ST had, what `disc-core` got.
struct Check {
    field: String,
    expected: i64,
    got: i64,
}

/// Every `compared` row of `docs/state-schema.md` that this trace carries, in
/// the order the schema table lists them. Frame first, then players, then
/// discs, then tiles -- so a mismatch in the frame counter is never masked by
/// the state it indexes.
fn checks(expected: &Frame, got: &GameState) -> Vec<Check> {
    let mut v = Vec::new();
    let mut push = |field: String, e: i64, g: i64| {
        v.push(Check {
            field,
            expected: e,
            got: g,
        });
    };

    // `$6ab4` is a word and wraps; disc-core widens it, so compare as u16.
    push(
        "frame".into(),
        i64::from(expected.vbl_6ab4),
        i64::from(got.frame as u16),
    );

    for (n, (e, g)) in expected.player.iter().zip(&got.players).enumerate() {
        push(
            format!("players[{n}].world_x"),
            e.x.into(),
            g.world_x.into(),
        );
        push(
            format!("players[{n}].world_y"),
            e.y.into(),
            g.world_y.into(),
        );
        push(
            format!("players[{n}].facing"),
            e.facing.into(),
            g.facing.into(),
        );
        push(
            format!("players[{n}].state_index"),
            e.state.into(),
            g.state_index.into(),
        );
        push(
            format!("players[{n}].grid_cell"),
            e.cell.into(),
            g.grid_cell.into(),
        );
        // Part 10d: player+$76, which the strike at $11178 subtracts from.
        push(
            format!("players[{n}].energy"),
            e.energy.into(),
            g.energy.into(),
        );
        // discr-st8 (Part 12/round): player+$6a/+$6c, the outstanding-disc
        // count and its cap. Serve and catch already write discs_out
        // (GameState::update, player::hit_test/p2_hit_test); the wall
        // transfer (crate::round::transfer_at_far_wall/transfer_at_near_wall,
        // called from disc::step) is what makes both fields track the whole
        // trace rather than just the serve/catch subset -- see
        // reports/part12-round.md.
        push(
            format!("players[{n}].discs_out"),
            e.discs_out.into(),
            g.discs_out.into(),
        );
        push(
            format!("players[{n}].disc_cap"),
            e.disc_cap.into(),
            g.disc_cap.into(),
        );
        // player+$3a/+$1a/+$1c..+$22, computed from the animation tables for
        // both players and compared, never fed.
        push(
            format!("players[{n}].anim_cursor"),
            i64::from(e.anim),
            i64::from(g.anim_cursor),
        );
        push(
            format!("players[{n}].x_delta"),
            e.x_delta.into(),
            g.x_delta.into(),
        );
        for k in 0..4 {
            push(
                format!("players[{n}].hit_box[{k}]"),
                e.hit_box[k].into(),
                g.hit_box[k].into(),
            );
        }
    }

    if let Some(flags) = expected.end_flags {
        for (n, ([done, lost, won], g)) in flags.iter().zip(&got.players).enumerate() {
            push(
                format!("players[{n}].end_done"),
                (*done < 0x80).into(),
                g.end_done.into(),
            );
            push(
                format!("players[{n}].down"),
                (*lost != 0).into(),
                g.down.into(),
            );
            push(
                format!("players[{n}].round_over"),
                (*won != 0).into(),
                g.round_over.into(),
            );
        }
    }
    if let Some(finished) = expected.finished {
        push("finished".into(), finished.into(), got.finished.into());
    }
    if let Some(clock) = expected.clock {
        let digits = |c: [u8; 4]| c.iter().fold(0, |n, &d| n * 10 + i64::from(d));
        let record = &got.match_record;
        push(
            "match_record.clock".into(),
            digits(clock),
            digits(record.clock),
        );
        push(
            "match_record.clock_sub".into(),
            expected.clock_sub.unwrap_or_default().into(),
            record.clock_sub.into(),
        );
        push(
            "match_record.clock_running".into(),
            expected.clock_run.is_some_and(|r| r != 0).into(),
            record.clock_running.into(),
        );
        push(
            "match_record.time_up".into(),
            expected.time_up.is_some_and(|t| t != 0).into(),
            record.time_up.into(),
        );
    }
    if let Some(score) = expected.score {
        for (n, (e, g)) in score.iter().zip(got.match_record.score).enumerate() {
            push(format!("match_record.score[{n}]"), (*e).into(), g.into());
        }
    }

    for (n, (e, g)) in expected.disc.iter().zip(&got.discs).enumerate() {
        push(format!("discs[{n}].world_x"), e.wx.into(), g.world_x.into());
        push(format!("discs[{n}].world_y"), e.wy.into(), g.world_y.into());
        push(format!("discs[{n}].world_z"), e.wz.into(), g.world_z.into());
        push(format!("discs[{n}].vel_x"), e.vx.into(), g.vel_x.into());
        // Signed compare: the trace emits dir_kind unsigned.
        push(
            format!("discs[{n}].dir_kind"),
            i64::from(e.flag as i16),
            g.dir_kind.into(),
        );
        // Part 10 columns. `vy` defaults to 0 on a pre-Part-10 trace, which is
        // also what disc-core starts it at, so comparing it there is a no-op
        // rather than a false failure.
        push(format!("discs[{n}].vel_y"), e.vy.into(), g.vel_y.into());
        // Part 10g: disc+$10, whose whole life disc-core models now.
        if let Some(act) = e.act {
            push(format!("discs[{n}].active"), act.into(), g.active.into());
        }
        // Part 10f: disc+$12, which disc-core installs itself now.
        if let Some(raw) = e.hook {
            push(
                format!("discs[{n}].hook"),
                i64::from(raw),
                i64::from(hook_raw(g.hook)),
            );
        }
        if let Some(dmg) = e.dmg {
            push(format!("discs[{n}].damage"), dmg.into(), g.damage.into());
        }
    }

    let near = expected.grid.iter().zip(&got.tiles).enumerate().skip(1);
    for (n, (&(tile_type, hp), g)) in near {
        push(
            format!("tiles[{n}].tile_type"),
            tile_type.into(),
            g.tile_type.into(),
        );
        push(format!("tiles[{n}].hp"), hp.into(), g.hp.into());
    }

    // Part 12 (discr-ovl.3): the far bank, $7596's 17 entries -- `banks`' first
    // 17 pairs (Part 10e's ordering; see `seed()` above). Absent on a trace
    // minted before that (`not_in_trace` reports it instead, and this loop
    // is simply empty rather than comparing against a phantom column).
    for (n, (&(tile_type, hp), g)) in expected
        .banks
        .iter()
        .take(TILE_CELLS)
        .zip(&got.tiles_far)
        .enumerate()
    {
        push(
            format!("tiles_far[{n}].tile_type"),
            tile_type.into(),
            g.tile_type.into(),
        );
        push(format!("tiles_far[{n}].hp"), hp.into(), g.hp.into());
    }

    let p2 = got.bonus.held[1];
    // The countdown and the code on offer follow the roll, so they are only
    // compared when the replay places what it rolls (`$6c5d` computed).
    let rolls = !got.bonus.no_placement;
    for (field, e, g) in [
        (
            "countdown",
            expected.gate_6e3c.filter(|_| rolls),
            got.bonus.countdown,
        ),
        ("code", expected.mint_6e3a.filter(|_| rolls), got.bonus.code),
        (
            "barrier",
            expected.barrier_6e17.filter(|_| rolls).map(u16::from),
            got.bonus.barrier.into(),
        ),
        ("pos", expected.pos_6e36.filter(|_| rolls), got.bonus.pos),
        ("life", expected.life_6e38.filter(|_| rolls), got.bonus.life),
        ("held[1].code", expected.bonus_6d9a, p2.code),
        ("held[1].uses", expected.code_6d9e, p2.uses),
        ("held[1].frames", expected.code_6d9c, p2.frames),
    ] {
        if let Some(e) = e {
            push(format!("bonus.{field}"), e.into(), g.into());
        }
    }

    v
}

/// The first mismatch in schema order, or `None` if the frame agrees.
///
/// `report` needs the whole check list, so this exists for the tests.
#[cfg(test)]
fn first_divergence(expected: &Frame, got: &GameState) -> Option<Check> {
    checks(expected, got)
        .into_iter()
        .find(|c| c.expected != c.got)
}

/// Whether a field path belongs to player 2, whose input is waived.
fn is_player_two(field: &str) -> bool {
    field.starts_with("players[1]")
}

/// Overwrite every compared field the predicate accepts with the trace's own
/// value for it, so a row nobody claims disc-core can produce neither fails
/// nor feeds the next tick.
///
/// One arm per row of the schema's "Compared fields" table, in that order.
/// `want` is `expected.seed()`: the trace record as a `GameState`.
/// Feed the ST fields that are **inputs** to the loops disc-core models rather
/// than state they produce.
///
/// `disc+$12`, the steering hook, came off this list in Part 10f: `disc-core`
/// installs it itself now, from `$c826`'s anticipation cascade.
///
/// Both are written by code outside `$a4ea` -- the two hit tests install and
/// clear hooks, and something not yet found retires a disc -- so `disc-core`
/// can no more produce them than it can produce `$6c58`. They are supplied
/// every tick for the same reason the joystick byte is, and the run says so in
/// its header. `// UNKNOWN: see bd discr-ovl.1` and `bd discr-0fm`.
fn feed_disc_inputs(state: &mut GameState, want: &GameState) {
    // `player+$6e` and `+$70` have no writer in the analysed image at all
    // (discr-qqt), so they come from the trace.
    for (s, w) in state.players.iter_mut().zip(&want.players) {
        s.throw_dir_kind = w.throw_dir_kind;
        s.throw_damage = w.throw_damage;
        // `player+$12` has no writer anywhere in the analysed image and never
        // moves; it is a parameter, not a decision. Part 10f traded a fed
        // `disc+$12` -- which changed 30 times across the two fixtures -- for
        // this constant.
        s.reach = w.reach;
        // `player+$6a`/`+$6c` (`discs_out`/`disc_cap`) came OFF this list in
        // discr-st8 (Part 12/round): serve, catch and now the wall transfer
        // (`crate::round::transfer_at_far_wall`/`transfer_at_near_wall`,
        // called from `disc::step`) are all disc-core writes, so both fields
        // are compared rather than fed -- see `reports/part12-round.md`.
    }

    // `disc+$11`, the owner byte -- the FIRST disc-side field this replay has
    // ever had to feed. p1_walk is the first trace where it moves: disc 0 reads
    // 255 from frame 268, and `disc-core` has no writer for it, so leaving it
    // at the frame-0 seed made player 1's anticipation cascade ($112f4, whose
    // third gate is `tst.b ($11,a5); beq`) unreachable for the whole trace.
    // Part 12 named which real player owns which raw value (see `seed()`
    // above and reports/part12-owner.md); discr-st8 (Part 12/round) gave the
    // four possession counters the byte steers their own writer, but the
    // byte itself still has none (a transfer moves the counters without
    // flipping `aim` -- that would need the coordinated PlayerId polarity
    // fix, discr-ovl.8, which this crate's `aim`/wall-arm comparisons are
    // written against the OPPOSITE convention of, see disc.rs's module
    // docs), so it stays fed rather than compared. See bd discr-ovl.2.
    for (s, w) in state.discs.iter_mut().zip(&want.discs) {
        s.aim = w.aim;
    }
}

/// The keyboard as it stood for the tick that produces `next`: escape is read
/// at the end of an iteration and the pause holds the loop there, both after
/// the sample `prev` was taken. A release shows in the row it takes effect in.
fn feed_keys(state: &mut GameState, prev: &Frame, next: &Frame) {
    state.set_paused(prev.pause_6c57 != 0 && next.pause_6c57 != 0);
    if prev.key_6c56 == 1 {
        state.abandon();
    }
}

fn resync(state: &mut GameState, want: &GameState, skip: &impl Fn(&str) -> bool) {
    if skip("frame") {
        state.frame = want.frame;
    }
    for n in 0..state.match_record.score.len() {
        if skip(&format!("match_record.score[{n}]")) {
            state.match_record.score[n] = want.match_record.score[n];
        }
    }
    for n in 0..state.players.len() {
        let (s, w) = (&mut state.players[n], &want.players[n]);
        if skip(&format!("players[{n}].world_x")) {
            s.world_x = w.world_x;
        }
        if skip(&format!("players[{n}].world_y")) {
            s.world_y = w.world_y;
        }
        if skip(&format!("players[{n}].facing")) {
            s.facing = w.facing;
        }
        if skip(&format!("players[{n}].state_index")) {
            s.state_index = w.state_index;
        }
        if skip(&format!("players[{n}].grid_cell")) {
            s.grid_cell = w.grid_cell;
        }
        if skip(&format!("players[{n}].energy")) {
            s.energy = w.energy;
        }
        if skip(&format!("players[{n}].discs_out")) {
            s.discs_out = w.discs_out;
        }
        if skip(&format!("players[{n}].disc_cap")) {
            s.disc_cap = w.disc_cap;
        }
        if skip(&format!("players[{n}].anim_cursor")) {
            s.anim_cursor = w.anim_cursor;
        }
        if skip(&format!("players[{n}].x_delta")) {
            s.x_delta = w.x_delta;
        }
        for k in 0..4 {
            if skip(&format!("players[{n}].hit_box[{k}]")) {
                s.hit_box[k] = w.hit_box[k];
            }
        }
    }
    for n in 0..DISC_SLOTS {
        let (s, w) = (&mut state.discs[n], &want.discs[n]);
        if skip(&format!("discs[{n}].world_x")) {
            s.world_x = w.world_x;
        }
        if skip(&format!("discs[{n}].world_y")) {
            s.world_y = w.world_y;
        }
        if skip(&format!("discs[{n}].world_z")) {
            s.world_z = w.world_z;
        }
        if skip(&format!("discs[{n}].vel_x")) {
            s.vel_x = w.vel_x;
        }
        if skip(&format!("discs[{n}].dir_kind")) {
            s.dir_kind = w.dir_kind;
        }
        if skip(&format!("discs[{n}].vel_y")) {
            s.vel_y = w.vel_y;
        }
        if skip(&format!("discs[{n}].hook")) {
            s.hook = w.hook;
        }
        if skip(&format!("discs[{n}].active")) {
            s.active = w.active;
        }
        if skip(&format!("discs[{n}].damage")) {
            s.damage = w.damage;
        }
    }
    {
        let (s, w) = (&mut state.bonus, &want.bonus);
        if skip("bonus.countdown") {
            s.countdown = w.countdown;
        }
        if skip("bonus.code") {
            s.code = w.code;
        }
        if skip("bonus.held[1].code") {
            s.held[1].code = w.held[1].code;
        }
        if skip("bonus.held[1].uses") {
            s.held[1].uses = w.held[1].uses;
        }
        if skip("bonus.held[1].frames") {
            s.held[1].frames = w.held[1].frames;
        }
    }
    for n in 0..TILE_CELLS {
        let (s, w) = (&mut state.tiles[n], &want.tiles[n]);
        if skip(&format!("tiles[{n}].tile_type")) {
            s.tile_type = w.tile_type;
        }
        if skip(&format!("tiles[{n}].hp")) {
            s.hp = w.hp;
        }
    }
}

// ---------------------------------------------------------------------------
// Reporting
// ---------------------------------------------------------------------------

/// One `field / expected / got / delta / before` block.
fn block(s: &mut String, prev: &Frame, d: &Check) {
    let _ = writeln!(s, "  field     {}", d.field);
    let _ = writeln!(s, "  expected  {:<8} (the ST, from the trace)", d.expected);
    let _ = writeln!(s, "  got       {:<8} (disc-core)", d.got);
    let _ = writeln!(s, "  delta     {:+}", d.got - d.expected);
    if let Some(before) = field_at(prev, &d.field) {
        let _ = writeln!(
            s,
            "  before    frame {} had {before}; the ST moved it to {}, disc-core {}",
            prev.frame,
            d.expected,
            if d.got == before {
                "left it unchanged".to_string()
            } else {
                format!("moved it to {}", d.got)
            }
        );
    }
}

/// Render the divergence report. Separate from `main` so a test can read it.
///
/// `cs` is the whole check list for this frame, already computed. When the
/// first divergence is a `players[1]` row the report also names the first row
/// that is not, because p2 is driven with no input by design (`discr-b6x`) and
/// a p2 mismatch is an artefact of that waiver, not something anyone can fix.
fn report(prev: &Frame, expected: &Frame, input: Input, cs: &[Check]) -> Option<String> {
    let d = cs.iter().find(|c| c.expected != c.got)?;

    let mut s = String::new();
    let _ = writeln!(
        s,
        "DIVERGENCE at trace frame {} (ST $6ab4 = {} / ${:04x})",
        expected.frame, expected.vbl_6ab4, expected.vbl_6ab4
    );
    block(&mut s, prev, d);
    let _ = writeln!(
        s,
        "  tick      frame {} -> {}, driven with p1 dir=${:02x} fire={}",
        prev.frame, expected.frame, input.dir.0, input.fire_held
    );

    if is_player_two(&d.field) {
        let _ = writeln!(
            s,
            "  note      player 2 is waived (discr-b6x). Its INPUT is fed from the AI's own\n\
             \x20           byte at $6da1; what is not modelled is the states of its own\n\
             \x20           table at $c6ec that this crate has no handler for."
        );
        match cs
            .iter()
            .find(|c| c.expected != c.got && !is_player_two(&c.field))
        {
            Some(n) => {
                let _ = writeln!(s, "\nFirst divergence outside player 2, same frame:");
                block(&mut s, prev, n);
            }
            None => {
                let _ = writeln!(s, "\nEverything outside player 2 matches on this frame.");
            }
        }
    }
    Some(s)
}

/// The value a compared field held in a trace record, for the "unchanged?" line.
fn field_at(frame: &Frame, field: &str) -> Option<i64> {
    checks(frame, &frame.seed())
        .into_iter()
        .find(|c| c.field == field)
        .map(|c| c.expected)
}

// ---------------------------------------------------------------------------

fn run(cli: &Cli) -> Result<bool, String> {
    let text =
        std::fs::read_to_string(&cli.trace).map_err(|e| format!("{}: {e}", cli.trace.display()))?;
    let frames: Vec<Frame> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            serde_json::from_str(l).map_err(|e| format!("{}:{}: {e}", cli.trace.display(), i + 1))
        })
        .collect::<Result<_, _>>()?;

    let [first, rest @ ..] = frames.as_slice() else {
        return Err(format!("{}: empty trace", cli.trace.display()));
    };
    let ticks = cli.frames.unwrap_or(rest.len()).min(rest.len());

    println!(
        "tracecheck {} -- {} frames",
        cli.trace.display(),
        frames.len()
    );
    println!(
        "docs/state-schema.md: {SCHEMA_COMPARED} compared, {SCHEMA_WAIVED} waived, \
         {SCHEMA_EXCLUDED} excluded"
    );
    {
        let missing = not_in_trace(&frames[0]);
        if missing.is_empty() {
            println!(
                "  comparing all {SCHEMA_COMPARED} compared rows -- this trace has every column"
            );
        } else {
            println!(
                "  comparing {} of the {SCHEMA_COMPARED} compared rows; \
                 this trace has no column for: {}",
                SCHEMA_COMPARED - missing.len(),
                missing.join(", ")
            );
        }
    }
    if cli.skip_waived {
        println!(
            "  waived rows: RESYNCED from the trace each tick, not compared -- {}",
            WAIVED
                .iter()
                .map(|(p, b)| format!("{p}* ({b})"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    } else {
        println!(
            "  waived rows: COMPARED anyway -- the default, and since Part 10j it is\n               the interesting mode: {}* ({}) reproduces the whole golden fixture.\n               --skip-waived resyncs them from the trace instead, which is now a\n               weaker statement rather than a more permissive one.",
            WAIVED[0].0, WAIVED[0].1
        );
    }
    if !cli.resync.is_empty() {
        println!(
            "  also resynced (--resync, not a waiver): {}",
            cli.resync.join(", ")
        );
    }
    println!(
        "  ST inputs fed each tick, never modelled: player+$12/$6e/$70, three per-player\n         \x20              constants nothing in the image writes (discr-b6x, discr-qqt);\n         \x20              and disc+$11, the owner byte\n         \x20              -- polarity settled Part 12 (0 = player 2's disc, 0xFF = player 1's;\n         \x20              reports/part12-owner.md). The four possession counters it steers\n         \x20              have their own writer now (discr-st8, Part 12/round) and are\n         \x20              compared, not fed; the owner byte itself still has none, so it\n         \x20              stays fed (discr-ovl.2). Both players' animation cursor, X delta\n         \x20              and hit box are computed and compared."
    );
    if cli.own_pacing {
        println!("  timing: OWN -- one pass and one loop iteration per frame, no counts read");
    } else {
        println!(
            "  timing: RECORDED -- the trace's `outer` column says which frames start a loop\n          iteration; the pass count follows ($96ba) and is checked against `updates`"
        );
    }
    println!(
        "  seeded from frame {} (ST $6ab4 = {}), driving {ticks} tick(s)",
        first.frame, first.vbl_6ab4
    );

    let opponent = cli
        .computed_opponent
        .then(|| computed::Computed::load(&cli.trace, &text))
        .transpose()?;
    if opponent.is_some() {
        println!(
            "  opponent: COMPUTED -- player 2's byte and $6c5d are compared, not fed; the\n            first row and <trace>.ai.json supply the starting state only"
        );
    }

    let skip = |field: &str| cli.waiver(field).is_some();
    let mut state = seed_from(&frames);
    if let Some(o) = &opponent {
        o.seed(&mut state);
    }
    if cli.own_pacing {
        state.loop_frames = 0;
    }
    let mut latches = cli.latch.then(|| Latches::new(first));
    let mut prev = first;
    let mut sounds = match (&cli.sounds, &cli.sounds_run) {
        (Some(log), Some(run)) => Some(sounds::Sounds::load(log, run)?),
        _ => None,
    };
    let heard = |sounds: &Option<sounds::Sounds>| match sounds {
        Some(sounds) => sounds.report(),
        None => Ok(true),
    };

    for (tick, expected) in rest[..ticks].iter().enumerate() {
        if let Some(prefix) = &cli.dump
            && tick >= cli.from
        {
            let cs = checks(prev, &state);
            let row: Vec<String> = cs
                .iter()
                .filter(|c| c.field.starts_with(prefix.as_str()))
                .map(|c| {
                    let mark = if c.expected == c.got { "" } else { " <-" };
                    format!("{}={}/{}{}", c.field, c.expected, c.got, mark)
                })
                .collect();
            println!("  tick {tick:3} in  {}", row.join("  "));
        }
        feed_disc_inputs(&mut state, &prev.seed());
        // The passes belong to the tick that PRODUCES the next sample, so they
        // come from the frame being predicted. The divergence report quotes one
        // input; the first pass's is the one a reader wants.
        feed_keys(&mut state, prev, expected);
        if let Some(o) = &opponent {
            o.declare(tick + 1, &mut state);
        }
        let before = opponent.is_some().then(|| state.clone());
        let ((passes, events), latched) = match &mut latches {
            Some(latches) => latches.drive(&mut state, expected)?,
            None => (drive(&mut state, expected, cli.own_pacing)?, Vec::new()),
        };
        if let Some(sounds) = &mut sounds {
            sounds.tick(expected.frame, &events);
        }
        let input = passes.first().map_or_else(Input::default, |p| p[0]);
        // Before the resync, so that the pass bytes come from the same run.
        let mut cs = match (&opponent, &before) {
            (Some(o), Some(before)) => o.checks(tick + 1, before, &passes, &state),
            _ => Vec::new(),
        };
        resync(&mut state, &expected.seed(), &skip);
        if let Some(o) = &opponent
            && skip("rng")
        {
            o.resync_rng(tick + 1, &mut state);
            cs.retain(|c| c.field != "rng");
        }
        cs.extend(checks(expected, &state));
        cs.extend(latched);
        sampled_before_draw(&mut cs, expected, rest.get(tick + 1));

        if let Some(r) = report(prev, expected, input, &cs) {
            let matched = expected.frame.saturating_sub(first.frame + 1) as usize;
            print!("\n{r}");
            if let Some(o) = &opponent {
                let differ: Vec<&str> = cs
                    .iter()
                    .filter(|c| c.expected != c.got)
                    .map(|c| c.field.as_str())
                    .collect();
                println!("\n  differing {}", differ.join(", "));
                println!("  {}", o.context(tick + 1, &state));
            }
            println!("\n{matched} tick(s) matched before this one.");
            return Ok(gated(cli.min_agree, matched) & heard(&sounds)?);
        }

        prev = expected;
    }

    println!("\nOK: {ticks} tick(s) matched, no divergence.");
    heard(&sounds)
}

/// A retired disc's count is taken down by the draw (`$012582`), late in an
/// iteration, after `$96b6` and the passes. When the iteration spans two
/// frames the VBL can fall between them: the row that opens it still holds the
/// count the simulation has already taken down. It is accepted only when the
/// next row, in the same iteration, shows the simulation's value
/// (`tests/fixtures/farhit_st.ndjson`, row 119).
fn sampled_before_draw(cs: &mut [Check], row: &Frame, next: Option<&Frame>) {
    let Some(next) = next.filter(|next| row.outer != 0 && next.outer == 0) else {
        return;
    };
    for c in cs.iter_mut().filter(|c| c.expected == c.got + 1) {
        for (n, disc) in next.disc.iter().enumerate() {
            if c.field == format!("discs[{n}].active") && disc.act.map(i64::from) == Some(c.got) {
                c.expected = c.got;
            }
        }
    }
}

/// Whether a divergence after `matched` ticks still counts as a pass.
///
/// `--min-agree N` makes a known, bead-owned divergence a *boundary* instead of
/// a permanent red: the gate catches the prefix getting shorter and says so
/// when it gets longer. Same idiom, and the same reasoning, as
/// `scripts/oracle_diff.py --min-agree`.
fn gated(min_agree: Option<usize>, matched: usize) -> bool {
    let Some(n) = min_agree else { return false };
    if matched >= n {
        println!(
            "PASS: --min-agree {n} and {matched} tick(s) matched. The divergence above is\n      expected and owned by a bead; this gate fails when the prefix SHRINKS.\n      If it grew, raise the matching *_MIN_AGREE in mise.toml to {matched}."
        );
        true
    } else {
        println!("FAIL: --min-agree {n} but only {matched} tick(s) matched -- a regression.");
        false
    }
}

fn main() -> ExitCode {
    match run(&Cli::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("tracecheck: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F0: &str = include_str!("../../../tests/fixtures/golden.ndjson");

    fn golden() -> Vec<Frame> {
        F0.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).expect("golden fixture parses"))
            .collect()
    }

    #[test]
    fn golden_fixture_parses_and_seeds() {
        let f = golden();
        assert_eq!(f.len(), 100);
        let st = f[0].seed();
        assert_eq!(st.frame, 6949);
        assert_eq!(st.players[0].world_x, 117);
        assert_eq!(st.discs[0].world_z, 20);
        // The committed fixture's grid column is 17 pairs wide: its last is
        // tile 8's walk copy. Entry 0 belongs to the far bank.
        assert!(st.tiles[16].walkable() && st.tiles_far[16].walkable());
        assert_eq!(st.tiles[0], Tile::default());
    }

    /// The banks as the original holds them (`tests/fixtures/banks.ndjson`,
    /// `$7596`..`$769e`), read through both trace layouts.
    #[test]
    fn seeding_places_every_bank_entry_where_the_original_has_it() {
        let text = include_str!("../../../tests/fixtures/banks.ndjson");
        let rec: serde_json::Value = serde_json::from_str(text).unwrap();
        let mem = rec["mem"].as_str().unwrap();
        assert_eq!(rec["win_lo"], 0x7596);
        let word = |i: usize| u16::from_str_radix(&mem[i..i + 4], 16).unwrap();
        // Entry `i` counted from $7596: 16 hex digits each, type then hp.
        let st_entry = |i: usize| (word(16 * i), word(16 * i + 4) as i16);
        let all: Vec<_> = (0..33).map(st_entry).collect();
        let tile = |i: usize| Tile {
            tile_type: all[i].0,
            hp: all[i].1,
        };

        let mut f = golden().swap_remove(0);
        for (grid, banks) in [(17, 33), (16, 32)] {
            f.grid = all[16..16 + grid].to_vec();
            f.banks = all[..banks].to_vec();
            let st = f.seed();
            for (n, t) in st.tiles_far.iter().enumerate() {
                assert_eq!(*t, tile(n), "far {n} ({grid} wide)");
            }
            for (n, t) in st.tiles.iter().enumerate().skip(1) {
                assert_eq!(*t, tile(16 + n), "near {n} ({grid} wide)");
            }
        }
    }

    /// A trace with no clock columns: the clock does not run out in it, so
    /// `$8230` is reached on every frame and the timed powers never miss one.
    #[test]
    fn a_trace_without_a_clock_never_runs_out_of_time() {
        let f = golden();
        assert!(f[0].clock.is_none(), "golden has no clock columns");
        let mut record = f[0].seed().match_record;
        assert!((0..1100).all(|_| record.clock_tick()));
        assert!(!record.time_up);
    }

    #[test]
    fn dir_kind_is_signed_even_though_the_trace_emits_it_unsigned() {
        // 65533 in the trace is -3 on the ST, not a large positive number.
        let d: TraceDisc =
            serde_json::from_str(r#"{"wx":0,"wy":0,"wz":0,"vx":0,"flag":65533}"#).unwrap();
        assert_eq!(d.flag as i16, -3);
    }

    #[test]
    fn a_pass_is_fed_its_own_byte() {
        let mut f: Frame = serde_json::from_str(F0.lines().next().unwrap()).unwrap();
        f.pass_ai = vec![0x84, 0x80];
        f.pass_joy = vec![0x00, 0x08];
        let p = f.passes(2);
        assert_eq!(p.len(), 2, "two passes");
        assert_eq!(p[0][1].dir, DirBits::LEFT, "$04 is Left");
        assert!(p[0][1].fire_held && p[1][1].fire_held);
        assert_eq!(p[1][0].dir, DirBits::RIGHT);
        assert!(!p[1][0].fire_held);
    }

    #[test]
    fn a_frame_compared_against_its_own_seed_never_diverges() {
        for f in &golden() {
            let st = f.seed();
            assert!(
                first_divergence(f, &st).is_none(),
                "frame {} disagrees with its own seed",
                f.frame
            );
        }
    }

    #[test]
    fn projection_is_never_compared() {
        // sx/sy are excluded:projection. No check may mention them.
        let f = golden();
        let names: Vec<_> = checks(&f[0], &f[0].seed())
            .into_iter()
            .map(|c| c.field)
            .collect();
        assert!(!names.iter().any(|n| n.contains("screen")));
        assert_eq!(
            names.len(),
            // Part 10 added discs[n].vel_y and discs[n].damage, so 9 per disc
            // slot here (this golden trace has every column). The near bank is
            // entries 1..16, two fields each (entry 0 is the far bank's 16).
            // A further TILE_CELLS * 2 in Part 12 (discr-ovl.3): golden.ndjson
            // carries `banks` (Part 10e emitted it long before this bead used
            // it), so the far bank's 17 entries are compared too. discr-st8
            // (Part 12/round) added discs_out/disc_cap for BOTH players (8
            // each). anim_cursor, x_delta and the four hit_box words make
            // 14 per player, both players. bonus-system added player 2's held
            // code, the one bonus column this trace has.
            1 + 14 * 2 + DISC_SLOTS * 9 + (TILE_CELLS - 1) * 2 + TILE_CELLS * 2 + 1,
            "one check per compared field instance"
        );
    }

    /// The number `mise run core-check` gates on: with only the schema's waived
    /// rows resynced, `disc-core` reproduces **the whole golden fixture** --
    /// all 99 ticks, no divergence. Mirrors the loop in `run`.
    ///
    /// It was 10 before Part 10, 51 after Part 10b's state machine, 63 once the
    /// serve landed, and 99 once the hit test did.
    #[test]
    fn skip_waived_reproduces_the_whole_golden_fixture() {
        let f = golden();
        let skip = |field: &str| WAIVED.iter().any(|(p, _)| field.starts_with(p));
        let mut state = seed_from(&f);

        for (matched, w) in f.windows(2).enumerate() {
            let (prev, expected) = (&w[0], &w[1]);
            feed_disc_inputs(&mut state, &prev.seed());
            drive(&mut state, expected, false).unwrap();
            resync(&mut state, &expected.seed(), &skip);
            assert!(
                first_divergence(expected, &state).is_none(),
                "diverged after {matched} tick(s): {:?}",
                first_divergence(expected, &state).map(|d| d.field)
            );
        }
        assert_eq!(f.len() - 1, 99, "the fixture is 100 frames");
    }

    /// falling-and-floor-loss 3.3: the floor vanishing under each player, the
    /// fall, the flags and the finished count, to the last recorded row.
    /// `tests/fixtures/fall.provenance.md`.
    #[test]
    fn the_fall_fixtures_reproduce_to_the_last_row() {
        for text in [
            include_str!("../../../tests/fixtures/fall_p1.ndjson"),
            include_str!("../../../tests/fixtures/fall_p2.ndjson"),
            // Knocked off the back by a disc (`struck_back_p2.provenance.md`).
            include_str!("../../../tests/fixtures/struck_back_p2.ndjson"),
            include_str!("../../../tests/fixtures/struck_back_p2_st.ndjson"),
        ] {
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("fixture line"))
                .collect();
            let cli = Cli::parse_from(["tracecheck", "--skip-waived"]);
            let skip = |field: &str| cli.waiver(field).is_some();
            let mut state = seed_from(&frames);
            for w in frames.windows(2) {
                let (prev, expected) = (&w[0], &w[1]);
                feed_disc_inputs(&mut state, &prev.seed());
                drive(&mut state, expected, false).expect("pacing");
                resync(&mut state, &expected.seed(), &skip);
                if let Some(c) = first_divergence(expected, &state) {
                    panic!(
                        "frame {}: {} expected {} got {}",
                        expected.frame, c.field, c.expected, c.got
                    );
                }
            }
            assert_eq!(state.finished, 2);
        }
    }

    /// round-rules 4: the idle full match from row 700 on, past the bonus
    /// claims a fed replay cannot roll: both end sequences finish (rows 718
    /// and 906), the loop is left (907) and nothing moves afterwards.
    #[test]
    fn the_end_of_the_idle_match_reproduces_to_the_last_row() {
        let frames: Vec<Frame> = include_str!("../../../tests/fixtures/match_idle.ndjson")
            .lines()
            .skip(700)
            .map(|l| serde_json::from_str(l).expect("fixture line"))
            .collect();
        let mut state = seed_from(&frames);
        for w in frames.windows(2) {
            let (prev, expected) = (&w[0], &w[1]);
            feed_disc_inputs(&mut state, &prev.seed());
            feed_keys(&mut state, prev, expected);
            drive(&mut state, expected, false).expect("pacing");
            if let Some(c) = first_divergence(expected, &state) {
                panic!(
                    "frame {}: {} expected {} got {}",
                    expected.frame, c.field, c.expected, c.got
                );
            }
        }
        assert_eq!(state.finished, 2);
        assert_eq!(
            state.result(),
            Some(disc_core::Outcome::Winner(disc_core::PlayerId::Two))
        );
    }

    /// The walk's gap jumps and stumbles (states 13, 14, 21, 22), both
    /// players, with nothing waived (`tests/fixtures/edges.provenance.md`).
    #[test]
    fn the_gap_fixtures_reproduce_to_the_last_row() {
        for (n, text) in [
            include_str!("../../../tests/fixtures/gap_fall_left_p1.ndjson"),
            include_str!("../../../tests/fixtures/gap_fall_left_p2.ndjson"),
            include_str!("../../../tests/fixtures/gap_fall_right_p1.ndjson"),
            include_str!("../../../tests/fixtures/gap_fall_right_p2.ndjson"),
            include_str!("../../../tests/fixtures/gap_jump_left.ndjson"),
            include_str!("../../../tests/fixtures/gap_jump_left_b.ndjson"),
            include_str!("../../../tests/fixtures/gap_jump_released.ndjson"),
            include_str!("../../../tests/fixtures/gap_jump_right.ndjson"),
            include_str!("../../../tests/fixtures/gap_jump_right_b.ndjson"),
            include_str!("../../../tests/fixtures/gap_side.ndjson"),
            include_str!("../../../tests/fixtures/gap_stumble_left.ndjson"),
            include_str!("../../../tests/fixtures/gap_stumble_right.ndjson"),
            include_str!("../../../tests/fixtures/gap_wall.ndjson"),
        ]
        .into_iter()
        .enumerate()
        {
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).expect("fixture line"))
                .collect();
            let mut state = seed_from(&frames);
            for w in frames.windows(2) {
                let (prev, expected) = (&w[0], &w[1]);
                feed_disc_inputs(&mut state, &prev.seed());
                drive(&mut state, expected, false).expect("pacing");
                if let Some(c) = first_divergence(expected, &state) {
                    panic!(
                        "fixture {n}, frame {}: {} expected {} got {}",
                        expected.frame, c.field, c.expected, c.got
                    );
                }
            }
        }
    }

    /// **Resyncing buys nothing on either fixture any more.** The default run --
    /// nothing waived, nothing resynced, every compared row of *both* players --
    /// reproduces the whole of both committed traces.
    ///
    /// It stopped on frame 1 before Part 10c, 22 before 10f, 40 before state
    /// 18's handler, 59 once the animation tables landed, and 99 once player 2's
    /// idle-path throw decision did.
    #[test]
    fn nothing_waived_reproduces_the_whole_golden_fixture() {
        let f = golden();
        let mut state = seed_from(&f);

        for (matched, w) in f.windows(2).enumerate() {
            let (prev, expected) = (&w[0], &w[1]);
            feed_disc_inputs(&mut state, &prev.seed());
            drive(&mut state, expected, false).unwrap();
            assert!(
                first_divergence(expected, &state).is_none(),
                "diverged after {matched} tick(s): {:?}",
                first_divergence(expected, &state).map(|d| d.field)
            );
        }
    }

    /// `$96ba`-`$96cc` inside the simulation: told only which frames start an
    /// iteration, it runs the passes the original ran, on every recorded trace
    /// of the game with the columns.
    #[test]
    fn declared_iterations_reproduce_every_recorded_pass_count() {
        let traces = [
            include_str!("../../../tests/fixtures/bonus.ndjson"),
            include_str!("../../../tests/fixtures/bonus_code1.ndjson"),
            include_str!("../../../tests/fixtures/farbank.ndjson"),
            F0,
            include_str!("../../../tests/fixtures/handover.ndjson"),
            include_str!("../../../tests/fixtures/p1_walk.ndjson"),
            include_str!("../../../tests/fixtures/tile_damage.ndjson"),
        ];
        for text in traces {
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            let mut state = seed_from(&frames);
            for f in &frames[1..] {
                drive(&mut state, f, false).unwrap();
            }
        }
    }

    /// The pacing gate: golden and tile_damage never fall behind (one pass in
    /// every frame), so the simulation pacing itself must reproduce both whole,
    /// with nothing waived and no pass or iteration count read.
    #[test]
    fn own_pacing_reproduces_the_traces_that_never_fall_behind() {
        for (name, text, ticks) in [
            ("golden", F0, 99),
            (
                "tile_damage",
                include_str!("../../../tests/fixtures/tile_damage.ndjson"),
                214,
            ),
        ] {
            let frames: Vec<Frame> = text
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            assert_eq!(frames.len() - 1, ticks, "{name}");
            let mut state = seed_from(&frames);
            state.loop_frames = 0;
            for w in frames.windows(2) {
                feed_disc_inputs(&mut state, &w[0].seed());
                drive(&mut state, &w[1], true).unwrap();
                let d = first_divergence(&w[1], &state).map(|d| d.field);
                assert_eq!(d, None, "{name}: frame {}", w[1].frame);
            }
        }
    }

    #[test]
    fn waiver_is_off_by_default_and_resync_is_reported_as_itself() {
        let bare = Cli::parse_from(["tracecheck", "t.ndjson"]);
        assert_eq!(bare.waiver("players[1].world_x"), None);

        let skipping = Cli::parse_from(["tracecheck", "t.ndjson", "--skip-waived"]);
        assert_eq!(skipping.waiver("players[1].world_x"), Some("discr-b6x"));
        assert_eq!(skipping.waiver("players[0].world_x"), None);

        let extra = Cli::parse_from([
            "tracecheck",
            "t.ndjson",
            "--resync",
            "players[0].state_index",
        ]);
        assert_eq!(extra.waiver("players[0].state_index"), Some("--resync"));
        assert_eq!(extra.waiver("players[0].world_x"), None);
    }

    /// --min-agree turns a bead-owned divergence into a boundary: it passes at
    /// or above the recorded prefix and fails when the prefix shrinks.
    #[test]
    fn min_agree_gates_on_the_prefix_not_on_being_clean() {
        assert!(gated(Some(10), 10), "at the boundary");
        assert!(gated(Some(10), 11), "past it");
        assert!(!gated(Some(10), 9), "a shorter prefix is a regression");
        assert!(!gated(None, 99), "without the flag any divergence fails");
    }

    /// Player 2's animation is compared, not fed: a wrong cursor is reported
    /// on that field.
    #[test]
    fn a_wrong_opponent_cursor_is_a_divergence() {
        let f = golden();
        let mut st = f[0].seed();
        st.players[1].anim_cursor += 6;
        let d = first_divergence(&f[0], &st).expect("caught");
        assert_eq!(d.field, "players[1].anim_cursor");
    }

    #[test]
    fn a_seeded_state_that_is_perturbed_is_caught_in_schema_order() {
        let f = golden();
        let mut st = f[0].seed();
        st.tiles[3].hp += 1;
        st.players[0].world_x += 1;
        let d = first_divergence(&f[0], &st).expect("perturbation is caught");
        // players come before tiles in the schema table.
        assert_eq!(d.field, "players[0].world_x");
        assert_eq!(d.expected, 117);
        assert_eq!(d.got, 118);
    }
}
