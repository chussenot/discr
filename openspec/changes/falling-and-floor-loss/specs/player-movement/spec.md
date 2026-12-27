# Spec Delta

## ADDED Requirements

### Requirement: Falling when the floor vanishes
A player whose own cell is no longer floor SHALL start falling on that frame,
unless already in a jump or falling. The fall cannot be interrupted, marks that
player as lost and the opponent as winner, and counts as a death when its
animation ends.

Evidence: code-read - $10f16, $c76c, $10dda, $c69a, $10aba

#### Scenario: Floor destroyed under a player
- **WHEN** the original is recorded destroying the tile under each player and the recording is committed as a fixture
- **THEN** the fall starts on the recorded frame and the round ends as recorded

#### Scenario: Mid-jump
- **WHEN** the floor under a jumping player vanishes
- **THEN** the jump continues and the floor is checked again after landing

### Requirement: Jumping a one-tile gap
Walking sideways onto a missing cell with sound floor just beyond SHALL make the
player jump across it.

Evidence: code-read - $f65c-$f6e0, $f892-$f8f4, $b252-$b2d6, $109aa, $10a0e; manual - gaps

#### Scenario: Gap of one
- **WHEN** the original is recorded walking over a single hole each way and the recording is committed as a fixture
- **THEN** the player lands on the far side as recorded

### Requirement: Stumbling at an edge
Walking sideways into a gap with no floor beyond SHALL stop the player in a
stumble. If the direction is still held when the stumble ends, and the player is
not at the platform's side limit, the player SHALL fall.

Evidence: code-read - $f690-$f6a6, $f7dc, $105f4, $106b2; measured - stumble without fall at x 8, bonus_code1.ndjson f42

#### Scenario: Release in time
- **WHEN** the direction is released before the stumble ends
- **THEN** the player returns to idle

#### Scenario: Keep pushing
- **WHEN** the original is recorded walking into a two-tile gap without releasing and the recording is committed as a fixture
- **THEN** the player falls as recorded

### Requirement: Drops in depth and diagonally
Moving in depth SHALL stop at a hole straight ahead and at the back or front
limit, undoing the step onto a hole. If the direction is still held when the
stop ends, the player SHALL fall, except at the limit away from the opponent
(row 2 for player 1, row 69 for player 2), where the player only returns to
idle.

Evidence: measured - $fbb2, $fe76, $b594, $b83a, $10ac4, $10b7a, $c3bc, $c478; drop_limit_*, drop_back_p1, drop_front_p2, drop_hole_*

#### Scenario: Release at the edge
- **WHEN** the direction is released before the stop ends
- **THEN** the player returns to idle on the sound side of the edge

#### Scenario: Keep pushing
- **WHEN** the direction is held until the stop ends, at a hole or at the edge facing the opponent
- **THEN** the player moves one row over and falls

### Requirement: Diagonal drops
Moving in depth with the stick also pushed sideways, a player reaching a hole
SHALL jump diagonally if the cell one column and one row on is sound. Without
one, the step SHALL be undone and the player stumble sideways, or stop in depth
when only the row changed. Passing a side limit SHALL stumble. The cells the
original tests, its mistakes included, are kept.

Evidence: measured - $fcdc-$100c0, $b6be-$ba98; fixtures drop_jump_*, drop_bug_*, drop_block_*, drop_side_limit (drops.provenance.md)

#### Scenario: Landing cell sound
- **WHEN** the diagonal cell is sound
- **THEN** the player crosses the hole and the floor is checked again on landing

#### Scenario: Player 2 reads the wrong words
- **WHEN** player 2 moves up and left from the far row onto a hole
- **THEN** whether it jumps depends on player 1's hit-point records, not on the cell it lands on

### Requirement: Knocked over the back edge
A player in the upward knock-down on the back row (player 1 row 25 or more,
player 2 row 50 or less) SHALL, at its next animation cell, move one row further
and start falling.

Evidence: measured - $10592/$105a4, $be90/$bea0; sound_events.ndjson runs rand6 ($105c2), patch_two15 ($bebe, patched RAM); oracle only

#### Scenario: Pushed past the last row
- **WHEN** the recorded upward knock-down on the back row is replayed
- **THEN** the player moves one row over and enters the fall on the recorded frame
