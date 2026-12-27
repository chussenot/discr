# Spec Delta

## ADDED Requirements

### Requirement: Indestructible tiles
A tile whose hit-point value is the original's indestructible value (7) SHALL NOT lose hit points from an ordinary disc.

Evidence: code-read - $9f98 and $a28a compare the hit-point word with 7

#### Scenario: Ordinary disc on an indestructible tile
- **WHEN** a disc with no bonus strikes a tile holding 7
- **THEN** the disc bounces and the tile keeps 7
