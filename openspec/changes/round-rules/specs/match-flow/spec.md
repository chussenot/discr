# Spec Delta

## Purpose

How a single match starts, is scored, is timed and ends, and who wins it.

## ADDED Requirements

### Requirement: A match is one bout
A match SHALL be a single bout on one pair of floors with no inner rounds. A fighter who has lost SHALL NOT be revived and the floors SHALL NOT be redealt; a new match starts from a fresh setup.

Evidence: code-read - init $9628-$96b6, loop $9698-$97d6, exit $97ea

#### Scenario: A fighter loses
- **WHEN** one fighter's energy goes below zero
- **THEN** the match ends after the end sequences, with no second round

### Requirement: Arena layout comes from the opponent
At match start both floors SHALL receive the same eight tiles, with the pattern and hit points that the original's arena table holds for the chosen opponent; the walkable copies start with one hit point.

Evidence: code-read - $9e92, table $6296; matches the challenge seed (opponent 15)

#### Scenario: First opponent
- **WHEN** a match against opponent 1 starts
- **THEN** all sixteen hit tiles have 2 hit points and tile kinds alternate as in the table

#### Scenario: Every opponent
- **WHEN** the original's setup routine is run for each opponent
- **THEN** both floors equal the simulation's setup

### Requirement: Discs and clock come from the opponent
At match start no disc SHALL be in flight or counted as thrown, and each side's disc capacity and the match duration SHALL be the original's values for the opponent. Capacity and duration differ between opponents (one minute to five).

Evidence: code-read - $aa50, $11684, table $6716; seed snapshot agrees for opponent 15

#### Scenario: Opponent 15
- **WHEN** a match against opponent 15 starts
- **THEN** capacities are 0 for player 1 and 4 for player 2 and the clock reads 5:00

### Requirement: Fighter strength sets starting values
Each fighter's starting energy, throw speed, throw damage and reach SHALL be taken from the original's strength table for that fighter. In training the opponent gets the original's fixed training values.

Evidence: code-read - $11512-$11542, $cd7c-$cdae, $ce64; seed shows 5 and 15 energy

#### Scenario: Two different fighters
- **WHEN** a match starts between a fighter of the lowest and one of the highest strength class
- **THEN** their energies are 5 and 15 respectively

### Requirement: Fighters enter the arena
At match start both fighters SHALL begin at the original's off-floor position and walk on by the original's entrance sequence before normal control begins. Where and when control begins is not yet measured.

Evidence: unknown - start values code-read at $1147e and $ccba; the sequence is unobserved

#### Scenario: Entrance is recorded
- **WHEN** the original is recorded from match setup until both fighters accept input
- **THEN** the recording is committed as a fixture and this requirement is revised to match it

### Requirement: One point per body hit and per destroyed tile
A side SHALL score one point when a disc of its colour strikes the other fighter and one point for each tile it destroys on the other floor. Scores start at zero and never decrease. A strike by a fighter's own disc scores nothing.

Evidence: measured - idle match oracle run, six P2 points; $a0b4, $a382, $c9ac, $11174

#### Scenario: Idle match
- **WHEN** the original challenge seed runs with no input
- **THEN** player 2's score rises by one at frames 157, 247, 280, 345, 529 and 645

### Requirement: Match clock
The clock SHALL count down once every 50 video frames, independently of game speed, and SHALL stop while the game is paused. Time is up at the first second boundary after it reads 0:00.

Evidence: code-read - VBL handler $81dc-$822e; pause $9732

#### Scenario: A second passes
- **WHEN** 50 video frames pass unpaused
- **THEN** the clock is one second lower

#### Scenario: Paused
- **WHEN** the game is paused for any number of frames
- **THEN** the clock does not change

### Requirement: Time-up and sudden death
When time is up and neither fighter has lost, the side with the higher score SHALL win. With equal scores play SHALL continue until the scores differ. In training there is no score comparison.

Evidence: code-read - $9760-$97cc

#### Scenario: Scores differ
- **WHEN** time is up with scores 6 and 4
- **THEN** the side with 6 wins and the other is out

#### Scenario: Tie
- **WHEN** time is up with equal scores and a side then scores
- **THEN** that side wins

### Requirement: Losing by elimination
A fighter who is marked down by damage or who falls SHALL lose, whatever the score and the time left.

Evidence: measured - idle match, energy 5, 2, 0 then out; a fall is code-read at $10dda

#### Scenario: Ahead on points but out of energy
- **WHEN** the side with the higher score is marked down
- **THEN** the other side wins

### Requirement: End sequences and result
Once decided, discs SHALL be cleared, the loser SHALL play its defeat sequence and the winner its victory sequence. The match SHALL end when both have finished (in training, the first), and then report winner and both scores.

Evidence: measured - idle match, sequences end at frames 717 and 905, exit at 925; $9746-$975c

#### Scenario: Idle match ends
- **WHEN** the original challenge seed runs with no input
- **THEN** player 1 is out at frame 646, the two sequences finish at 717 and 905 and the match ends by 925

### Requirement: Abandoning a match
A player SHALL be able to abandon a running match, which ends it with no winner credited.

Evidence: code-read - escape scancode test $97d0-$97e2

#### Scenario: Escape
- **WHEN** the abandon key is pressed during a match
- **THEN** the match ends at once and no result is credited
