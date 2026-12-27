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
Depth and diagonal movement SHALL treat missing floor and the front and back
limits like sideways movement does: jump a single gap, otherwise stumble, and
fall if the direction stays held.

Evidence: unknown - $fbbc, $fdf6-$fe2e, $fdd8, $10ac4, $10b7a, $10cb6 read only in part

#### Scenario: Measure depth drops
- **WHEN** the original is recorded walking off the back and front limits and over holes in depth and diagonally, and the recording is committed as a fixture
- **THEN** this requirement is revised to match it
