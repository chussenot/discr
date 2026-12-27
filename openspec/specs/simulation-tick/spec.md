# simulation-tick Specification

## Purpose
Defines the unit of simulated time, the order in which one tick updates the game, and the determinism every replay against the original relies on.

## Requirements

### Requirement: One tick per 50 Hz video frame
Each simulation tick SHALL represent one PAL video frame (50 Hz) and SHALL advance the frame counter by exactly one before any game update. The counter SHALL compare with the original's as a 16-bit word that wraps.
Evidence: measured - frame column of golden.ndjson, $8198, $6ab4

#### Scenario: Counter advances once per tick
- **WHEN** a tick runs on a state whose frame counter is 6949
- **THEN** the frame counter reads 6950
- **AND** it advanced once even if the tick ran no update pass or two

### Requirement: Zero, one or two update passes per frame
A tick SHALL run as many update passes as the main loop completed in that frame (0, 1 or 2 observed), and each pass SHALL consume its own pair of joystick bytes. The number of passes is an input to the simulation.
Evidence: measured - p1_walk.ndjson (37 frames with 0 passes, 37 with 2), $96ba-$96cc, $10ec6

#### Scenario: A two-pass frame uses two inputs
- **WHEN** p1_walk.ndjson is replayed over frame 224, whose passes consumed $08 then $00 for player 2
- **THEN** player 2 walks on the first pass and leaves the walk on the second, as recorded

#### Scenario: A zero-pass frame moves nothing
- **WHEN** a tick runs with no update pass
- **THEN** players and discs are unchanged and only the frame counter and any collapse steps advance

### Requirement: Order of operations within a pass
An update pass SHALL run, in order: the eight disc slots from 0 to 7, player 1, player 2, the round-over flags, the retired-slot countdown, then player 2's throw release.
Evidence: measured - golden.ndjson and tile_damage.ndjson replayed with all player rows compared, $96be, $a4ea, $10eac, $012582

#### Scenario: A caught disc counts down on the same pass
- **WHEN** a disc is caught during a pass
- **THEN** its slot byte reads 2 at the end of that frame, then 1, then 0

#### Scenario: Players react after the discs have moved
- **WHEN** a disc's update makes a player start to intercept it
- **THEN** that player's intercept handler runs in the same pass

### Requirement: Collapse advances after the passes
Tile collapse SHALL advance after all update passes of a frame, once per outer main-loop iteration. The iteration count is a separate input from the pass count.
Evidence: measured - p1_walk.ndjson (237 iterations over 275 frames), $96b6, $14ba4

#### Scenario: A frame without an outer iteration does not advance a collapse
- **WHEN** a frame has zero outer iterations while a tile is collapsing
- **THEN** the collapse makes no progress during that frame

#### Scenario: Collapse completing late in a frame
- **WHEN** p1_walk.ndjson frame 143 is replayed, where a collapse completes on a frame with a player moving
- **THEN** the movement uses the floor as it was before the collapse step, as recorded

### Requirement: Deterministic integer simulation
The simulation SHALL use integer arithmetic only and SHALL read no clock, random source or other state outside its own game state and the tick's inputs, so equal states given equal inputs produce equal states.
Evidence: code-read - no float, clock, hash-ordered collection or random source in the simulation sources

#### Scenario: Two replays agree
- **WHEN** the same starting state is driven twice with the same sequence of inputs, pass counts and iteration counts
- **THEN** the two resulting states are equal after every tick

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
