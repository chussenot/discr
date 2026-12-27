# reference-validation Specification

## Purpose
Defines how the simulation is proven against the original program and which gates, numbers and records a later change must not weaken.

## Requirements

### Requirement: Expected values come from the original
Every expected value in a committed fixture SHALL come from the original 68000 program, run in the headless oracle or in Hatari, and never from the simulation under test. The oracle SHALL stay independent of the simulation.
Evidence: code-read - oracle/README.md, scripts/ai_calls.py, tests/fixtures/*.provenance.md

#### Scenario: A new fixture
- **WHEN** a fixture is added or regenerated
- **THEN** its values are emitted by the oracle or Hatari from the original code

### Requirement: Oracle sampling contract
A trace record for frame N SHALL be memory as it stands on entry to the video interrupt handler, before its first instruction. The oracle SHALL abort on any unstubbed hardware access unless told to be permissive, and then SHALL log each one.
Evidence: code-read - oracle/README.md, oracle/disc-oracle.c

#### Scenario: Unknown hardware access
- **WHEN** the game touches an unstubbed hardware address in a default run
- **THEN** the run stops and reports the address and program counter

### Requirement: Oracle agreement with Hatari
The oracle check SHALL require two identical runs to give identical traces, and byte agreement with Hatari for at least 275 frames idle, 360 on a joystick sweep, 112 on right plus fire and 250 on left then right.
Evidence: code-read - scripts/oracle_check.sh; not run here, it needs Hatari, the disk image and a seed that are not committed

#### Scenario: Agreement shrinks
- **WHEN** a programme agrees for fewer frames than its minimum
- **THEN** the check fails

### Requirement: Trace replay reports the first divergence
The trace checker SHALL seed the simulation from a trace's first frame, drive it with the trace's inputs, compare every field marked compared in the state schema, and report only the first mismatch: frame, field, expected and actual. Without a minimum, a mismatch exits non-zero.
Evidence: measured - the ten gate runs, crates/disc-tools tests

#### Scenario: A perturbed field
- **WHEN** a seeded state differs in player 1's x
- **THEN** that field is reported with both values

#### Scenario: Missing columns
- **WHEN** an old trace lacks a compared column
- **THEN** the run says which rows it cannot compare

### Requirement: Fed values are declared and never counted
Values the trace supplies each tick (both players' joystick bytes, pass and iteration counts, player 2's animation cursor, offset and hit box, per-player reach and throw parameters, disc owner) SHALL be listed in the run's output and SHALL NOT be treated as verified.
Evidence: code-read - trace checker header and feed step

#### Scenario: A fed field
- **WHEN** a value is supplied from the trace
- **THEN** it has no passing comparison row that could count as agreement

### Requirement: Waived mode resynchronises player 2
With waived rows skipped, the checker SHALL overwrite player 2's compared fields from the trace after each tick, so those rows cannot fail. A run without that option SHALL compare them.
Evidence: measured - golden and tile_damage gates in both modes

#### Scenario: Player 2 behaviour claim
- **WHEN** a player 2 behaviour is offered as verified
- **THEN** it is backed by a run that does not skip waived rows

### Requirement: Replay gates and minimum agreement
The core gate SHALL require these matched ticks (skip-waived / full): golden 99/99, tile_damage 214/214, handover 222/21, bonus 150/22; full only: p1_walk 274, farbank 34. It SHALL also require clean formatting, lint with warnings as errors, and all tests.
Evidence: measured - mise.toml core-check; the ten replay counts reproduced with the built checker

#### Scenario: Shorter prefix
- **WHEN** a gate run matches fewer ticks than its minimum
- **THEN** the gate fails

### Requirement: Gates only tighten
A change SHALL NOT lower a minimum-agreement number, drop a gate run or fixture, or newly waive or feed a field to make a gate pass. When a run matches more ticks, its minimum SHALL be raised to the new count.
Evidence: code-read - openspec/config.yaml, mise.toml comments, gate pass message

#### Scenario: Improved agreement
- **WHEN** a change makes a divergent replay match further
- **THEN** the same change raises that gate's number

### Requirement: Per-call opponent records
The opponent AI SHALL be checked call by call: every committed record of state on entry and result on return is replayed and all SHALL match, with at least one record for each of the 18 tables.
Evidence: measured - tests/fixtures/ai_calls.ndjson, 2168 calls

#### Scenario: One record differs
- **WHEN** any replayed record differs in byte, random byte, latch, plan or watched disc
- **THEN** the test fails

### Requirement: Fixture provenance
Each committed trace fixture SHALL have a provenance file stating the seed, input programme, command, and whether it was compared with Hatari. Seeds, disk images, ROMs and RAM dumps SHALL NOT be committed.
Evidence: code-read - tests/fixtures/*.provenance.md, .gitignore

#### Scenario: Oracle-only fixture
- **WHEN** a fixture was not compared with Hatari, as p1_walk and handover were not
- **THEN** its provenance says so
