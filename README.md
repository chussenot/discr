# Disc (Loriciel, 1990, Atari ST) — reverse engineering

Recovering the game rules of *Disc* from the original 68000 code, with every
claim tied to an address and a measurement. Three things live here:

| | |
|---|---|
| `oracle/` | `disc-oracle` — the game code running headless under Musashi, differentially validated against Hatari. `oracle/README.md`. |
| `crates/disc-core` | The rules, re-implemented in Rust from `docs/disc-notes.md`. No dependencies, integer arithmetic only. |
| `crates/disc-tools` | `tracecheck` — replays an ST trace against `disc-core` and reports the first divergence. |

Read `reports/` before the code: `exploration-report.md` (what the game does),
`oracle-report.md` (how far the oracle is trusted), `core-report.md` (how far
`disc-core` reproduces the ST, and what is waived). `docs/state-schema.md` is
the field-by-field contract between `disc-core` and a trace, and
`KNOWN_ISSUES.md` is the standing list of things that bite.

## Status (2026-12-27)

### How it is checked

    mise run core-check      # fmt + clippy -D warnings + tests + 79 tracecheck runs over 65 recordings
    mise run app-check       # clippy + tests of disc-app, the front end
    mise run oracle-check    # disc-oracle vs Hatari, differential (needs Hatari and the seeds)

`core-check` compares `disc-core` with recordings of the original, field by
field (`docs/state-schema.md`). Each run gates a measured number of agreeing
ticks (`--min-agree`, the `*_MIN_AGREE` values in `mise.toml`): a number may
grow, never shrink. Most runs reproduce their whole recording, among them a
whole idle match with the opponent and the random generator computed (928
ticks, `match_idle.ndjson`). Four stop early, at a known place:

| run | ticks | why it stops |
|---|---|---|
| `match_idle`, own pacing | 282 | the original's loop runs out of CPU time; no cost model |
| `handover` | 269 | a bonus tile is placed; a fed replay cannot roll it |
| `farbank` | 281 | the same |
| `bonus_code1`, computed | 100 | player 2's held-power frame count at row 101; its seed is lost |

Most recordings come from `disc-oracle`, the original code run headless, not
from Hatari. Which ones were also compared with Hatari is stated in each
`tests/fixtures/*.provenance.md`.

A replay still feeds a few values that nothing computes: the joystick bytes, the
recorded loop timing, `player+$12`, `+$6e`, `+$70` and the disc's owner byte
(`tracecheck` prints the list).

### What is implemented

* **Simulation** (`disc-core`, integer only): match setup, both players' move
  sets (walking, depth moves, throws, catches, shields, jumps, stumbles, falls),
  disc flight, tiles and collapses, the computer opponent, the random generator,
  bonuses, held powers and the mid-court barrier, score, clock, pause, abandon,
  the end of a match, and the progression of the game types (training,
  challenge, tournament, championship, two players).
* **Assets** (`disc-assets`): the disk directory, Ice! depacking and the program
  segments, checked by hash (`crates/disc-assets/tests`).
* **Front end** (`disc-app`): the court, tiles, fighters, discs, wall marks,
  bonus icons, barrier and status display drawn from the game's own data.
  Every recorded match frame of the original equals the recreation's over all
  320x200 pixels (`crates/disc-app/src/compose/gate.rs`, oracle recordings);
  the pause and result text and the lines under the picture are this front
  end's own; the
  original's samples, started where the simulation reports a sound; the opening
  (logo, then title) decoded from the disk image's animations, silent.

### What is not

* The original's credit cards, menu, selection and result screens (the menus
  are text), and the opening music (measured, not played; an owner decision). See
  `openspec/changes/match-hud-and-screens` and `original-audio`.
* Nobody has looked at the running window or listened to it (the build machine
  has no display or sound device; `discr-1e1.3.1.7`).
* Frame-exact slowdown under load, and gamepads.

`KNOWN_ISSUES.md` lists what is open. `reports/` holds the older accounts
(`exploration-report.md`, `oracle-report.md`, `core-report.md`,
`part10-report.md`) and `reports/plan-2026-12.md` the current plan.

## What you need installed

The emulator inputs are gitignored and never committed. Fetch both into the
(equally gitignored) `tmp/` directory with:

    ./scripts/fetch_assets.sh

which downloads:

* `tmp/Disc (1990)(Loriciel)[cr Exo-7].st` — the game disk image, from its
  abandonware page (https://www.myabandonware.com/game/disc-vp). If the
  scrape breaks, the script says how to finish by hand (`DISC_URL=<direct
  link>`, or drop the zip into `tmp/` and re-run).
* `tmp/emutos-512k-1.4/etos512us.img` — the TOS ROM: EmuTOS 1.4 (GPL;
  source at https://github.com/emutos/emutos), from its [SourceForge
  releases](https://sourceforge.net/projects/emutos/files/emutos/1.4/),
  where the source package and the other binary packages also live.

`scripts/collect.py` looks for both under `tmp/` first, then at the repo
root (their old home). It needs `curl` (or `wget`) and `unzip`.

## Versioning

The Rust workspace is a **cocogitto monorepo**: `crates/disc-core`,
`crates/disc-tools` and `crates/disc-app` each carry their own tag and
changelog, and `cog bump --auto` moves only the packages whose files changed.

    mise run check-commits    # lint commit messages
    mise run changelog        # preview, writes nothing
    cog bump --auto           # per-package + global tags (yours to run)

Only `disc-core` is `public_api = true`: it is the library the other two build
against, so its breaking changes drive the global major. `disc-tools` and
`disc-app` are binaries whose interface is a command line and a window, so
their breakage is theirs alone.

Everything outside `crates/` — `oracle/`, `scripts/`, `docs/`, `reports/` — is
reverse-engineering apparatus rather than a published artifact, and rides the
global tag.

Two commit types are registered beyond the conventional set, because this
project does both often enough to want them in a changelog: **`measure`** (a
number established by experiment) and **`retract`** (an earlier claim withdrawn
on new evidence).

The repository's first three commits predate the convention, so the lint runs
from `$CONVENTIONAL_SINCE` in `mise.toml` rather than ignoring a rule.

**`mise run core-check` needs a Rust toolchain and nothing else.** No system
libraries, no network, no emulator, no disk image — it runs from a clean clone
because `tests/fixtures/golden.ndjson` is committed (with `git add -f`; the
`*.ndjson` rule in `.gitignore` would otherwise catch it). `mise.toml` pins the
toolchain; `mise install` is enough.

`mise run oracle-check` needs more, and cannot run from a clean clone at all:

* a C compiler, `make`, and **OpenSSL headers** — `oracle/Makefile` links
  `-lcrypto` for the per-frame state hash (`apt install libssl-dev`, or
  `openssl` from your package manager);
* Python 3 and **Hatari** with a TOS ROM, to record or refresh the reference;
* `seeds/` and the disk image, which are **gitignored and never committed** —
  the whole directory is, so it is absent from a fresh clone. That is
  deliberate: the fixtures are committed precisely because their inputs are
  not. (`scripts/regen_golden.sh` and `tests/fixtures/golden.provenance.md`
  both point at a `seeds/MANIFEST.md` that is gitignored along with everything
  else under `seeds/`, so a fresh clone cannot read it.)

`crates/disc-app` (the playable macroquad front end) is deliberately **outside
the workspace `default-members`** so its system dependencies — `libGL`,
`libX11`, `libasound` — can never break `mise run core-check`. Build it explicitly:

    cargo run -p disc-app

It needs no seed, RAM capture or emulator: every original graphic and sound it
uses is read at startup from the tracked disk image, `assets/disch/DSC`, through
`crates/disc-assets`. `DISCR_DSC=<path>` names another copy. If the image is
missing or does not parse, the game prints the path it tried and exits. The
picture is the ST's 320x200 with its backdrop and palette, enlarged by a whole
factor.

A match is the simulation's from setup to result, and what follows it is the
original's progression. The menus offer the original's choices as text: one
player, one of eight characters, then training (three stages), a challenge
against any of the fifteen opponents, a tournament of four or the championship
of fifteen. The clock and scores are the original's status display; the result
is plain text.
`disc-app --dump-frame <file.ppm> [ticks]` writes one frame to a file without
opening a window.
`mise run app-check` lints and tests it.

### Controls

The original is played with joysticks; its keyboard moves nobody. Playing from
the keyboard is this front end's addition, with the two key maps of the manual
(`assets/disch/INSTRUCT.TXT`). Each gives the game what a joystick would: a
corner key is two directions, keys combine, and opposite directions cancel.

| | up-left, up, up-right | left, right | down-left, down, down-right | fire |
|---|---|---|---|---|
| map one | `Q` `W` `E` | `A` `D` | `Z` `X` `C` | `S` |
| map two | `I` `O` `P` | `K` `;` | `,` `.` `/` | `Enter` |

The arrows and the numeric keypad's `8` `4` `6` `2` also serve map two. A lone
player has map two, and the space bar fires too. Keys are named as on a US
keyboard: Windows and the web take them by position, X11 and Wayland by the
layout's symbol, so an AZERTY keyboard under Linux has them where its letters
are. There is no gamepad support yet.

`Tab` pauses (the manual's key; the original executable's `P` is a direction
here), `Esc` abandons a game (in the menus it leaves the game types only, as in
the original), `R` starts the game again.

In the menus the keys are a joystick, as the original's are: a held key moves
one place, and pressing or releasing any other key moves again in every
direction still held. A corner key moves up or down and then left or right. A
lone player may use either map (or the space bar).

Two players: choose TWO PLAYERS, then a character each. Player one has map one,
player two map two (arrows included), for the second selection too. After each
match the two change sides and keep their keys, as the original exchanges its
joysticks; the series goes on until one leads by two matches, and the last
result names its winner. The line under the picture says whose keys are whose.

## Working here

`AGENTS.md` is the coordination protocol (pact) and the issue tracker (bd)
contract. `docs/disc-notes.md` is the evidence base: implement from a citation
in it, never from memory, and if a note and the code disagree the note wins
until someone re-measures.
