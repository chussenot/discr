# Spec Delta

## Purpose

Bonus tiles on the back walls, the powers they give, and the barrier that can
appear in mid-court.

## ADDED Requirements

### Requirement: Bonus roll
While no bonus tile and no barrier is out, the game SHALL roll every 20 game passes. Of 128 values: 4 give the barrier, 4 fast throw, 2 double damage, 2 shield, 2 long reach, 1 tile breaker, 113 nothing.

Evidence: code-read - $9c52-$9d84; placements of fast throw seen in bonus.ndjson

#### Scenario: Roll buckets
- **WHEN** the original's roll is probed with every random value
- **THEN** the simulation chooses the same outcome for each

### Requirement: Bonus tile
A bonus SHALL mark one tile position, chosen at random from all eight even if destroyed, on both back walls at once. Unclaimed, it lasts 250 game passes and disappears without changing the tile.

Evidence: measured - 250-frame expiry in two captures; $9aea-$9b36, $9ca8

#### Scenario: Unclaimed bonus
- **WHEN** no disc strikes the marked tile for 250 passes
- **THEN** both marks vanish and both tiles keep their hit points

### Requirement: Claiming a bonus
The first disc to strike a marked tile SHALL give that power to the disc's owner and one point, remove the mark, and leave the tile's hit points unchanged. It replaces any power the owner already held.

Evidence: measured - pickup at bonus.ndjson f151; $a298-$a2ce, $9fa6-$9fde

#### Scenario: Near wall
- **WHEN** player 2's disc strikes the marked tile on the wall behind player 1
- **THEN** player 2 holds the power and scores one point, and the tile is undamaged

#### Scenario: Far wall
- **WHEN** player 1's disc strikes the marked tile on the wall behind player 2
- **THEN** player 1 holds the power and scores one point

### Requirement: Power duration
Fast throw SHALL last 500 video frames and shield and long reach 1000, counted only while the match clock runs. Double damage SHALL last 5 uses and tile breaker 3, a use being a disc of the holder damaging a tile or striking the opponent.

Evidence: code-read - table $9aa2, $8230-$824c; tile breaker count measured 3,2,1,0

#### Scenario: Use-counted power
- **WHEN** a holder of tile breaker damages three tiles
- **THEN** the power is gone

#### Scenario: Timed power
- **WHEN** 1000 unpaused video frames pass with a shield
- **THEN** the shield is gone

### Requirement: Double damage
With double damage the holder's disc SHALL take twice its damage from a tile and from the opponent's energy.

Evidence: measured for tiles - bonus_code1.ndjson f992, f999; code-read for bodies $11188, $c9c0

#### Scenario: Tile hit
- **WHEN** a holder's disc of damage 3 strikes a tile
- **THEN** the tile loses 6

### Requirement: Fast throw
While a fighter holds fast throw, its throws SHALL travel at depth speed 5 instead of its own, with unchanged damage.

Evidence: code-read - $b436, $b4e6, $c094, $c128, $fa54, $fb04, $1079c, $10830

#### Scenario: Throw with the power
- **WHEN** a holder throws
- **THEN** the disc's depth speed is 5 toward the opponent

### Requirement: Tile breaker
With tile breaker the holder's disc SHALL damage indestructible tiles like any other.

Evidence: code-read - $9f90, $a282

#### Scenario: Indestructible tile
- **WHEN** a holder's disc of damage 3 strikes a tile holding 7
- **THEN** the tile holds 4

### Requirement: Shield
A shield SHALL protect its holder: a disc striking the holder costs no energy. The strike still knocks the holder and still scores for the thrower.

Evidence: code-read - $1117c, $c9b4

#### Scenario: Shielded holder is struck
- **WHEN** an opponent's disc strikes a shielded fighter
- **THEN** its energy is unchanged and the opponent gains a point

### Requirement: Long reach
With long reach the holder SHALL begin moving to meet an incoming disc from a depth distance of 50 instead of its own reach.

Evidence: code-read - $cb56-$cb88, $1131a-$11348

#### Scenario: Far disc
- **WHEN** a disc is 40 deep from a holder whose own reach is 26
- **THEN** the holder reacts to it

### Requirement: The opponent sees the bonus
The computer opponent SHALL decide using the power it holds and the position of the current bonus tile.

Evidence: measured - AI call probes ($cf4e, $d0a0, $ddac; reports/part15-ai.md)

#### Scenario: Bonus on the wall
- **WHEN** a bonus tile is out and the opponent decides
- **THEN** its decision equals the original's for the same state with that bonus

### Requirement: Mid-court barrier
The barrier SHALL appear at a random lateral position at mid-depth for up to 250 passes. A high disc that crosses it within its width is sent back toward where it came from at depth speed 1, and the barrier then goes. Its behaviour has not been observed running.

Evidence: unknown - read only at $9ab6-$9ae8, $9b3e-$9c34, $9c52-$9c98

#### Scenario: Barrier is recorded
- **WHEN** the original is recorded with a barrier out and a disc crossing it
- **THEN** the recording is committed as a fixture and this requirement is revised to match it
