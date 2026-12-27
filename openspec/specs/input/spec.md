# input Specification

## Purpose

What a player's controller tells the game and when the game sees it, and how modern
keyboards stand in for the original's joysticks.

## Requirements

### Requirement: Joystick signals
Each player's control SHALL consist of up, down, left, right and fire. A diagonal SHALL be delivered as its two directions together, and opposite directions MUST NOT be delivered together.

Evidence: code-read - $83b2, $83c2 store the joystick report byte unchanged

#### Scenario: Diagonal
- **WHEN** a player holds up and right
- **THEN** the game receives both signals

### Requirement: Joystick assignment
A lone player SHALL use joystick port 1. With two players, player one SHALL use port 1 and player two port 0 in the first match, and they SHALL exchange after every match.

Evidence: code-read - $10ed4-$10f10, $11976-$119dc, $9016

#### Scenario: Second match
- **WHEN** the second match of a two-player series starts
- **THEN** the side controlled first follows the port 0 joystick

### Requirement: Input timing
A change of a controller SHALL be seen by the next game pass and SHALL persist until the next change. Game passes within one screen frame SHALL see the same value unless it changed between them.

Evidence: code-read - $83b2 writes on report; $10eac reads on each pass; measured - oracle run, a report during frame 5 is used by the following passes

#### Scenario: Held direction
- **WHEN** right is held for ten frames with no other change
- **THEN** every pass in those frames receives right

### Requirement: Fire is used up by walking
When a player who has no disc to throw walks or moves in depth with fire present and down not held, the game SHALL use up the fire signal: later readers, including those that require fire to be held, SHALL see it absent.

Evidence: measured - oracle run, fire written $88 then cleared at $f81a; code-read - $f606, $fb90, $fe54, $abb2 side

#### Scenario: Fire pressed while walking without a disc
- **WHEN** player one walks right with no disc and presses fire
- **THEN** fire is present for that pass only, and player one keeps walking

### Requirement: Fire re-arms on any change
After fire has been used up, any change of that controller while the button is down SHALL present fire again, not only a new press.

Evidence: measured - oracle run, adding up with fire held restores the signal; code-read - $83b2

#### Scenario: Turning with fire held
- **WHEN** fire was used up and the player changes direction without releasing the button
- **THEN** fire is present again

### Requirement: Menu control
In menus, a controller report SHALL move the cursor at most one step per direction or button held, one at a time; game types and characters SHALL follow joystick port 1, the second player's selection port 0. Screens after a match SHALL continue on either fire, new or still down, and leave it set for what follows, as the versus screen does for its match.

Evidence: measured - menu_reports, menu_reports_port0, result_fire, versus_fire (Hatari); code-read - $8e12-$8e36, $922c-$928a, $8fde, $9016

#### Scenario: A fire held from a one player result
- **WHEN** joystick 1's fire is still down from the result screen as the game types are read
- **THEN** TRAINING is chosen with no new press

#### Scenario: A fire held from a versus screen
- **WHEN** the fire that leaves a versus screen stays down
- **THEN** the match's first passes read it in that joystick's byte

#### Scenario: Holding a direction
- **WHEN** right is pushed and held on a menu
- **THEN** the cursor moves one step

#### Scenario: A second direction
- **WHEN** down is added on a grid of faces while right is held
- **THEN** the cursor moves down and then right

#### Scenario: A row ignores up and down
- **WHEN** down is added on a row of buttons while right is held
- **THEN** the cursor moves right once more and nothing else happens

### Requirement: Keyboard play
Each player SHALL be able to play from the keyboard with the manual's two key maps, arrows also serving the second map, and simultaneous keys SHALL combine into the same signals a joystick gives. This is an addition: the original moves no player from the keyboard.

Evidence: manual - INSTRUCT.TXT key maps; measured - oracle key script leaves all game state columns unchanged

#### Scenario: Two keys
- **WHEN** a player holds the keys for up and left
- **THEN** the game receives up and left

#### Scenario: Opposite keys
- **WHEN** left and right keys of one player are both held
- **THEN** the game receives neither
