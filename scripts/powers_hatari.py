#!/usr/bin/env python3
"""The second opinion on power_breaker, power_shield and power_reach (bd
discr-1e1.2.4.11): the poked seed of power_runs.py given to Hatari, the
autopilot's joystick script replayed pass by pass, both emulators compared.
See scripts/hatari_replay.py.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/powers_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" --seeds seeds/powers \
        --disk DISK --tos TOS --out tests/fixtures/powers_hatari.ndjson
"""
import json, os, subprocess

import hatari_replay as hr
import power_runs
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7


def game(d):
    """A dump without what follows the video frame and not the pass: the
    fighters' cells, the countdown of a retired slot, a timed power's frames."""
    players = [hr.per_video_frame(p, d["disc"])[0] for p in d["player"]]
    return (players, hr.per_video_frame(d["player"][0], d["disc"])[1],
            [p[:2] for p in d["power"]], d["banks"], d["score"], d["object"], d["rng"])


def main():
    ap = hr.arguments(__doc__)
    ap.add_argument("--seeds", required=True)
    a = ap.parse_args()
    with hr.Replayer(a.work, a.state, a.disk, a.tos) as replayer, open(a.out, "w") as out:
        for name, (_, _, cell, period, first, frames) in power_runs.RUNS.items():
            if a.names and name not in a.names:
                continue
            seed = power_runs.seed_for(a.seed, name, a.seeds)
            script = os.path.join(a.work, name + ".autopilot")
            subprocess.run([a.oracle, *LEGACY, "--seed", seed, "--autopilot", str(cell), str(period),
                            str(first), "--emit-script", script, "--frames", str(frames),
                            "--trace", os.devnull], check=True, capture_output=True)
            fixture = [json.loads(l) for l in open("tests/fixtures/%s.ndjson" % name)]
            rows, passes, hats = hr.both(replayer, a, name, seed, open(script).read(), frames,
                                         out, fixture)
            for mode, hat in hats.items():
                # Every pass at which either side's held powers changed.
                changes, last = [], None
                for k, ((frame, o), h) in enumerate(zip(passes, hat)):
                    w, g = hr.decode(o), hr.decode(h)
                    now = [p[:2] for p in w["power"]], [p[:2] for p in g["power"]]
                    if now != last:
                        changes.append({"pass": k, "frame": frame, "oracle": now[0],
                                        "hatari": now[1]})
                        last = now
                bad = [(k, f) for k, ((f, o), h) in enumerate(zip(passes, hat))
                       if game(hr.decode(o)) != game(hr.decode(h))]
                print("  %s %s: game state equal at %d of %d passes%s; powers %s"
                      % (name, mode, len(hat) - len(bad), len(hat),
                         "; first difference %s" % (bad[0],) if bad else "",
                         [(c["frame"], c["hatari"]) for c in changes]))
                hr.write(out, {"run": name, "mode": mode, "passes": len(hat),
                               "game_differs": len(bad), "differs_at": bad[:8],
                               "powers": changes})


if __name__ == "__main__":
    main()
