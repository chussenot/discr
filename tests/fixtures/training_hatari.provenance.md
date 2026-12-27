# training_hatari.ndjson -- provenance

game-modes-and-progression 5.1: the three training stages on Hatari.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/training_hatari.py \
        --workdir <scratch> --out tests/fixtures/training_hatari.ndjson

sha256 `60be2a1265eeb11de736b3d0607e6fdbe374ce82a2d54cd7883cda7e27662f36`.

* Hatari (the repository's `hatari.cfg`, EmuTOS 512k), the disk image
  `scripts/fetch_assets.sh` fetches. Only the values listed in the script are
  logged, by non-stopping breakpoints: no screen, sound or memory image.
* Two boots: `idle` (no input) and `random` (joystick seed 3). Input goes
  through XTEST and is not frame exact, so a new run does not give the same
  bytes.
* Each record is one breakpoint hit. `exit` is `$97ea`, `progress` `$11782`.

What it shows:

* Set-up of each stage: 1:00, energy 5, SHIELD (code 4) with 5000 frames on
  both sides, every far and near cell at 7. Player 1 holds a disc in stages 1
  and 2, the opponent in stage 3; the opponent takes no part in stage 1.
* `idle`: every stage runs to time-up (3283, 3115 and 3122 frames from set-up
  to exit). Stage 1 puts a mark out every 260 frames. In stage 3 the opponent
  serves every 136 frames, hits once for a point and takes no energy. The
  shield's count runs only with the clock.
* `random`: marks claimed or not, points in stage 2, a fall ending each stage,
  `$79c6` (MACDO's rating) rising by each stage's points (0, 0, 2).

Compared with the simulation in `crates/disc-core/tests/training.rs`: set-up,
the mark period, the frames of all three idle stages, the third stage's serves
and the points of each idle stage.

The third stage read 3115 frames in the simulation until `GameState::new_match`
ran its first pass in set-up's own frame: one frame late, every draw's stride
(`$6ab5`) was one off, the opponent stood elsewhere at time-up and its end
sequence was seven frames shorter. With the counter right the
simulation gives 3122 and every serve frame.
