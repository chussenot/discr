# game-ui Specification

## Purpose

Define what the player sees besides the court: the in-match display and the screens before, between and after matches, in the original's order and appearance.

## Requirements

### Requirement: Match display layout
During a match the top of the screen SHALL show, at the original's pixel positions: each player's name and two-digit score on their side, the word TIME and the clock at the centre, each player's life meter below the name and their disc icons below the meter, and each player's bonus picture beside their name. The display SHALL be drawn over everything else in bit plane 2 alone.

Evidence: measured - `hud_frames.ndjson` (oracle; 37 frames, 68 calls); `$123be`, `$9a1a`

#### Scenario: Recorded frame
- **WHEN** a fixture match state is rendered
- **THEN** lines 0-39 equal the original's pixel for pixel

### Requirement: Display glyphs and names
Names, scores and the clock SHALL be drawn with the original's 8x8 glyphs: a name of eight characters with each glyph moved one pixel to the right, a score of two digits, the clock as two pairs of digits. The names SHALL be the player's character's and the opponent's, the second player's character in a two-player game, and `LORI` for the training opponent.

Evidence: measured - `hud_frames.ndjson` (all 24 names, scores, clock carrying); `$15214`, `$151d4`, `$67f2`, `$77de`, `$79be`

#### Scenario: Name and score
- **WHEN** a player with a given roster name scores a point
- **THEN** the same name and new score appear as in the reference frame

### Requirement: Life meters and disc icons
Each life meter SHALL show the original's picture for the player's energy, 0 to 15. One disc icon SHALL appear for each disc a player has, whether it is held or in flight, filling from the outer edge of their side.

Evidence: measured - `hud_frames.ndjson`: energy 5, 2 and 0 in play and 0-15 by call; discs moving from one side to the other; `$6d0a` (in flight) changing without the picture changing. `$99b8`, `$99d4`

#### Scenario: Life lost and discs exchanged
- **WHEN** a player is struck, and a disc passes to the other side
- **THEN** the meter shortens and one icon moves from one row to the other, as in the fixture

#### Scenario: A disc thrown
- **WHEN** a player throws a disc
- **THEN** their icons do not change

### Requirement: Bonus indicator
While a player holds a bonus, the game SHALL show the original's picture of it, a boxed caption, beside their name: POWER DISC, SPEED DISC, SPECIAL DISC, SHIELD or MASTER DISC for codes 1 to 5. Nothing SHALL show what is left of its time or uses.

Evidence: measured - `hud_frames.ndjson`: codes 1 and 2 picked up in play, each code poked on each side; `$9a36`, pictures through `$151c0`

#### Scenario: Holding and losing
- **WHEN** a player picks a bonus up and later loses it
- **THEN** its caption appears beside their name and goes again, as in the fixture

### Requirement: Opening sequence
On start the game SHALL show the publisher logo (36 frames of 6 VBLs), which nothing shortens, then the title (50 frames of 3 to 51 VBLs), looping until Space or joystick 1's fire, then seven credit cards of 211 VBLs, looping until a key or either joystick's fire, new or still down, then the main menu.

Evidence: measured - `screens_opening*.ndjson`, `screens_skip.ndjson`, `joy2_held.ndjson` (Hatari); `$2d9e`-`$2e44`, `$9536`

#### Scenario: Nothing pressed
- **WHEN** the game starts and no control is touched until the title animation
- **THEN** the frames and their durations equal the fixture

#### Scenario: Skipping
- **WHEN** Space and fire are pressed during the logo, and other keys during the title
- **THEN** both go on playing; Space or fire then leaves the title, and any key leaves the credits

#### Scenario: A fire held past the credits
- **WHEN** a joystick's fire is still down as the credits come, from the title or from a two player result
- **THEN** the first card is left; joystick 1's fire also chooses on the next menu, joystick 2's waits for the second player's grid

### Requirement: Black after a result screen
After a result screen the game SHALL stay black, reading no control, for the original's median floppy time: 178 VBLs to the game types from a winner's screen, 300 from the victory picture, 276 to the credits after two players. A control down at the end SHALL be read.

Evidence: measured - `result_pause.ndjson` (Hatari, floppy at its own speed; ranges 175-184, 299-305, 273-282)

#### Scenario: A fire let go in the black
- **WHEN** joystick 1's fire held from a one player result goes up before the black ends
- **THEN** the game types wait for a new press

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

Evidence: measured - `screens_*.ndjson`, matches ended by a poked clock; `$942c`, `$95ac`, `$11782`. Ends by knockout or fall: `results_hatari.ndjson`.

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

### Requirement: Match opening and closing dissolves
A match SHALL come in from black as dots of its court, in eight steps of 4 VBLs while the colours fade in, before anything moves; once it is left the court alone SHALL go dot by dot, in eight steps of 2 VBLs ending black, a step one VBL longer if a sample plays or a key or joystick moves during it.

Evidence: measured - `screens_transitions`, `wipe_hatari`, `wipe_keys_st.ndjson` (Hatari); `$12126`, `$12092`, masks `$ee6`

#### Scenario: Recorded steps
- **WHEN** a challenge match opens and ends
- **THEN** each step's screen equals the recording's and stays as long

### Requirement: Pause and abandon
P SHALL pause and resume, leaving the last frame on screen with nothing over it; no other key or fire resumes, and Escape does nothing while paused. Escape SHALL abandon the match: with one player the modes follow at once, with two the winner's screen names the player ahead in wins.

Evidence: measured - `screens_pause.ndjson`, `screens_pause_escape.ndjson`, `screens_two_players.ndjson`; `$9732`-`$9742`, `$97d0`, `$1208a`. At level wins the second player is shown (ST bug, measured).

#### Scenario: Pause
- **WHEN** P is pressed during a match, then Tab, Space, Return, Escape and fire
- **THEN** the same frame stays until P is pressed again

#### Scenario: Abandon
- **WHEN** Escape is pressed during a one-player match
- **THEN** the modes are shown with no winner's screen
