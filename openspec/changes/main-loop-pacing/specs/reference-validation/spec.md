# Spec Delta

## ADDED Requirements

### Requirement: Replay with a computed opponent
Replay against an original trace SHALL be able to compute the opponent's input itself from the recorded starting random value, and compare it and the random value with the recording.

Evidence: measured - idle match trace carries the random value and each pass's opponent byte

#### Scenario: Computed opponent
- **WHEN** a trace with the random value is replayed in this mode
- **THEN** the opponent's byte is never read from the trace and the first differing frame is reported

### Requirement: Replay with own pacing
Replay SHALL offer a mode that takes no recorded pass or iteration counts. Recorded-timing replay SHALL remain for traces in which the original fell behind, and existing agreement thresholds SHALL NOT shrink.

Evidence: measured - p1_walk has 37 frames with two passes and 37 with none

#### Scenario: Trace that never falls behind
- **WHEN** golden or tile_damage is replayed with own pacing
- **THEN** agreement is no shorter than with recorded timing
