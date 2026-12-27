# audio Specification

## Purpose

The sounds the original makes, how its samples are turned into sound, when each one
starts, which one wins when two collide, and where there is music.

## Requirements

### Requirement: Sample conversion
Each sample SHALL be read as signed 8-bit values ending at the first zero byte, and each value SHALL produce the levels that the original's table gives the three sound chip voices together.

Evidence: code-read - $83d2-$83fc, table $8410-$8c0f; measured - the 11 unpacked files equal the bytes in match memory, each with one final zero

#### Scenario: Gong
- **WHEN** the gong sample is converted
- **THEN** it has 14650 output steps, each with the table's three voice levels for that byte

### Requirement: Replay rate
Samples SHALL be replayed at 2457600 / 4 / 124 values per second (about 4955).

Evidence: measured - oracle run of seeds/match_challenge.seed, end of sample at $8406 matches the length; timer setup at every start site

#### Scenario: Tile destroyed duration
- **WHEN** the 6467-value destruction sample plays
- **THEN** it lasts 1.31 seconds

### Requirement: One voice with priority
Only one sample SHALL sound at a time. A new sample SHALL replace the current one if its priority is at least as high, and SHALL be dropped otherwise. Priority from high to low: time up; player one's end of round and fall sounds; the opponent's; tile destroyed; all others.

Evidence: code-read - cmpi/move.b on $6c5c at each start site

#### Scenario: Hit during destruction
- **WHEN** a disc hits a tile while the destruction sample plays
- **THEN** the destruction sample continues and the hit is silent

### Requirement: Disc sounds
A throw by either player SHALL start the launch sample, and a shield turning a disc back SHALL start the parry sample.

Evidence: measured - tests/fixtures/sound_starts.ndjson (oracle; $a894, $a972 launch; $11064, $c8b2 parry)

#### Scenario: Deflection
- **WHEN** a player's shield turns a disc back
- **THEN** the parry sample starts

### Requirement: Rebound sound
A disc rebounding off a side wall SHALL start the glass sample. A disc rebounding off the near or far wall SHALL start it unless a tile takes the hit, in which case only the tile's sound is tried. No other surface rings.

Evidence: measured - tests/fixtures/sound_rebounds.ndjson (oracle, $a6c2); code-read - $a4ea has no floor or ceiling bound

#### Scenario: Side wall
- **WHEN** a disc rebounds off a side wall
- **THEN** the glass sample starts

#### Scenario: Back wall with a tile
- **WHEN** a disc reaches the far wall where a tile takes the hit
- **THEN** the tile's sound is tried and the glass sample is not

### Requirement: Tile sounds
A back wall tile taking a hit SHALL start the impact sample, an indestructible one included, and a tile being destroyed SHALL start the destruction sample instead.

Evidence: code-read - $a0a4, $a0de, $a372, $a3d8; measured - starts at $a360 and $a3c6 in an oracle run

#### Scenario: Last hit
- **WHEN** a disc destroys a tile
- **THEN** the destruction sample starts

### Requirement: Player struck and bonus sounds
A disc striking either player, and the mid-court barrier turning a disc back, SHALL start the hit sample. A disc claiming the bonus mark has no sound of its own: it sounds as a tile hit does.

Evidence: measured - tests/fixtures/sound_events.ndjson ($1115e, $c996, $9c1c); code-read - $9b3e holds $9baa and $9c1c, $a002 and $a2f4 go on to the tile's sample

#### Scenario: Opponent struck
- **WHEN** a disc hits the opponent
- **THEN** the hit sample starts

### Requirement: Fall sound
A player losing their footing and falling SHALL start the fall sample: the floor gone, a stumble, the edge in depth, or a knock upward from the back row.

Evidence: code-read - $105c2-$10f92 (player one), $bebe-$c7e0 (opponent)

#### Scenario: Floor vanishes
- **WHEN** the tile under a player is destroyed
- **THEN** the fall sample starts

### Requirement: End of round sounds
The winner SHALL get the victory sample when they are next idle, not on the tick the round ends, and when nothing of higher priority is playing. Player one being knocked out SHALL start the death sample, which outranks the opponent's victory sample, so that victory sample is not heard. The opponent being knocked out SHALL NOT start a sample of its own.

Evidence: measured - tests/fixtures/sound_starts.ndjson (victory dropped in 25 of 26 runs with a knockout); code-read - $f12a-$f1b4, $abd0-$abfe

#### Scenario: Player one dies
- **WHEN** player one is knocked out
- **THEN** the death sample is heard and the opponent's victory sample is not

#### Scenario: Player one wins
- **WHEN** the opponent is knocked out
- **THEN** the victory sample is heard

### Requirement: Time up sound
When the match clock runs out with no one knocked out, the gong SHALL sound once.

Evidence: code-read - $9760-$97a2

#### Scenario: Level score at time up
- **WHEN** time runs out with equal scores and play continues
- **THEN** the gong sounds once only

### Requirement: Music
The opening SHALL play the original's tune, mixed from the disk image's data, starting 1.92 s before the first title frame and looping until the title is left. The logo animation, credits, menus and matches SHALL have no music.

Evidence: measured - tests/fixtures/music_events.ndjson, music_ticks.ndjson (Hatari: every register write of a pass); code-read - LAUNCHER.HA $1766-$27ec

#### Scenario: Title left
- **WHEN** fire or Space leaves the title
- **THEN** the music stops

#### Scenario: Title left waiting
- **WHEN** the title stays through the whole tune
- **THEN** the tune starts again from its first note

#### Scenario: Notes
- **WHEN** the tune plays once
- **THEN** it starts the 360 notes of the recording at their ticks
