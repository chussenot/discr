#!/usr/bin/env python3
"""Run the frame captures under the oracle's ST timing (bd discr-1e1.1.2.21).

The capture scripts of the whole-frame gate pass `oracle_timing.LEGACY`; this
runs them with it set to the ST timing, as scripts/st_record.py does for the
traces, and writes `<fixture>_st.ndjson` beside the legacy fixture, with the
local pictures under tmp/<dir>_st.  A legacy fixture is never written.

    python3 scripts/st_capture.py [--check] [--seed S] [--oracle O] [FAMILY...]

FAMILY is one of frames, effects, tiles, exchanged, bodies, players, hud
(all of them when none is named).  `frames` also writes end_frames_st.ndjson,
`effects` overlap_frames_st.ndjson, `tiles` tile_restore_st.ndjson.
"""
import argparse, importlib, os, sys

sys.dont_write_bytecode = True
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import oracle_timing  # noqa: E402  reports/main-loop-pacing.md section 7

# Before any capture script is imported: they bind the name at import.
oracle_timing.LEGACY = oracle_timing.ST

import capture_frames  # noqa: E402
import capture_players  # noqa: E402

# Under this timing the discs move fewer times in a VBL, and the idle match of
# the challenge seed is over at VBL 630, not 926.  Frames past that point are
# taken at the same place in the match instead (seed VBL 7198; player 1 ends at
# VBL 654 legacy, 373 ST; `finished` becomes 2 at 906 legacy, 610 ST):
#   idle_700  46 VBLs after player 1 ends
#   end_850   56 VBLs before `finished` becomes 2
#   end_904    2 VBLs before it
ST_AT = {"idle_700": 419, "end_850": 554, "end_904": 608}
capture_frames.FRAMES = [(n, p, ST_AT.get(n, at))
                         for n, p, at in capture_frames.FRAMES]
# The player frames are taken every 23 VBLs up to here.
# The matches of `idle` and `walk` are over at VBL 632 and 687.
for name, length in (("idle", 624), ("walk", 680)):
    capture_players.PROGRAMMES[name] = (
        length, capture_players.PROGRAMMES[name][1])

FIXTURES = os.path.join(ROOT, "tests", "fixtures")
# family: (script, fixture, directory of the local pictures)
FAMILIES = {
    "frames": ("capture_frames", "frames", "frames"),
    "effects": ("capture_effect_frames", "effect_frames", "effects"),
    "tiles": ("capture_tile_frames", "tile_frames", "tiles"),
    "exchanged": ("capture_exchanged_frames", "exchanged_frames", "exchanged"),
    "bodies": ("capture_body_frames", "body_frames", "bodies"),
    "players": ("capture_players", "players", "players"),
    "hud": ("capture_hud", "hud_frames", "hud"),
}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("families", nargs="*", metavar="FAMILY")
    ap.add_argument("--seed")
    ap.add_argument("--oracle")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    for family in a.families or FAMILIES:
        script, fixture, pictures = FAMILIES[family]
        module = importlib.import_module(script)
        argv = [script, "--out", os.path.join(FIXTURES, fixture + "_st.ndjson"),
                "--dump", os.path.join(ROOT, "tmp", pictures + "_st")]
        if family == "effects":
            argv += ["--overlap-out",
                     os.path.join(FIXTURES, "overlap_frames_st.ndjson")]
        if family == "tiles":
            argv += ["--restore-out",
                     os.path.join(FIXTURES, "tile_restore_st.ndjson")]
        for flag, value in (("--seed", a.seed), ("--oracle", a.oracle)):
            if value:
                argv += [flag, value]
        if a.check:
            argv.append("--check")
        sys.argv = argv
        print("== %s (ST timing)" % family, flush=True)
        try:
            module.main()
        except SystemExit as error:
            print("== %s FAILED: %s" % (family, error), flush=True)


if __name__ == "__main__":
    main()
