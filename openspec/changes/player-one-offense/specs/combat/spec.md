# Spec Delta

## ADDED Requirements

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
