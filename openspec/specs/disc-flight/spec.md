# disc-flight Specification

## Purpose
Defines how discs are created, move, steer, bounce off the court bounds, change owner at the walls and leave play.

## Requirements

### Requirement: Eight disc slots with a three-stage life
The game SHALL have eight disc slots. A slot SHALL be live (byte 255), retiring (3 to 1) or free (0). Only a live disc moves or is tested against players. Retiring a disc adds 4 to its live byte, and the byte then drops by one per update pass until free.
Evidence: measured - active column of golden.ndjson and tile_damage.ndjson, $a4f0, $a534, $012588

#### Scenario: A retiring disc is frozen
- **WHEN** a disc is caught
- **THEN** its position and velocities stay unchanged while the slot byte reads 2, 1, 0

### Requirement: Served disc parameters
A player 2 release SHALL fill the first free slot: owner player 2, height 81, depth one less than the thrower's, x offset from the thrower -9 or +3 (standing states 15, 16) or -11 or +4 (running states 3, 4), and the thrower's depth step and damage.
Evidence: measured - serves in golden.ndjson and tile_damage.ndjson with the release frame supplied by the trace, $c068, $a972

#### Scenario: Standing throw from state 15
- **WHEN** player 2 releases from state 15
- **THEN** the disc starts 9 units left of the thrower, at height 81, carrying the thrower's depth step and damage

#### Scenario: All slots taken
- **WHEN** a release happens with no free slot
- **THEN** no disc is created

### Requirement: Served disc spin and lift
Left or right held at release SHALL give the disc that sideways velocity, of magnitude 1 (standing) or 2 (running), doubled unless the thrower's depth step is -1. Up held SHALL give vertical velocity -5.
Evidence: measured - sideways values in tile_damage.ndjson; the -5 lift is code-read, $c0ae-$c0f0

#### Scenario: Running throw to the right
- **WHEN** a thrower with depth step -3 releases from a running state with right held
- **THEN** the disc's sideways velocity is +4

#### Scenario: Lift
- **WHEN** a disc is released with up held
- **THEN** its vertical velocity starts at -5

### Requirement: Integration of a live disc
Each pass SHALL apply steering, then add the sideways velocity to x, the vertical velocity to height and the depth step to depth, then move the vertical velocity one toward zero.
Evidence: measured - disc rows of golden.ndjson, tile_damage.ndjson, p1_walk.ndjson, $a546-$a650

#### Scenario: Depth step sets the speed
- **WHEN** a disc with depth step -3 and no steering flies one pass away from any bound
- **THEN** its depth decreases by 3

#### Scenario: A one-pass vertical impulse
- **WHEN** a disc has vertical velocity 1
- **THEN** its height rises by 1 and its vertical velocity reads 0 afterwards

### Requirement: Steering toward a tracking player
While a disc carries a steering target, each pass SHALL change its sideways velocity by 1 toward the target, never pushing it past -2 or +2, or 1 toward zero when on target. The target is the player's x minus 4 (sideways only) or minus 19 (also steering height to 83).
Evidence: measured - golden.ndjson frames 11-28 and p1_walk.ndjson, $a71a-$a854; downward height steering has no clamp (code-read)

#### Scenario: Shallow steering holds height
- **WHEN** golden.ndjson is replayed from frame 11
- **THEN** the disc's x homes on player 2 and its height stays 81

#### Scenario: Deep steering climbs
- **WHEN** golden.ndjson is replayed over frames 22-24
- **THEN** the disc's height rises 81, 82, 83

### Requirement: Side bounces
A disc that would pass x = 155 or x = 0 SHALL be placed on that bound, have its sideways velocity negated and lose its steering target.
Evidence: measured - disc rows reaching 0 and 155 in golden.ndjson and tile_damage.ndjson, $a58e, $a5a6

#### Scenario: Right wall
- **WHEN** a disc at x = 154 with sideways velocity 2 moves
- **THEN** it ends at x = 155 with sideways velocity -2 and no steering

### Requirement: Near wall behaviour
A disc that would pass depth 0 SHALL stop at 0 and lose its steering. If player 2 owns it, its depth step SHALL become +1 and player 1's wall takes the impact. If player 1 owns it, ownership passes to player 2 and the depth step is negated.
Evidence: measured - tile_damage.ndjson frame 70; the transfer from handover.ndjson frame 339 columns, $a5fe-$a63c

#### Scenario: Opponent's disc hits the near wall
- **WHEN** player 2's disc with depth step -3 reaches depth 0
- **THEN** the depth step is +1 and one tile of player 1's bank takes the damage

### Requirement: Far wall behaviour
A disc that would pass depth 79 SHALL stop at 79 and lose its steering. If player 1 owns it, its depth step SHALL become -1 and player 2's wall takes the impact. If player 2 owns it, ownership passes to player 1 and the depth step is negated.
Evidence: measured - p1_walk.ndjson frame 220 (transfer); the damaging case is code-read, $a5ba-$a5fa

#### Scenario: Own disc reaches the far wall
- **WHEN** player 2's disc with depth step +1 reaches depth 79
- **THEN** the depth step is -1, the disc is player 1's and no tile is damaged

### Requirement: Ownership moves the disc counters
When a wall passes a disc to the other player, the disc's owner SHALL flip and, in the same pass, the old owner's discs-in-play count and cap SHALL each drop by one and the new owner's SHALL each rise by one.
Evidence: measured - counters in p1_walk.ndjson frame 220 and handover.ndjson frames 259, 339; the owner flip is code-read, $a5ea, $a62c

#### Scenario: Far wall transfer
- **WHEN** player 2 (4 in play, cap 4) has a disc pass to player 1 (0 in play, cap 0)
- **THEN** player 2 reads 3 and 3 and player 1 reads 1 and 1

### Requirement: Discs launched by player 1
A disc thrown by player 1 SHALL start at chest height just in front of the
thrower, travel away at the thrower's speed with that thrower's damage, belong
to player 1, angle left or right with the held direction and rise when up is
held. Each throw uses one of at most eight disc slots and counts as one out.

Evidence: code-read - $10782-$108a0, $fa3a-$fb64, $a894

#### Scenario: Straight, angled and lobbed
- **WHEN** the original is recorded throwing in each direction, standing and running, and the recording is committed as a fixture
- **THEN** the new disc's position, velocity, damage and owner match it

#### Scenario: Speed bonus active
- **WHEN** player 1 throws while holding the speed bonus
- **THEN** the disc travels at the bonus speed
