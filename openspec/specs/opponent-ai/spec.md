# opponent-ai Specification

## Purpose
Defines the computer opponent: how player 2's joystick byte is decided from the game state, one decision per main-loop pass, including the original's own mistakes.

## Requirements

### Requirement: One joystick byte per pass
Each main-loop pass the computer opponent SHALL produce one joystick byte (directions plus fire) for player 2, from the game state, the shared random byte and its stride, the bonus information and its own plan in progress.
Evidence: measured - ai_calls.ndjson, 2168 recorded calls, $d2cc, $6da1

#### Scenario: Recorded calls are reproduced
- **WHEN** every record of ai_calls.ndjson is replayed
- **THEN** byte, random byte, latch, priority, remaining plan and watched disc all equal the original's

### Requirement: Eighteen rule tables
The opponent number 1-18 SHALL select one of 18 ordered rule tables, with row counts 6, 9, 9, 11, 16, 18, 18, 18, 18, 14, 14, 18, 18, 18, 20, 0, 1, 3. A table with no rows SHALL produce no input.
Evidence: measured - ai_calls.ndjson covers all 18 tables, $e3f2, $ce7e

#### Scenario: Training opponent
- **WHEN** opponent 16 is asked for a decision
- **THEN** the byte is 0

### Requirement: Priority, threshold and random roll
A rule SHALL be considered only if nothing is latched, or it outranks the latch and has a different identity. A considered rule first advances the random byte by the stride and is skipped if the result exceeds its threshold. Each rule whose condition holds replaces the plan; later rules are still considered.
Evidence: measured - random byte and latch in ai_calls.ndjson, $d2ec-$d2fa

#### Scenario: The roll is spent even when the condition fails
- **WHEN** a considered rule passes its roll and its condition is false
- **THEN** the random byte has still advanced by the stride

#### Scenario: Threshold 255
- **WHEN** a considered rule has threshold 255
- **THEN** it always proceeds to its condition

### Requirement: Rule conditions
Rules SHALL choose among 23 conditions: escape a destroyed cell, dodge a disc, return the opponent's disc (strike, intercept, reach, bank), shadow its own disc, aim a throw at player 1 or at one of player 1's tiles, or wander. Throwing conditions require discs in play below the cap.
Evidence: measured - ai_calls.ndjson and reports/part15-ai.md, $d4ea-$e158

#### Scenario: Nothing to throw
- **WHEN** the opponent's discs in play equal its cap and a throwing rule is rolled
- **THEN** that rule does not replace the plan

### Requirement: Plans and steps
A passing rule SHALL compile a plan of up to three steps (walk to a point, walk through it, hold a stroke, wait, hold a byte for N passes) and latch it. The plan advances one step per pass, and ending it takes one pass with no output.
Evidence: measured - plan and latch in ai_calls.ndjson, $e222-$e37a

#### Scenario: Maneuver end
- **WHEN** the current step is the end of the plan
- **THEN** the byte is 0 and nothing is latched afterwards

### Requirement: Walk steps
A walk step SHALL hold the directions toward its target and count as arrived when x is within 4 and depth is from 2 short to exactly on the target. It SHALL be abandoned if the target's floor cell is destroyed or player 2 is in state 13, 14, 24 or 25.
Evidence: measured - ai_calls.ndjson, $e2d0-$e370

#### Scenario: Arrival window
- **WHEN** the target depth is 64 and player 2 is at depth 65
- **THEN** the step has not arrived

### Requirement: Latch abandonment
A plan made for returning a disc SHALL be dropped when the sensed disc changes, and a shadowing plan also when that disc comes within 12 depth units of player 2. Other plans SHALL run to their end.
Evidence: measured - ai_calls.ndjson, $e222, $e244, $cea6

#### Scenario: A different disc becomes the nearest
- **WHEN** a strike plan is latched and another disc becomes the sensed one
- **THEN** the plan is dropped with no output

### Requirement: Routes avoid holes
The opponent SHALL walk only to standing cells, using a straight line where its reach table allows one that does not cross a destroyed cell, else by way of its first preferred neighbour that does.
Evidence: measured - probed calls, reports/part15-ai.md, $d204, $a07a

#### Scenario: Destroyed destination
- **WHEN** a condition would send player 2 to a destroyed cell of its floor
- **THEN** that destination is refused

### Requirement: The original's mistakes are kept
The opponent SHALL reproduce the original's defects, among them: strongest-tile-first never engages, the least-worn walk never succeeds, a banking stroke can plan an unreachable cell, and reading left of the court returns data from outside the column table.
Evidence: measured - ai_calls.ndjson; list in reports/part15-ai.md, $ddac, $dfa8, $d48e, $d336

#### Scenario: Least-worn walk
- **WHEN** the least-worn-cell rule is rolled
- **THEN** it never produces a plan

#### Scenario: Known limit at x = 9
- **WHEN** a disc arrives at exactly x = 9
- **THEN** the unlisted cell reads as destroyed, although the original reads a renderer value there

### Requirement: The opponent decides inside each game pass
Against the computer, the opponent SHALL decide once in every game pass, after player 1 has moved and before player 2 moves, using the state at that moment, and only while the opponent is in play. No player 2 input is taken from outside.

Evidence: code-read - $10eac-$10ed2

#### Scenario: Two passes in a frame
- **WHEN** a frame holds two passes
- **THEN** the opponent decides twice and each decision drives its own pass

#### Scenario: Human opponent
- **WHEN** two humans play
- **THEN** no opponent decision is made and no random draw is taken for it
