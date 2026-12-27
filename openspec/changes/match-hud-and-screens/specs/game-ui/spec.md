# Spec Delta

## Purpose

Define what the player sees besides the court: the in-match display and the screens before, between and after matches, in the original's order and appearance.

## ADDED Requirements

### Requirement: Match display layout
During a match the top of the screen SHALL show each player's name and score at their side, the timer at the centre, each player's life meter below the name and their held discs below the meter, at the original's pixel positions.

Evidence: code-read - $9970-$99d4, $9a1a; manual - INSTRUCT.TXT

#### Scenario: Recorded frame
- **WHEN** a fixture match state is rendered
- **THEN** the display area equals the original's frame pixel for pixel

### Requirement: Display glyphs and names
Names, scores and the timer SHALL be drawn with the original's glyphs: names of eight characters, scores of two digits, the timer as two pairs of digits.

Evidence: code-read - glyph data $c00, routines $151d4, $15214

#### Scenario: Name and score
- **WHEN** a player with a given roster name scores a point
- **THEN** the same name and new score appear as in the reference frame

### Requirement: Life meters and disc icons
Each life meter SHALL show the original's picture for the player's current value, and one icon SHALL appear per disc counted to that player, differing as the original does between held and thrown discs.

Evidence: code-read - meters $99b8/$152b2 with table $1533c; icons $99d4/$150ae

#### Scenario: Measure meter and disc values
- **WHEN** the original is recorded while a player loses all life and discs change hands
- **THEN** the values and display areas are committed as a fixture and this requirement is revised to match it

### Requirement: Bonus indicator
While a player holds a bonus, the game SHALL show its indicator where and as the original does.

Evidence: code-read - $9a36, $150f0, $15158; pictures and meaning unexamined

#### Scenario: Measure the indicator
- **WHEN** the original is recorded picking up each bonus code
- **THEN** the display areas are committed as a fixture and this requirement is revised to match it

### Requirement: Opening sequence
On start the game SHALL show the publisher logo animation (36 frames of 6 VBLs), which nothing shortens, then the title animation (50 frames of 3 to 10 VBLs), looping until Space or fire, then seven credit cards of 211 VBLs each, looping until any key or fire, then the main menu.

Evidence: measured - `screens_opening.ndjson`, `screens_skip.ndjson` (Hatari); LAUNCHER `$2d9e`-`$2e44`, `$9536`. Fire on the second joystick leaving the credits: `screens_two_players.ndjson`.

#### Scenario: Nothing pressed
- **WHEN** the game starts and no control is touched until the title animation
- **THEN** the frames and their durations equal the fixture

#### Scenario: Skipping
- **WHEN** Space and fire are pressed during the logo, and other keys during the title
- **THEN** both go on playing; Space or fire then leaves the title, and any key leaves the credits

### Requirement: Main menu and options
The game SHALL offer ONE PLAYER and TWO PLAYERS, then to one player TRAINING, CHALLENGE, TOURNAMENT and CHAMPIONSHIP, with no options screen. The joystick's left and right move an arrow between buttons, fire chooses, and Escape on the modes leads back to the main menu. (In the original the keyboard moves nothing; see the `input` capability.)

Evidence: measured - `screens_menus.ndjson`, `screens_results.ndjson` (the ranked faces); `$904a`, `$916c`, `$91ea`

#### Scenario: Faces above the modes
- **WHEN** the four modes are shown
- **THEN** the 15 opponents and the player stand above them in rank order

#### Scenario: Walk the buttons
- **WHEN** the arrow is moved past either end, or up or down
- **THEN** the screen does not change

#### Scenario: Leave the modes
- **WHEN** Escape is pressed on the four modes
- **THEN** the credits are shown, and after a key the main menu

### Requirement: Player and opponent selection
Before a match the player SHALL choose one of eight characters and, in CHALLENGE, one of 15 opponents, on the original's grids; a versus screen follows until fire. A character with points SHALL first be offered CONTINUE or RESET.

Evidence: measured - `screens_menus.ndjson`, `screens_opponents.ndjson`, `screens_results.ndjson`, `screens_two_players.ndjson`; `$8dd0`, `$90c6`, `$92b6`. CONTINUE / RESET for two players is code-read (`$903a`).

#### Scenario: Move on the grids
- **WHEN** the joystick moves on a grid
- **THEN** left and right step through the faces and wrap, and up and down change row and stop at the edge

#### Scenario: Two players choose
- **WHEN** two players choose characters
- **THEN** they choose in turn, the second with the second joystick, and cannot take the first's character

#### Scenario: Each character
- **WHEN** each of the eight is chosen
- **THEN** the screens equal the fixture's and player one takes that name

#### Scenario: Each opponent
- **WHEN** each of the 15 is chosen in CHALLENGE
- **THEN** the grid and versus screens equal the fixture's and player two takes that name

### Requirement: End of match screens
When a match ends the game SHALL show the original's screens for that mode and result and continue where it continues; winner's and victory screens wait for fire. There is no drawn result.

Evidence: measured - `screens_*.ndjson`, matches ended by a poked clock; `$11782`. Ends by knockout or fall: code-read.

#### Scenario: Challenge
- **WHEN** a CHALLENGE match is won or lost
- **THEN** the winner's screen and then the modes are shown

#### Scenario: Tournament
- **WHEN** a TOURNAMENT is played
- **THEN** each of the first three wins leads to the next versus screen, and the fourth win or any loss to the winner's screen

#### Scenario: Championship
- **WHEN** a CHAMPIONSHIP is played
- **THEN** a win leads to the next versus screen, a loss to the winner's screen, and the fifteenth win to the victory picture

#### Scenario: Training
- **WHEN** the three training stages end
- **THEN** the modes follow with no screen in between

#### Scenario: Two players
- **WHEN** two players play
- **THEN** they swap sides after each match, the leader is marked ADVANTAGE on the versus screen, and once a player leads by two wins the winner's screen, the credits and the main menu follow

#### Scenario: Level at time-up
- **WHEN** the clock runs out with equal scores
- **THEN** no screen follows and the match goes on until a score differs

### Requirement: Pause and abandon
P SHALL pause and resume, leaving the last frame on screen with nothing over it; no other key or fire resumes. Escape SHALL abandon the match: with one player the modes follow at once, with two the winner's screen names the player ahead in wins.

Evidence: measured - `screens_pause.ndjson`, `screens_two_players.ndjson`; `$9732`-`$9742`, `$97d0`. The first player winning an abandon at level wins is code-read (`$11a10`). The manual's Tab and Break keys are not in this image.

#### Scenario: Pause
- **WHEN** P is pressed during a match, then Tab, Space, Return and fire
- **THEN** the same frame stays until P is pressed again

#### Scenario: Abandon
- **WHEN** Escape is pressed during a one-player match
- **THEN** the modes are shown with no winner's screen
