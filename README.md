# Disc (Loriciel, 1990, Atari ST), recreated in Rust

A faithful recreation of *Disc*: two players on two tiled floors throwing discs
at each other. The rules, the computer opponent, the pictures, the sounds and
the music follow the original 68000 program, and are checked against it: every
claim is tied to an address and a measurement, and expected values come from
the original, never from the recreation. Where the original has a bug the game
plays by, the recreation keeps it.

`reports/status-2026-12-27.md` says where the project stands.

## Run the game

You need [mise](https://mise.jdx.dev/) (it installs the pinned tools), and on
Linux the development libraries of OpenGL, X11, Xi and ALSA
(`libgl1-mesa-dev libx11-dev libxi-dev libasound2-dev` on Debian and Ubuntu).

    mise install
    mise run app          # cargo run --release -p disc-app

**The game data.** The recreation has no art or sound of its own: it reads the
original's, at startup, from `DSC`, the disk image of a hard-disk adaptation of
the game (`assets/disch/README.TXT`). A copy is tracked at `assets/disch/DSC` (the owner's decision; `mise run
strip-originals` lists the original's files and, with `-- --apply`, stops
tracking them); `DISCR_DSC=<path>` names your own. A floppy
`.st` image is not read by the game. If the file is missing or does not parse,
the game prints the path it tried and exits.

The picture is the ST's 320x200, enlarged by a whole factor. The game's name
and the keys are written below it where the window has room.

    cargo run -p disc-app -- --dump-frame <file.ppm> [ticks]     # one frame
    cargo run -p disc-app -- --dump-music <file.wav> [seconds]   # the opening music

### Keys

The original is played with joysticks and its keyboard moves nobody. Keyboard
play is an addition, using the two key maps of the manual
(`assets/disch/INSTRUCT.TXT`): each key is what a joystick would report, keys
combine, and opposite directions cancel.

| | up-left, up, up-right | left, right | down-left, down, down-right | fire |
|---|---|---|---|---|
| map one | `Q` `W` `E` | `A` `D` | `Z` `X` `C` | `S` |
| map two | `I` `O` `P` | `K` `;` | `,` `.` `/` | `Enter` |

The arrows and the numeric keypad's `8` `4` `6` `2` also serve map two. A lone
player has map two, and Space fires too. Two players: player one has map one,
player two map two, for the menus' second selection too; after each match the
two change sides and keep their keys.

| key | does |
|---|---|
| `Tab` | pause (the original uses `P`, which map two needs) |
| `Esc` | abandon a match (nothing while paused); in the menus, leave the game types |
| `R` | restart the match (an addition) |

In the menus the keys are a joystick: a held key moves one place, and pressing
or releasing another key moves again. On the versus and result screens, press
fire. Keys are named as on a US keyboard: Windows and the web take them by
position, X11 and Wayland by the layout's symbol.

## What works

* The whole flow: the logo, the title with the original music, the credit
  cards, the menus and character and opponent selection, the versus screen, the
  match with its status display, the transitions, the result and victory
  screens, and back.
* The modes: training (three stages), challenge, tournament (four matches),
  championship (fifteen), and two players as a series won by two clear matches.
* Matches: both players' moves, disc flight, tiles and collapses, the computer
  opponent and its random generator, bonuses, held powers and the mid-court
  barrier, score, clock, pause and abandon.
* The original's sound effects.
* One or two players on the keyboard.

The project owner played it on their own machine on 2026-12-27, won one match
and lost one, and found picture, sounds, keys and pace right. That was before
the title music was added.

## What does not, or is not verified

* No gamepad support, by the owner's decision.
* The original slows down when a frame's work does not fit in it. The game plays
  one pass per frame and does not reproduce that.
* The black the original shows while loading from the floppy is not reproduced.
* Points are not saved between runs.
* Nobody has compared the music or the sound effects with the original by ear.
* Most recordings the game is checked against come from the oracle (below), not
  from Hatari; in particular none made under the real ST timing has been
  compared with Hatari.

`KNOWN_ISSUES.md` has the full list, with sizes.

## How it is proven

Three things do the checking.

* **The oracle** (`oracle/`, `disc-oracle`): the original code running headless
  on a 68000 emulator (Musashi), from a memory image taken in Hatari.
  `oracle/README.md`.
* **Hatari**: a full Atari ST emulator, the second opinion on the oracle and
  the only source for the screens that read the floppy.
* **Recordings** of both, committed in `tests/fixtures/`, each with a
  `*.provenance.md` giving the command, the seed and what it was compared with.

| command | runs | needs |
|---|---|---|
| `mise run core-check` | `cargo fmt --check`, clippy with warnings as errors, `cargo test`, and 154 `tracecheck` runs over 133 recordings | Rust only: no system libraries, emulator, seed or disk image |
| `mise run app-check` | clippy and tests of `disc-app`, among them whole-frame and screen comparisons | the system libraries; some checks report `SKIPPED` without local seeds or captures |
| `mise run oracle-check` | the oracle against itself (determinism) and against Hatari | a C compiler, `make`, OpenSSL headers, Python 3, Hatari, a TOS ROM, the floppy image and local seeds; it cannot run from a clean clone |

On 2026-12-27 `cargo test` ran 241 tests and `cargo test -p disc-app` 154.

`tracecheck` replays a recording through `disc-core` and compares it field by
field (`docs/state-schema.md`). Each run has a measured floor of agreeing ticks
(`--min-agree`, in `mise.toml`): a number may grow, never shrink. Seven runs
stop before their recording's end; `KNOWN_ISSUES.md` says why for each.

**Two timings.** The oracle first counted the emulator's CPU cycles, not the
ST's, so it dropped video frames in other places than a real machine. The
recordings made then keep that schedule (`--timing legacy`) so that they stay
reproducible: their rules are the original's. Recordings named `*_st` use the
corrected timing (`--timing st`, the default), which follows Hatari's schedule
on the runs compared. Both sets are checked. See
`reports/main-loop-pacing.md` §7.

### Emulator inputs

The oracle and Hatari work from the game's floppy image and a TOS ROM:

    ./scripts/fetch_assets.sh

It puts them under `tmp/` (gitignored): the floppy image
`Disc (1990)(Loriciel)[cr Exo-7].st` from its abandonware page, and EmuTOS 1.4
(GPL; <https://github.com/emutos/emutos>). If the download of the game fails,
the script says how to finish by hand. `scripts/collect.py` looks under `tmp/`
first, then at the repository root, where older copies are tracked.

## Where things are

| path | what |
|---|---|
| `crates/disc-core` | the rules; no dependencies, integer arithmetic only |
| `crates/disc-assets` | the disk image: directory, depacking, program segments, music data |
| `crates/disc-app` | the game: window, pictures, sound, menus, keyboard |
| `crates/disc-tools` | `tracecheck` and `dscfs` |
| `oracle/`, `scripts/`, `scenarios/` | the oracle and the capture tools |
| `tests/fixtures/` | the recordings and their provenance |
| `openspec/specs/` | the requirements, one directory per capability |
| `openspec/changes/` | changes; `archive/` holds the finished ones with their design notes |
| `docs/disc-notes.md` | the evidence about the original, by address |
| `docs/state-schema.md` | the field-by-field contract between `disc-core` and a recording |
| `docs/loriciel-formats.md` | the file formats |
| `reports/` | dated accounts; `status-2026-12-27.md` is the current one |
| `KNOWN_ISSUES.md` | what is open |
| `.beads/` | the issue tracker (`bd ready`, `bd show <id>`) |

`disc-app` is outside the workspace's `default-members`, so its system
libraries never break `core-check`.

## Versioning

The Rust workspace is a cocogitto monorepo: `disc-core`, `disc-tools` and
`disc-app` carry their own tags (`cog.toml`).

    mise run check-commits    # lint commit messages
    mise run changelog        # preview, writes nothing

## Working here as an agent

Read `CLAUDE.md` and `AGENTS.md`: the coordination protocol (pact) and the
issue tracker (bd). Implement from a citation in `docs/disc-notes.md` or a
measurement, never from memory; if a note and the code disagree, the note wins
until someone measures again.
