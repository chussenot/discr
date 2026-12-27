# match-flow Specification

## Purpose

How a single match starts, is scored, is timed and ends, and who wins it.

## Requirements

### Requirement: A match is one bout
A match SHALL be a single bout on one pair of floors with no inner rounds. A fighter who has lost SHALL NOT be revived and the floors SHALL NOT be redealt; a new match starts from a fresh setup.

Evidence: code-read - init $9628-$96b6, loop $9698-$97d6, exit $97ea

#### Scenario: A fighter loses
- **WHEN** one fighter's energy goes below zero
- **THEN** the match ends after the end sequences, with no second round

### Requirement: Arena layout comes from the opponent
At match start both floors SHALL receive the same eight tiles, with the pattern and hit points that the original's arena table holds for the chosen opponent; the walkable copies start with one hit point.

Evidence: measured - $9e92, table $6296, run for opponents 1..18 (match_setup)

#### Scenario: First opponent
- **WHEN** a match against opponent 1 starts
- **THEN** all sixteen hit tiles have 2 hit points and tile kinds alternate as in the table

#### Scenario: Every opponent
- **WHEN** the original's setup routine is run for each opponent
- **THEN** both floors equal the simulation's setup

### Requirement: Discs and clock come from the opponent
At match start no disc SHALL be in flight or counted as thrown, and each side's disc capacity and the match duration SHALL be the original's values for the opponent. Capacity and duration differ between opponents (two
minutes to five on the roster of 15, one minute in training).

Evidence: measured - $aa50, $11684, table $6716, opponents 1..18 (match_setup); Hatari for opponent 15

#### Scenario: Opponent 15
- **WHEN** a match against opponent 15 starts
- **THEN** capacities are 0 for player 1 and 4 for player 2 and the clock reads 5:00

### Requirement: Fighter strength sets starting values
Each fighter's starting energy, throw speed, throw damage and reach SHALL be taken from the original's strength table for that fighter. In training the opponent gets the original's fixed training values.

Evidence: measured - $11512-$11542, $cd7c-$cdae, $ce64; each threshold and opponent (match_setup)

#### Scenario: Two different fighters
- **WHEN** a match starts between a fighter of the lowest and one of the highest strength class
- **THEN** their energies are 5 and 15 respectively

### Requirement: Fighters enter the arena
At match start both fighters SHALL begin off the floor at the original's start
position, play the original's entrance sequence and accept control only when it
ends, 76 video frames after setup. The match clock SHALL run during the
entrance. In training the opponent does not enter.

Evidence: measured - match_entrance, match_setup entrance records (oracle, one pass per frame); $1147e, $ccba, $f210

#### Scenario: Control begins
- **WHEN** a match starts and player 1 holds a direction from the first frames
- **THEN** both fighters move from x 159 to x 117 without heeding input, control begins 76 frames after setup and the clock then reads more than one second less

### Requirement: One point per body hit and per destroyed tile
A side SHALL score one point when a disc of its colour strikes the other fighter and one point for each tile it destroys on the other floor. Scores start at zero and never decrease. A strike by a fighter's own disc scores nothing.

Evidence: measured - idle match oracle run, six P2 points; $a0b4, $a382, $c9ac, $11174

#### Scenario: Idle match
- **WHEN** the original challenge seed runs with no input
- **THEN** player 2's score rises by one at frames 157, 247, 280, 345, 529 and 645

### Requirement: Match clock
The clock SHALL count down once every 50 video frames, independently of game speed, and SHALL stop while the game is paused. Time is up at the first second boundary after it reads 0:00.

Evidence: measured - VBL handler $81dc-$822e (match_clock); pause $9732, key $19 (match_end)

#### Scenario: A second passes
- **WHEN** 50 video frames pass unpaused
- **THEN** the clock is one second lower

#### Scenario: Paused
- **WHEN** the game is paused for any number of frames
- **THEN** the clock does not change

### Requirement: Time-up and sudden death
When time is up and neither fighter has lost, the side with the higher score SHALL win. With equal scores play SHALL continue until the scores differ. In training
player 1 SHALL win at time-up whatever the scores.

Evidence: measured - $9760-$97cc (match_end, block and time-up runs)

#### Scenario: Scores differ
- **WHEN** time is up with scores 6 and 4
- **THEN** the side with 6 wins and the other is out

#### Scenario: Tie
- **WHEN** time is up with equal scores and a side then scores
- **THEN** that side wins

#### Scenario: Training
- **WHEN** time is up in training with player 2 ahead on points
- **THEN** player 1 wins

### Requirement: Losing by elimination
A fighter who is marked down by damage or who falls SHALL lose, whatever the score and the time left.

Evidence: measured - idle match, energy 5, 2, 0 then out; a fall is code-read at $10dda

#### Scenario: Ahead on points but out of energy
- **WHEN** the side with the higher score is marked down
- **THEN** the other side wins

### Requirement: End sequences and result
Once a side is marked lost or won its discs SHALL leave play, including any it
throws afterwards. The loser SHALL play its defeat sequence and the winner its
victory sequence. The match SHALL end when both have finished (in training, the first), and then report winner and both scores.

Evidence: measured - idle match (match_idle), sequences end at frames 717 and 905, exit at 906, $6c4a cleared at 925; $9746-$975c, $a55e

#### Scenario: Idle match ends
- **WHEN** the original challenge seed runs with no input
- **THEN** player 1 is out at frame 646, the two sequences finish at 717 and 905 and the match loop is left at 906

### Requirement: Abandoning a match
A player SHALL be able to abandon a running match, which ends it with no winner credited.

Evidence: measured - escape scancode test $97d0-$97e2 (match_end)

#### Scenario: Escape
- **WHEN** the abandon key is pressed during a match
- **THEN** the match ends at once and no result is credited
