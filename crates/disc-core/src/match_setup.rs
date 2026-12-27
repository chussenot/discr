//! Match setup: the state the original holds when its match loop is entered
//! (`$9628`-`$9694`), and the entrance that follows.
//!
//! The values come from [`tables`], generated from the ST image. What is
//! checked against the original: `tests/match_setup.rs`.
//!
//! `$9a52`, the bonus setup, is [`crate::Bonus::new_match`].
//!
//! Not set here, because the simulation does not model it yet: the clock's
//! countdown, which `$81dc` runs from the first frame.

pub mod tables;

use crate::ai::Opponent;
use crate::player::{self, Anim, AnimStep};
use crate::round::Outcome;
use crate::{DiscSlot, GameState, Player, PlayerId, Tile};

/// ST `$6cae` while a fighter walks on (`$1149e`, `$cce4`).
pub const STATE_ENTRANCE: u8 = 0x1c;

/// ST `$1147e`, `$ccba`: where both fighters are put, off the floor.
pub const START_X: i16 = 0x9f;

/// ST `$1148a`, `$ccc6`: the two start rows.
pub const START_Y: [i16; 2] = [0x12, 0x36];

/// The opponent training forces (`$116c4`); it has no rules and does not enter.
pub const TRAINING_OPPONENT: u8 = 16;

/// ST `$aa60`: the world Y of an idle disc record.
const DISC_Y: i16 = 0x52;

/// From this sequence cursor on, the entrance walks: `x += x_delta - 1` each
/// pass (`$10c9a cmpi.l #$2914`, `$c58e cmpi.l #$4328`).
const ENTRANCE_WALKS_FROM: [u32; 2] = [0x2914, 0x4328];

/// The entrance sequences, for [`crate::player::anim_for`].
pub const ANIMS: [Anim; 2] = [tables::ANIM_P1_ENTRANCE, tables::ANIM_P2_ENTRANCE];

/// The game mode, ST `$6ca0`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Mode {
    /// `$6ca0` = 0.
    TwoPlayers,
    /// `$6ca0` = 1.
    Training,
    /// `$6ca0` = 2. Tournament and championship (3 and 4) play their matches
    /// the same way: the match loop only asks whether it is training.
    #[default]
    Challenge,
}

/// What a match inherits from the one before: what set-up (`$963e`-`$9694`)
/// does not write and the simulation holds. Found by running the set-up with
/// each byte of `$6a00`-`$7a60` changed in turn and keeping those that come
/// through; see the game-modes-and-progression design notes.
///
/// [`Carried::default`] is a program that has played no match.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Carried {
    /// `$6ca8` / `$6d28`: each fighter's last side was the right one
    /// ([`Player::threw_left`]). A later fire with no left or right reads it.
    pub last_right: [bool; 2],
    /// `$6e36`: where the last bonus tile, barrier or training mark was.
    pub mark: u16,
    /// The disc records `$6e3e`. `$aa50` only rewrites their Y, live byte and
    /// owner.
    pub discs: [DiscSlot; crate::DISC_SLOTS],
    /// `$6cb0` / `$6d30`: the cell each fighter last stood on. Set-up does not
    /// write it; `$96d0` does, after the first iteration's passes, so the
    /// opponent's first decision reads the match before's
    /// ([`crate::Player::grid_cell`]). `None` is a program that has played no
    /// match: the start position's cell, the original's value there unmeasured.
    pub cells: Option<[u16; 2]>,
    /// What the pictures left in memory that the opponent reads at disc x = 9
    /// ([`crate::ai`]): `$7718` set, the third slot of `$770e` used, the fourth
    /// of `$769e` used. Set-up clears the slots' live bytes and nothing else.
    pub drawn: [bool; 3],
}

/// What a match is chosen by.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MatchConfig {
    /// ST `$6ca0`.
    pub mode: Mode,
    /// ST `$6c60`, 1..=18. With two players it is the one drawn for the series
    /// ([`crate::career::draw_opponent`]): it decides the arena, the disc caps
    /// and the clock. Training plays 16, 17 and 18 in its three stages; a lower
    /// number is read as the first.
    pub opponent: u8,
    /// Each fighter's strength value, the word at `+$08` of the record
    /// `$6d18` / `$6d96` points at: with two players, the second player's own
    /// character (`$9022`). Opponents 16 and up give player 2 fixed values
    /// instead.
    pub strength: [u16; 2],
}

impl MatchConfig {
    /// A new player 1 (strength 0) against `opponent` at the strength a new
    /// game gives them. With two players both are new (0, 0).
    #[must_use]
    pub fn new(mode: Mode, opponent: u8) -> Self {
        let mut config = MatchConfig {
            mode,
            opponent,
            strength: [0, 0],
        };
        if mode != Mode::TwoPlayers {
            let roster = config.effective_opponent();
            config.strength[1] = crate::career::opponent_rating(roster).unwrap_or(0);
        }
        config
    }

    /// The opponent `$116ac` leaves in `$6c60`.
    #[must_use]
    pub const fn effective_opponent(&self) -> u8 {
        match self.mode {
            Mode::Training if self.opponent < TRAINING_OPPONENT => TRAINING_OPPONENT,
            _ => self.opponent,
        }
    }
}

/// What belongs to the match rather than to a fighter, a disc or a tile. The
/// count of finished end sequences is [`GameState::finished`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MatchRecord {
    /// ST `$6ca0`.
    pub mode: Mode,
    /// ST `$6c60`.
    pub opponent: u8,
    /// ST `$6c7c`-`$6c7f`: minutes (tens, units), seconds (tens, units).
    pub clock: [u8; 4],
    /// ST `$6c81`: video frames left in the current second.
    pub clock_sub: u8,
    /// ST `$6c80`.
    pub clock_running: bool,
    /// ST `$6c82`.
    pub time_up: bool,
    /// `$6c9c`: the loop has seen the time up and rung the gong, once.
    #[cfg_attr(feature = "serde", serde(default))]
    pub gong_rung: bool,
    /// ST `player+$72` (`$6d12`, `$6d92`), two decimal digits in a word.
    pub score: [u16; 2],
    /// ST `$6c4a`: the match loop runs, so its end test does
    /// (`$9746`-`$97e2`). False in a `Default` state, which is never ended.
    pub in_match: bool,
    /// ST `$6c57`, the pause key's toggle. See [`GameState::set_paused`].
    pub paused: bool,
    /// The pause has cleared `$6c80` (`$9738`) and owes it back (`$9742`).
    pub clock_held: bool,
    /// ST `$6c56` reads 1, the escape scancode. See [`GameState::abandon`].
    pub abandoning: bool,
    /// How the match ended, once its loop has been left (`$97ea`).
    pub result: Option<Outcome>,
}

impl MatchRecord {
    /// ST `$6c9e`, the training stage from 0, `None` outside training. `$116be`
    /// starts it at 0 with opponent 16 and `$11782` raises both together.
    #[must_use]
    pub const fn training_stage(&self) -> Option<u8> {
        match self.mode {
            Mode::Training => Some(self.opponent.saturating_sub(TRAINING_OPPONENT)),
            _ => None,
        }
    }
}

/// `$11530` / `$cd9e`: `(energy, reach, speed, damage)` of the first row of
/// `$11542` whose threshold the value reaches. The comparison is signed
/// (`$11528 cmp.w d1,d0; bge`).
#[must_use]
pub fn strength_values(value: u16) -> (i16, i16, i16, i16) {
    let value = value as i16;
    let rows = tables::STRENGTH;
    let row = rows.iter().find(|r| value >= r.0);
    // A value with the sign bit set reaches no threshold; the ST would run
    // past the table. No record holds one, so take the last row.
    let &(_, energy, reach, speed, damage) = row.unwrap_or(&rows[rows.len() - 1]);
    (energy, reach, speed, damage)
}

impl GameState {
    /// The state a match starts in. `vbl` is the frame counter `$6ab4` at
    /// setup, which seeds the generator (`$968a`): the same config, value and
    /// inputs give the same match. The first tick is set-up's own frame
    /// ([`GameState::in_setup_frame`]): the counter still reads `vbl` after it.
    /// Its iteration lasts into the second ([`GameState::in_first_iteration`]).
    ///
    /// Both fighters are in their entrance and heed no input until it ends,
    /// 77 passes later. In training player 2 takes no part: it is never
    /// updated (`$6d2b` clear). With two players [`Self::opponent`] is `None`
    /// and the caller supplies both joysticks.
    ///
    /// # Panics
    ///
    /// If the opponent is not 1..=18.
    #[must_use]
    pub fn new_match(config: MatchConfig, vbl: u32) -> Self {
        Self::new_match_after(config, vbl, &Carried::default())
    }

    /// What the next match inherits from this one.
    #[must_use]
    pub fn carried(&self) -> Carried {
        Carried {
            last_right: self.players.map(|p| p.threw_left),
            mark: self.bonus.pos,
            discs: self.discs,
            cells: Some(self.players.map(|p| p.grid_cell)),
            drawn: [
                self.effects.near_address_set,
                self.effects.near_third_used,
                self.effects.flash_fourth_used,
            ],
        }
    }

    /// [`Self::new_match`] in a program that has already played a match:
    /// `before` is that one's [`Self::carried`].
    ///
    /// # Panics
    ///
    /// If the opponent is not 1..=18.
    #[must_use]
    pub fn new_match_after(config: MatchConfig, vbl: u32, before: &Carried) -> Self {
        let id = config.effective_opponent();
        let n = usize::from(id).wrapping_sub(1);
        assert!(n < tables::ARENAS.len(), "no opponent {id}");

        let mut st = GameState {
            frame: vbl,
            in_setup_frame: true,
            in_first_iteration: true,
            vbl: crate::PassVbl::default(),
            // $9690 clr.w $6ab8.
            loop_frames: 0,
            ..GameState::default()
        };
        st.seed_rng();
        st.bonus = crate::Bonus::new_match(config.mode);
        st.bonus.pos = before.mark;
        [
            st.effects.near_address_set,
            st.effects.near_third_used,
            st.effects.flash_fourth_used,
        ] = before.drawn;

        // $9e92: entries 1..=16 of both banks.
        for (i, &(tile_type, hp)) in tables::ARENAS[n].iter().enumerate() {
            st.tiles[i + 1] = Tile { tile_type, hp };
            st.tiles_far[i + 1] = Tile { tile_type, hp };
        }

        // $aa50.
        st.discs = before.discs.map(|disc| DiscSlot {
            active: 0,
            aim: DiscSlot::default().aim,
            world_y: DISC_Y,
            ..disc
        });

        // $11684.
        let (caps, clock) = tables::CAPS_CLOCK[n];
        st.match_record = MatchRecord {
            mode: config.mode,
            opponent: id,
            clock,
            // $99a8.
            clock_sub: 0x31,
            clock_running: true,
            in_match: true,
            ..MatchRecord::default()
        };

        // $11512 for player 1; $cd7c, or $ce64 for opponents 16 and up, for
        // player 2, whose speed is stored negated ($cd92).
        let p1 = strength_values(config.strength[0]);
        let p2 = if id >= TRAINING_OPPONENT {
            tables::FIXED_P2
        } else {
            let (energy, reach, speed, damage) = strength_values(config.strength[1]);
            (energy, reach, -speed, damage)
        };
        for (i, (energy, reach, speed, damage)) in [p1, p2].into_iter().enumerate() {
            st.players[i] = Player {
                world_x: START_X,
                world_y: START_Y[i],
                // $96d0 sets it from the position ($10f16, $c76c); until
                // then the record holds the match before's.
                grid_cell: before
                    .cells
                    .map_or_else(|| player::grid_cell(START_X, START_Y[i]), |c| c[i]),
                energy,
                reach,
                throw_dir_kind: speed,
                throw_damage: damage,
                disc_cap: caps[i],
                // $6ca8 / $6d28.
                threw_left: before.last_right[i],
                ..Player::default()
            };
        }

        // $6d2b: $cd30 / $ce18 set it, $cdb0 clears it and training leaves it.
        let p2_in_play = id != TRAINING_OPPONENT;
        if config.mode != Mode::TwoPlayers {
            let mut opponent = Opponent::new(id);
            opponent.in_play = p2_in_play;
            st.opponent = Some(opponent);
        }

        for who in [PlayerId::One, PlayerId::Two] {
            let p = &mut st.players[who.index()];
            if who == PlayerId::Two && !p2_in_play {
                // The ST leaves the record as it was; stand it idle.
                player::enter_anim(p, player::idle_anim(who));
                continue;
            }
            // $11490-$114e4, $ccd6-$cd2a: load the sequence, copy the first
            // frame block and count one off its hold.
            p.state_index = STATE_ENTRANCE;
            player::enter_anim(p, ANIMS[who.index()]);
            player::anim_tick(p);
        }
        st
    }
}

/// State `$1c`, the entrance. ST `$10c94` for player 1, `$c588` for player 2.
///
/// It reads no input. When the sequence runs out the fighter is idle
/// (`$f202`-`$f210`).
pub(crate) fn entrance(player: &mut Player, who: PlayerId) {
    if player.anim_cursor >= ENTRANCE_WALKS_FROM[who.index()] {
        // $10ca6-$10cae: x_delta is read, not cleared.
        player.world_x += player.x_delta - 1;
    }
    if player::anim_tick(player) == AnimStep::Ended {
        player.state_index = player::STATE_IDLE;
        player::enter_anim(player, player::idle_anim(who));
    }
}
