# Spec Delta

## ADDED Requirements

### Requirement: Opponent animation is compared, not fed
Trace replay SHALL NOT supply player 2's animation cursor, hit box or horizontal
offset after the seeding frame; the simulation's values SHALL be compared with
the recording. No trace gate's required agreement may decrease to achieve this.

Evidence: code-read - current feed list and gate numbers in the repository

#### Scenario: Bare replay
- **WHEN** each committed gate is run after the feed is removed
- **THEN** each reaches at least its previous agreement count

#### Scenario: Regression in player 2's animation
- **WHEN** the simulated player 2 cursor differs from a recording without waivers
- **THEN** the replay reports a divergence on that field
