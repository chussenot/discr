# bonuses Specification

## Purpose

Bonus tiles on the back walls, the powers they give, and the barrier that can
appear in mid-court.

## Requirements

### Requirement: Bonus roll
While no bonus tile and no barrier is out, the game SHALL roll every 20 game passes counted only in that time. Of 128 values: 4 give the barrier, 4 fast throw, 2 double damage, 2 shield, 2 long reach, 1 tile breaker, 113 nothing.

Evidence: measured - bonus_probes.ndjson roll, gate ($9c52-$9d84); oracle-only

#### Scenario: Roll buckets
- **WHEN** the original's roll is probed with every random value
- **THEN** the simulation chooses the same outcome for each

### Requirement: Bonus tile
A bonus SHALL mark one tile position, chosen at random from all eight even if destroyed, on both back walls at once. Unclaimed, it lasts 250 game passes after the one that placed it and is removed on the next, without changing the tile's hit points.

Evidence: measured - bonus_probes.ndjson lifetime, claim; bonus_hatari.ndjson unclaimed; $9aea-$9b36, $9ca8

#### Scenario: Unclaimed bonus
- **WHEN** no disc strikes the marked tile for 250 passes
- **THEN** both marks vanish and both tiles keep their hit points

### Requirement: Claiming a bonus
The first disc to strike a marked tile SHALL give that power to the disc's owner and one point, remove the mark on that wall (the other wall's mark goes on the next game pass), and leave the tile's hit points unchanged. It replaces any power the owner already held. A marked position whose tile is destroyed SHALL be claimed the same way.

Evidence: measured - pickup at bonus.ndjson f151; bonus_probes.ndjson claim; $a298-$a2ce, $9fa6-$9fde

#### Scenario: Near wall
- **WHEN** player 2's disc strikes the marked tile on the wall behind player 1
- **THEN** player 2 holds the power and scores one point, and the tile is undamaged

#### Scenario: Far wall
- **WHEN** player 1's disc strikes the marked tile on the wall behind player 2
- **THEN** player 1 holds the power and scores one point

#### Scenario: Marked position without a tile
- **WHEN** a disc strikes a marked position whose tile is destroyed
- **THEN** its owner holds the power and scores one point

### Requirement: Power duration
Fast throw SHALL last 500 video frames and shield and long reach 1000, counted only while the match clock runs. Double damage SHALL last 5 uses and tile breaker 3, a use being a disc of the holder damaging a tile or striking the opponent, shielded or not. A strike on an indestructible tile without tile breaker is not a use.

Evidence: measured - bonus_probes.ndjson claim, tile_hit, body_hit, vbl; table $9aa2, $8230-$824c

#### Scenario: Use-counted power
- **WHEN** a holder of tile breaker damages three tiles
- **THEN** the power is gone

#### Scenario: Timed power
- **WHEN** 1000 unpaused video frames pass with a shield
- **THEN** the shield is gone

### Requirement: Double damage
With double damage the holder's disc SHALL take twice its damage from a tile and from the opponent's energy.

Evidence: measured - bonus_code1.ndjson f992, f999; bonus_probes.ndjson tile_hit, body_hit ($11188, $c9c0)

#### Scenario: Tile hit
- **WHEN** a holder's disc of damage 3 strikes a tile
- **THEN** the tile loses 6

### Requirement: Fast throw
While a fighter holds fast throw, its throws SHALL travel at depth speed 5 instead of its own, with unchanged damage.

Evidence: measured - bonus_probes.ndjson throw ($b436, $b4e6, $c094, $c128, $fa54, $fb04, $1079c, $10830)

#### Scenario: Throw with the power
- **WHEN** a holder throws
- **THEN** the disc's depth speed is 5 toward the opponent

### Requirement: Tile breaker
With tile breaker the holder's disc SHALL damage indestructible tiles like any other.

Evidence: measured - bonus_probes.ndjson tile_hit ($9f90, $a282)

#### Scenario: Indestructible tile
- **WHEN** a holder's disc of damage 3 strikes a tile holding 7
- **THEN** the tile holds 4

### Requirement: Shield
A shield SHALL protect its holder: a disc striking the holder costs no energy. The strike still knocks the holder and still scores for the thrower.

Evidence: measured - bonus_probes.ndjson body_hit ($1117c, $c9b4)

#### Scenario: Shielded holder is struck
- **WHEN** an opponent's disc strikes a shielded fighter
- **THEN** its energy is unchanged and the opponent gains a point

### Requirement: Long reach
With long reach the holder SHALL begin moving to meet an incoming disc from a depth distance of 50 (inclusive) instead of its own reach. The depth at which it catches is unchanged.

Evidence: measured - bonus_probes.ndjson reach ($cb56-$cb88, $1131a-$11348)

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
The barrier SHALL appear at mid-depth at a lateral position that is a multiple of 16 from 0 to 112, and leave after 250 game passes.

Evidence: measured - barrier_state.ndjson, bonus_probes.ndjson lifetime; $9ab6-$9ae8, $9c52-$9c98

#### Scenario: Barrier left alone
- **WHEN** no disc meets the barrier for 250 game passes
- **THEN** it leaves

### Requirement: Barrier deflection
A disc at height 70 or more, from 8 left to 16 right of that position, that crosses depth 40 SHALL be sent back: its depth speed becomes 1 toward where it came from, and the barrier starts to leave.

Evidence: measured - barrier_window.ndjson, bonus_probes.ndjson barrier_test (oracle); bonus_hatari.ndjson barrier (Hatari); $9b3e-$9c34

#### Scenario: High disc crosses
- **WHEN** a disc at height 81 and depth 41, moving toward player 1 inside the barrier's width, moves to depth 40 or less
- **THEN** it ends the pass one deeper than that move, at depth speed 1 away from player 1

#### Scenario: Low or wide disc
- **WHEN** a disc crosses depth 40 below height 70 or outside the width
- **THEN** it is not affected

#### Scenario: Second disc while leaving
- **WHEN** another such disc crosses during the 8 game passes the barrier takes to leave
- **THEN** it is sent back too
