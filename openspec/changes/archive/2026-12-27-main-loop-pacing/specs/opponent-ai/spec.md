# Spec Delta

## ADDED Requirements

### Requirement: The opponent decides inside each game pass
Against the computer, the opponent SHALL decide once in every game pass, after player 1 has moved and before player 2 moves, using the state at that moment, and only while the opponent is in play. No player 2 input is taken from outside.

Evidence: code-read - $10eac-$10ed2

#### Scenario: Two passes in a frame
- **WHEN** a frame holds two passes
- **THEN** the opponent decides twice and each decision drives its own pass

#### Scenario: Human opponent
- **WHEN** two humans play
- **THEN** no opponent decision is made and no random draw is taken for it
