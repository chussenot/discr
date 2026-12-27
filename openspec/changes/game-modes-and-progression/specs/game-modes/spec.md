# Spec Delta

## Purpose

The modes the original offers, how a player moves between them, and what decides the
strength of each side. Rules inside one match and screen appearance are elsewhere.

## ADDED Requirements

### Requirement: Player count
The game SHALL first offer one player or two players. Two players SHALL go straight to character selection with no game type choice.

Evidence: code-read - $904a-$90ba, $8f8c, $916c; menu strings in OPTIONS.DAT

#### Scenario: Two players chosen
- **WHEN** "two players" is chosen
- **THEN** each player selects a character and a two-player match follows

### Requirement: Character selection
Each player SHALL choose one of eight characters: MACDO, YEYE, ZAPPY, PILI, MAX, MORLO, ZOOM, GORGO. The second player MUST NOT be able to take the first player's character. A lone player's choice SHALL be kept until they back out of the game type menu.

Evidence: code-read - $8c6a-$8c76, $8f10-$904a; records at $79be

#### Scenario: Second selection
- **WHEN** player one has taken MAX and player two selects
- **THEN** MAX cannot be selected

#### Scenario: After a one-player game
- **WHEN** a challenge ends
- **THEN** the game type menu appears with the same character, without a new selection

### Requirement: Character rating
Each character SHALL have a rating from 0 to 16383, initially 0, kept while the program runs. Choosing a character whose rating is not 0 SHALL offer CONTINUE (keep it) or RESET (set it to 0).

Evidence: code-read - $9810, $8fda-$8fec, $90c6-$9160

#### Scenario: Returning character
- **WHEN** a character with a non-zero rating is selected and RESET is chosen
- **THEN** its rating is 0

### Requirement: Strength follows rating
A side's starting energy, reach, throw speed and damage SHALL come from its rating: the first of the thresholds 16384, 8192, 4096, 2048, 1024, 512, 256, 0 not above it gives energy 15,12,10,9,8,7,6,5, reach 26,24,22,20,18,16,14,12, speed 3,3,2,2,2,2,1,1 and damage 3,2,2,2,1,1,1,1.

Evidence: code-read - $11512-$11540, $cd7c-$cdae, table $11542; rows for ratings 16384 and 0 match recorded matches

#### Scenario: Newcomer against the strongest
- **WHEN** a character rated 0 meets EAGLE (16384)
- **THEN** the player has energy 5, damage 1 and EAGLE has energy 15, damage 3

### Requirement: One-player game types
A lone player SHALL choose among TRAINING, CHALLENGE, TOURNAMENT and CHAMPIONSHIP, and SHALL be able to go back to the player count choice. There SHALL be no other game type.

Evidence: code-read - $916c-$91d8, $8cc0-$8cd8; menu strings in OPTIONS.DAT

#### Scenario: Backing out
- **WHEN** ESC is pressed on the game type menu
- **THEN** the game returns to the opening pictures and the player count choice

### Requirement: Training stages
Training SHALL run three one-minute stages in order: target practice (player holds one disc, no opponent takes part), moving target (an opponent without a disc), dodging (only the opponent holds a disc). The next stage SHALL follow whatever the result of the one before, and the game type menu SHALL return after the third.

Evidence: code-read - $116bc, $1179a-$117ce, $cccc, table $6716 rows 16-18

#### Scenario: Losing a stage
- **WHEN** the player dies during the dodging or moving target stage
- **THEN** training proceeds to the next stage, or ends after the third

### Requirement: Training targets
In the target practice stage only, target marks SHALL appear on the opposite back wall for the player to hit, and no other bonus SHALL appear in any training stage.

Evidence: code-read - $9d0c-$9d9a

#### Scenario: Second stage
- **WHEN** the moving target stage is played
- **THEN** no target mark or bonus appears

### Requirement: Challenge
Challenge SHALL show the fifteen opponents and the player ranked by rating, let the player pick any opponent, and play exactly one match. The player's own entry MUST NOT be selectable.

Evidence: code-read - $8cdc-$8f0e, $117d2-$11834

#### Scenario: Picking the strongest
- **WHEN** a player rated 0 selects EAGLE
- **THEN** one match against EAGLE is played, then the game type menu returns

### Requirement: Tournament
Tournament SHALL be a knockout of four matches (1/8, 1/4, 1/2 and final) against opponents drawn at random from the fifteen without repeats. A lost match SHALL end it. Winning the final SHALL add 1000 to the player's rating.

Evidence: code-read - $116f0-$1170a, $11744-$11780, $11838-$118d8

#### Scenario: Four wins
- **WHEN** the player wins four matches
- **THEN** the tournament ends and the rating has a further 1000 (at most 16383)

#### Scenario: A loss
- **WHEN** the player loses the second match
- **THEN** no third match is played

### Requirement: Championship
Championship SHALL play the fifteen opponents from weakest to strongest (WEIRD, NUT, LINK, URGO, SPIKE, GLOOM, DOUGH, BRONX, FILO, DOC, ZORG, FURAX, SPOCK, SHARK, EAGLE) until one is lost. Beating all SHALL show the victory picture and make the player a champion, whose rating no longer changes.

Evidence: code-read - $1170e, $118dc-$11966, $117ec

#### Scenario: Beating EAGLE
- **WHEN** the fifteenth match is won
- **THEN** the victory picture is shown and later results leave that rating unchanged

### Requirement: Rating changes
After a challenge, tournament or championship match: a win over a higher rated opponent SHALL add a quarter of the opponent's rating (an eighth if won on time); a loss to a lower rated one SHALL remove an eighth of the player's own (a quarter if lost on time); otherwise no change.

Evidence: code-read - $117dc-$11830, $1184a-$1189e, $118e4-$11938

#### Scenario: Knockout upset
- **WHEN** a player rated 0 knocks out an opponent rated 1024
- **THEN** the rating becomes 256

#### Scenario: Training gain
- **WHEN** a training stage ends and the original is recorded
- **THEN** the amount added to the rating (word $6d14 at $117b2) is committed as a fixture and this requirement is revised to match it

### Requirement: Opponent decides the difficulty
The opponent's place in the order WEIRD to EAGLE SHALL decide the match set-up defined by the match-flow capability (disc capacities, duration, tiles), the arena picture and the computer behaviour. No separate difficulty setting SHALL exist.

Evidence: code-read - $11684 and table $6716, $9e92 and table $6296, $154dc with list $67a6, $ce7e; menus have no difficulty item

#### Scenario: Against EAGLE
- **WHEN** EAGLE is the opponent in any game type
- **THEN** the set-up, arena and computer behaviour are EAGLE's, the same in each game type

#### Scenario: Arenas
- **WHEN** WEIRD, NUT, LINK, URGO and SPIKE are met in turn
- **THEN** four different arena pictures are used and the fifth repeats the first

### Requirement: Two-player series
Two players SHALL play matches with one randomly chosen opponent's settings for the whole series, exchanging sides and joysticks after each, until one player leads by two wins. Ratings MUST NOT change.

Evidence: code-read - $11716-$11742, $11976-$11a3c, $10ed4-$10f10

#### Scenario: One win each
- **WHEN** each player has won one of the first two matches
- **THEN** further matches are played until the difference is two

### Requirement: Abandoned match
Abandoning a match SHALL end the series or game type in progress without applying a result, and return to the menus.

Evidence: code-read - $97d0-$97e2, $11782-$11792, $11976-$1197a

#### Scenario: ESC in a championship
- **WHEN** ESC is pressed during a championship match
- **THEN** the rating is unchanged and the championship is over
