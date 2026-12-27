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
On start the game SHALL show the publisher logo animation and then the title animation, with the original's frames, palettes and timing, and SHALL let the player skip them as the original does.

Evidence: measured - LORI.NSQ 36 and 50.NSQ 50 frames decode; order, timing and skip unknown

#### Scenario: Measure the opening
- **WHEN** the original is recorded from boot to the first menu with and without key presses
- **THEN** the frame timings are committed as a fixture and this requirement is revised to match it

### Requirement: Main menu and options
The game SHALL offer the original's one-player and two-player choices and its game types and options on screens that match the original's, operated as the original is: by joystick. (In this executable the keyboard moves nothing; see the `input` capability for the keys the recreation adds.)

Evidence: unknown - flow seen only through navigation notes in scripts/collect.py; manual lists the modes

#### Scenario: Measure the menu
- **WHEN** every menu path is recorded in the original
- **THEN** the screens and transitions are committed as fixtures and this requirement is revised to match them

### Requirement: Player and opponent selection
Before a match the player SHALL choose their character from eight and, where the mode allows, their opponent, on the original's selection screens.

Evidence: manual - INSTRUCT.TXT; HEADS.DAT holds 8 named records

#### Scenario: Measure selection
- **WHEN** the original is recorded choosing each character and each opponent
- **THEN** the screens and resulting player records are committed as fixtures and this requirement is revised to match them

### Requirement: End of match screens
When a match ends the game SHALL show what the original shows for that result, including the victory picture and game over, and then continue where the original continues.

Evidence: unknown - VIC.DAT holds a full screen; trigger and flow not recorded

#### Scenario: Measure each result
- **WHEN** a won, a lost and a drawn match are recorded in the original
- **THEN** the screens that follow are committed as fixtures and this requirement is revised to match them

### Requirement: Pause and abandon
The game SHALL pause and resume, and SHALL return to the title on abandon, with the original's keys and picture.

Evidence: manual - INSTRUCT.TXT keys; code-read - pause call at $9732-$9742

#### Scenario: Measure pause
- **WHEN** the original is recorded pausing and abandoning a match
- **THEN** the screens are committed as a fixture and this requirement is revised to match it
