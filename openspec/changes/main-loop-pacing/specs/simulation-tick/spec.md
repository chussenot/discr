# Spec Delta

## ADDED Requirements

### Requirement: Standalone pacing
When no timing is supplied, the simulation SHALL run exactly one game pass and one loop iteration per video frame, which is what the original does while its work fits in a frame.

Evidence: measured - golden and tile_damage run one pass every frame

#### Scenario: Unloaded play
- **WHEN** 100 frames are simulated with no timing supplied
- **THEN** 100 passes and 100 loop iterations run

### Requirement: Catch-up after a slow iteration
When a loop iteration spans several video frames, the next iteration SHALL run that many game passes, and work done once per iteration (tile collapse) SHALL run once.

Evidence: code-read - $9698, $9716-$972e, $96ba-$96cc; $819c

#### Scenario: A two-frame iteration
- **WHEN** an iteration spans two video frames
- **THEN** the next runs two passes and one collapse step

### Requirement: Seeded randomness
All random draws SHALL come from one byte generator that advances by the low byte of the video frame counter and is reseeded from it at match start. The same start value and inputs SHALL give the same match.

Evidence: code-read - $968a, $d2cc roll; AI call probes measured

#### Scenario: Repeatability
- **WHEN** two matches start from the same value with the same inputs
- **THEN** every state is identical
