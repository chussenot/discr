# game-modes Specification

## Purpose

The modes the original offers, how a player moves between them, and what decides the
strength of each side. Rules inside one match and screen appearance are elsewhere.

## Requirements

### Requirement: Player count
The game SHALL first offer one player or two players. Two players SHALL go straight to character selection with no game type choice.

Evidence: measured - the buttons and both paths (screens recordings); code-read - $904a-$90ba, $8f8c

#### Scenario: Two players chosen
- **WHEN** "two players" is chosen
- **THEN** each player selects a character and a two-player match follows

### Requirement: Character selection
Each player SHALL choose one of eight characters: MACDO, YEYE, ZAPPY, PILI, MAX, MORLO, ZOOM, GORGO. The second player MUST NOT be able to take the first player's character. A lone player's choice SHALL be kept until they back out of the game type menu.

Evidence: measured - the grid, the second selection passing over MACDO, the choice kept after a match (screens recordings); code-read - $8c6a-$8c76, $8f10-$904a; records at $79be

#### Scenario: Second selection
- **WHEN** player one has taken MAX and player two selects
- **THEN** MAX cannot be selected

#### Scenario: After a one-player game
- **WHEN** a challenge ends
- **THEN** the game type menu appears with the same character, without a new selection

### Requirement: Character rating
Each character SHALL have a rating from 0 to 16383, or a champion's 16400, initially 0, kept while the program runs. Choosing a character whose rating is not 0 SHALL offer CONTINUE (keep it) or RESET (set it to 0).

Evidence: measured - CONTINUE and RESET, CONTINUE highlighted first (screens_results); $11960 writes 16400 (modes); code-read - $9810, $8fda-$8fec, $90c6-$9160, the second player's question

#### Scenario: Returning character
- **WHEN** a character with a non-zero rating is selected and RESET is chosen
- **THEN** its rating is 0

### Requirement: Strength follows rating
A side's starting energy, reach, throw speed and damage SHALL come from its rating: the first of the thresholds 16384, 8192, 4096, 2048, 1024, 512, 256, 0 not above it gives energy 15,12,10,9,8,7,6,5, reach 26,24,22,20,18,16,14,12, speed 3,3,2,2,2,2,1,1 and damage 3,2,2,2,1,1,1,1.

Evidence: measured - $11512, $cd7c, table $11542, both sides at every threshold and at 16400 (modes)

#### Scenario: Newcomer against the strongest
- **WHEN** a character rated 0 meets EAGLE (16384)
- **THEN** the player has energy 5, damage 1 and EAGLE has energy 15, damage 3

### Requirement: One-player game types
A lone player SHALL choose among TRAINING, CHALLENGE, TOURNAMENT and CHAMPIONSHIP, and SHALL be able to go back to the player count choice. There SHALL be no other game type.

Evidence: measured - the four buttons, ESC, the credits screen and the player count after it (screens_menus); code-read - $916c-$91d8, $8cc0-$8cd8

#### Scenario: Backing out
- **WHEN** ESC is pressed on the game type menu
- **THEN** the game returns to the opening pictures and the player count choice, and the character is selected again

### Requirement: Training stages
Training SHALL run three one-minute stages in order: target practice (player holds one disc, no opponent takes part), moving target (an opponent without a disc), dodging (only the opponent holds a disc). The next stage SHALL follow whatever the result of the one before, and the game type menu SHALL return after the third.

Evidence: measured - $116ac, $11782 (modes, modes_training), table $6716 rows 16-18; code-read - who holds a disc, $cccc

#### Scenario: Losing a stage
- **WHEN** the player dies during the dodging or moving target stage
- **THEN** training proceeds to the next stage, or ends after the third

### Requirement: Training targets
In the target practice stage only, target marks SHALL appear on the opposite back wall for the player to hit, and no other bonus SHALL appear in any training stage. Hitting a mark SHALL score a point, even on an indestructible tile, and give no bonus.

Evidence: measured - $9c52, $9f5e (modes, modes_training)

#### Scenario: Second stage
- **WHEN** the moving target stage is played
- **THEN** no target mark or bonus appears

### Requirement: Training protects energy
In training a disc that hits a body SHALL score for the other side but take no energy. The protection SHALL last 5000 video frames of running clock, longer than a stage.

Evidence: measured - $9a52, $1116e, $c9a6, $81dc (modes); SHIELD shown on Hatari in stage 1

#### Scenario: Hit while dodging
- **WHEN** the player is hit during a training stage
- **THEN** the opponent's score rises by one and the player's energy is unchanged

### Requirement: Racket points in training
In the dodging stage each racket return of the opponent's disc SHALL score a point for the player. In the other stages and game types a racket return MUST NOT score.

Evidence: measured - $110d6, every mode, stage and owner (modes); reached in a whole run (modes_training)

#### Scenario: Return while dodging
- **WHEN** the player returns the opponent's disc in the third stage
- **THEN** the player's score rises by one

### Requirement: Challenge
Challenge SHALL show the fifteen opponents and the player ranked by rating, strongest first and the player before an opponent of equal rating, let the player pick any opponent, and play exactly one match. The player's own entry MUST NOT be selectable.

Evidence: measured - the list at 0 and at 128, the highlight starting on EAGLE and passing over the player (screens_opponents, screens_results); code-read - $8cdc-$8f0e, $117d2-$11834

#### Scenario: Picking the strongest
- **WHEN** a player rated 0 selects EAGLE
- **THEN** one match against EAGLE is played, then the game type menu returns

### Requirement: Moving through the menus
A row of buttons SHALL stop at its ends, ignore up and down, and open with its first button highlighted. A grid of faces SHALL wrap left and right, move up and down only between its two rows, and pass over what cannot be chosen.

Evidence: measured - rows, the character grid's left wrap and rows, the opponent grid's right wrap (screens recordings); code-read - $91ea, $8dd0

#### Scenario: Left of the first character
- **WHEN** LEFT is pressed on MACDO
- **THEN** GORGO is highlighted

### Requirement: Escape in the menus
ESC SHALL do nothing in the menus except on the game type menu: there is no other way back.

Evidence: measured - the game type menu and the character grid (screens_menus); code-read - the other menus, $91ea, $8dd0

#### Scenario: No way out of the opponent list
- **WHEN** ESC is pressed on the opponent list
- **THEN** the list stays

### Requirement: Tournament
Tournament SHALL be a knockout of four matches (1/8, 1/4, 1/2 and final) against opponents drawn at random from the fifteen without repeats. A lost match SHALL end it. Winning the final SHALL add 1000 to the rating of a player who is not a champion.

Evidence: measured - $116ac, $11744, $11782 (modes)

#### Scenario: Four wins
- **WHEN** the player wins four matches
- **THEN** the tournament ends and the rating has a further 1000 (at most 16383)

#### Scenario: A loss
- **WHEN** the player loses the second match
- **THEN** no third match is played

### Requirement: Championship
Championship SHALL play the fifteen opponents from weakest to strongest (WEIRD, NUT, LINK, URGO, SPIKE, GLOOM, DOUGH, BRONX, FILO, DOC, ZORG, FURAX, SPOCK, SHARK, EAGLE) until one is lost. Beating all SHALL show the victory picture and make the player a champion (rating 16400), whose rating matches no longer change.

Evidence: measured - $116ac, $11782 (modes); names from the records at $77de

#### Scenario: Beating EAGLE
- **WHEN** the fifteenth match is won
- **THEN** the victory picture is shown and later results leave that rating unchanged

### Requirement: Rating changes
In challenge, tournament and championship a win over a higher rated opponent SHALL add a quarter of the opponent's rating (an eighth if on time). Only in challenge SHALL a loss to a lower rated one remove an eighth of the player's own (a quarter if on time). Otherwise a match changes nothing.

Evidence: measured - $11782, ratings, won and time-up (modes)

#### Scenario: Knockout upset
- **WHEN** a player rated 0 knocks out an opponent rated 1024
- **THEN** the rating becomes 256

#### Scenario: Losing in a championship
- **WHEN** a player rated 1000 loses a championship match to a lower rated opponent
- **THEN** the rating stays 1000

### Requirement: Training raises the rating
After each training stage the points the player scored in it SHALL be added to the rating, at most 16383. A champion's rating therefore drops to 16383 (**ST bug**, kept).

Evidence: measured - $9938 counts in $6d14, $11782 adds it (modes, modes_training)

#### Scenario: Three stages
- **WHEN** a player rated 0 scores one point in each stage
- **THEN** the rating is 3

#### Scenario: A champion trains
- **WHEN** a champion finishes a training stage
- **THEN** the rating is 16383

### Requirement: Opponent decides the difficulty
The opponent's place in the order WEIRD to EAGLE SHALL decide the match set-up defined by the match-flow capability (disc capacities, duration, tiles), the arena picture and the computer behaviour. No separate difficulty setting SHALL exist.

Evidence: measured - $11684, $9e92 (match_setup), list $67a6 and $e3f2 pointers (modes); code-read - no difficulty item in the menus

#### Scenario: Against EAGLE
- **WHEN** EAGLE is the opponent in any game type
- **THEN** the set-up, arena and computer behaviour are EAGLE's, the same in each game type

#### Scenario: Arenas
- **WHEN** WEIRD, NUT, LINK, URGO and SPIKE are met in turn
- **THEN** four different arena pictures are used and the fifth repeats the first

### Requirement: Two-player series
Two players SHALL play matches with one randomly chosen opponent's arena and clock for the whole series, each side as strong as its own character's rating, exchanging sides and joysticks after each, until one leads by two wins. Ratings MUST NOT change.

Evidence: measured - $11716, $11976, $cd7c with $6c96 set (modes); code-read - $9022, $10ed4-$10f10

#### Scenario: One win each
- **WHEN** each player has won one of the first two matches
- **THEN** further matches are played until the difference is two

### Requirement: Abandoned match
Abandoning a match SHALL end the series or game type in progress without applying a result, and return to the menus.

Evidence: measured - $11782, $11976 (modes); $97d0 (match_end)

#### Scenario: ESC in a championship
- **WHEN** ESC is pressed during a championship match
- **THEN** the rating is unchanged and the championship is over
