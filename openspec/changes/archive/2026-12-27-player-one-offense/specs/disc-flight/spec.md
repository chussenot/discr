# Spec Delta

## ADDED Requirements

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
