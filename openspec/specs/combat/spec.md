# combat Specification

## Purpose
Defines what happens when a disc meets a player: tracking, catching, striking, energy loss, knock-down and death.

## Requirements

### Requirement: Strike detection
A disc SHALL strike a player when it crosses the player's depth in its travel direction and lies within x from `px - 8 + b0` to `px + b0 + b1` and height from `99 + b2` to `99 + b2 + b3`, where px is the player's x and b0-b3 its current hit box. A downed player cannot be struck.
Evidence: measured - golden.ndjson strikes, player 2's box supplied by the trace, $10fd8, $c826

#### Scenario: Passing without crossing
- **WHEN** a disc stays on one side of a player's depth during a pass
- **THEN** no strike happens

### Requirement: Damage only from the opponent's disc
A strike SHALL subtract the disc's damage from the struck player's energy only when the other player owns the disc. A player's own disc still bounces off and knocks, without damage.
Evidence: measured - player 1 energy in golden.ndjson (5, 2, 0); player 2's side is code-read, $1116e, $c9a6

#### Scenario: Own disc
- **WHEN** player 2's own disc strikes player 2
- **THEN** player 2's energy is unchanged and the disc reverses

### Requirement: Energy and being down
Energy SHALL be clamped at 0, and a player SHALL be marked down only when a strike would take energy below 0. A strike that leaves exactly 0 does not mark the player down.
Evidence: code-read - $111c4 (bpl skips the down flag); golden.ndjson covers 2 minus 3

#### Scenario: Overkill
- **WHEN** a player with 2 energy takes 3 damage
- **THEN** energy is 0 and the player is down

#### Scenario: Exactly zero
- **WHEN** a player with 3 energy takes 3 damage
- **THEN** energy is 0 and the player is not down

### Requirement: Bounce and knock-down reaction
A strike SHALL reverse the disc's depth step, move the disc by the new step and drop its steering. A walking player (states 1-4, 21, 22) keeps its state; otherwise the player enters state 11 or 12 according to the side the disc came from.
Evidence: measured - golden.ndjson frames 64 and 89, p1_walk.ndjson frame 256; state 12 is code-read, $111ce, $ca06

#### Scenario: Knocked down from idle
- **WHEN** golden.ndjson is replayed over frame 64
- **THEN** player 1 goes from state 0 to 11 and the disc leaves with depth step +1

### Requirement: Tracking a returning disc
An idle player SHALL start tracking a disc it owns that approaches within its reach (12 for player 1, 26 for player 2): the disc gains a steering target on that player. A player whose facing value is 7 does not track.
Evidence: measured - steering column of golden.ndjson, tile_damage.ndjson, p1_walk.ndjson, $112f4, $cb2c

#### Scenario: A busy player ignores the disc
- **WHEN** a disc approaches a player who is not idle
- **THEN** no steering target is installed by that player

### Requirement: Reach or step across
When a tracked disc is 10 to 12 depth units from the player, the player SHALL step (state 18) if the disc is 13-36 right or 16-49 left of `px - 3` and the floor 12 units that way is standing, SHALL reach (state 27) if it is nearer or that floor is gone, and SHALL do nothing if farther.
Evidence: measured - golden.ndjson frame 22, tile_damage.ndjson frame 112, p1_walk.ndjson frame 272; the right-hand side is code-read, $cb9e, $11362

#### Scenario: Disc close to the player
- **WHEN** the tracked disc is within 12 units of the pivot
- **THEN** the player enters state 27 without moving

### Requirement: Player 2 catches
Player 2 SHALL catch its own disc crossing its depth when in state 18 with the disc's x in [px - 26, px], or in state 27 with it in [px - 16, px + 16]. A catch retires the disc and lowers player 2's discs in play by one. A miss goes on to the strike test.
Evidence: measured - golden.ndjson frame 34 (state 18), tile_damage.ndjson frame 124 (state 27), $ca96, $cb06

#### Scenario: Catch while reaching
- **WHEN** tile_damage.ndjson is replayed over frame 124
- **THEN** the disc starts retiring and player 2's count drops by one

#### Scenario: Missed intercept
- **WHEN** player 2 in state 18 misses the catch window
- **THEN** player 2 goes to state 17 before the strike test

### Requirement: Death flags the opponent and clears discs
When a player enters state 23 the other player SHALL be flagged as round over. A live disc whose owner is down or flagged SHALL be retired and that owner's discs-in-play count lowered.
Evidence: measured - golden.ndjson frames 97-98, $f1b4, $a55e-$a578

#### Scenario: Player 1 dies
- **WHEN** golden.ndjson is replayed past frame 97
- **THEN** player 2's live discs start retiring on the following frame

### Requirement: Player 1 standing throw
With fewer discs out than allowed, fire with up, left or right SHALL start a
standing throw: a small side step whose side follows the direction and the
free floor. Fire with no direction SHALL do nothing. At the disc allowance no
throw starts.

Evidence: code-read - $f21e, $f306-$f410; manual - throwing controls

#### Scenario: Throw with a disc available
- **WHEN** the original is recorded throwing left, right and straight up and the recording is committed as a fixture
- **THEN** the simulated state, position and release frame match it

#### Scenario: Nothing to throw
- **WHEN** player 1 presses fire with a direction and no disc available
- **THEN** no throw animation starts

### Requirement: Player 1 running throw
Fire during a sideways walk SHALL start a running throw in that direction when
there is standing room 38 units ahead: a slide, a lunge and a release.
Otherwise a standing throw SHALL start.

Evidence: code-read - $f5ea, $f322-$f4b4, $fa0c, $fabe

#### Scenario: Room ahead
- **WHEN** the original is recorded pressing fire while walking each way and the recording is committed as a fixture
- **THEN** the slide, lunge and release match it

### Requirement: Catching your own disc
Player 1 SHALL catch its own disc when it arrives during a reach or catch pose
and lies inside that pose's sideways window; the disc leaves play and can be
thrown again. An opponent's disc SHALL NOT be caught.

Evidence: code-read - $1100c-$1102c, $1125e-$112ee

#### Scenario: Own disc in the window
- **WHEN** the original is recorded catching a returning disc and the recording is committed as a fixture
- **THEN** the disc retires and the discs-out count drops on the same tick

#### Scenario: Missed catch
- **WHEN** the disc arrives outside the window
- **THEN** the pose is broken and the normal hit test decides what happens

### Requirement: Own disc does no damage
A player struck by their own disc SHALL be knocked down and the disc SHALL
bounce away, without losing energy.

Evidence: code-read - $1116e-$111ce

#### Scenario: Hit by own disc
- **WHEN** the original is recorded letting an own disc strike player 1 and the recording is committed as a fixture
- **THEN** energy is unchanged and the knock-down matches

### Requirement: Shield stance
Fire with down SHALL raise a shield, placed to the left, centre or right by the
sideways direction. While held the player waits; when an incoming disc comes
close the player SHALL swing high or low to meet it; releasing lowers it.

Evidence: code-read - $f4d4-$f5cc, $1010a-$10554; $af50 for player 2; manual - shield controls

#### Scenario: Hold and swing
- **WHEN** the original is recorded holding the shield as a disc approaches, on each side, and the recording is committed as a fixture
- **THEN** the stance, swing and timing match it

### Requirement: Shield deflection
A shield swing SHALL turn back an approaching disc that falls inside the
swing's sideways window, with no energy lost, shifting its sideways speed by
side and pushing the defender one step back. Deflecting an opponent's disc
SHALL make it the defender's, except in training.

Evidence: code-read - $11030-$110ec, $c87e onwards; measured - none

#### Scenario: Deflect an opponent's disc
- **WHEN** the original is recorded deflecting with each player and the recording is committed as a fixture
- **THEN** disc speed, ownership, disc counts and the defender's row match it

### Requirement: Opponent throw releases from its animation
The disc thrown by player 2 SHALL leave its hand on the release frame of its
standing-throw or running-throw animation, with nothing but the simulation
deciding the moment.

Evidence: measured - $c068/$c0fe release on exact cells (golden.ndjson f51); code-read - running throws

#### Scenario: Live throw
- **WHEN** the opponent AI presses fire with a direction and has a disc available
- **THEN** a disc appears on the release frame and player 2 follows through

#### Scenario: No disc available
- **WHEN** player 2 already has as many discs out as it is allowed
- **THEN** no throw starts

### Requirement: Uncommitted intercept ends
A player in the intercept pose who does not commit SHALL return to idle when the
pose's animation ends.

Evidence: code-read - $c196 shares the tail at $ac40; end of sequence at $ac78 restores idle. $1089e for player 1

#### Scenario: Fire not held
- **WHEN** a player enters the intercept pose and does not hold fire at a commit frame
- **THEN** the player is idle again after the pose's last frame
