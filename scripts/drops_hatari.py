#!/usr/bin/env python3
"""The second opinion on the drop_*.ndjson and hit_*.ndjson recordings (bd
discr-1e1.2.2.11): every run of depth_probes.py and the four hit_* runs of
edge_probes.py, from the same poked copy of the kept seed, on the oracle and on
Hatari, pass by pass.  See scripts/hatari_replay.py.  Hatari is
given the poked RAM itself, so the holes, the positions and the computer
opponent switched off are the oracle's.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/drops_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" --seeds seeds/drops_hatari \
        --disk DISK --tos TOS --out tests/fixtures/drops_hatari.ndjson
"""
import hashlib, json, os

import depth_probes
import edge_probes
import hatari_replay as hr


def main():
    ap = hr.arguments(__doc__)
    ap.add_argument("--seeds", required=True, help="where the poked seeds are written")
    a = ap.parse_args()
    os.makedirs(a.seeds, exist_ok=True)
    base = open(a.seed, "rb").read()
    meta = json.load(open(a.seed + ".json"))
    with hr.Replayer(a.work, a.state, a.disk, a.tos) as replayer, open(a.out, "w") as out:
        runs = [(n, depth_probes, r) for n, r in depth_probes.RUNS.items()]
        runs += [(n, edge_probes, r) for n, r in edge_probes.RUNS.items() if n.startswith("hit_")]
        for name, probes, run in runs:
            if a.names and name not in a.names:
                continue
            ram = bytearray(base)
            for addr, hexa in probes.pokes(run):
                data = bytes.fromhex(hexa)
                ram[addr : addr + len(data)] = data
            seed = os.path.abspath(os.path.join(a.seeds, name + ".seed"))
            with open(seed, "wb") as f:
                f.write(ram)
            meta.update(sha256=hashlib.sha256(ram).hexdigest(), ram=os.path.basename(seed))
            with open(seed + ".json", "w") as f:
                json.dump(meta, f)
            script = "".join("j %d %02x %02x\n" % e for e in run["script"])
            fixture = [json.loads(l) for l in open("tests/fixtures/%s.ndjson" % name)]
            rows, passes, hats = hr.both(replayer, a, name, seed, script, run["frames"], out,
                                         fixture, modes=("natural", "synced"))
            for mode, hat in hats.items():
                # The fighters, the discs, the floor and whether the match is over.
                bad, framed = [], 0
                for k, ((frame, o), h) in enumerate(zip(passes, hat)):
                    w, g = hr.decode(o), hr.decode(h)
                    wp, gp = ([hr.per_video_frame(p, d["disc"]) for p in d["player"]]
                              for d in (w, g))
                    if (wp, w["banks"], w["finished"]) != (gp, g["banks"], g["finished"]):
                        bad.append((k, frame))
                    elif w["player"] != g["player"]:
                        framed += 1
                states = [[], []]
                for h in hat:
                    for i, p in enumerate(hr.decode(h)["player"]):
                        if not states[i] or states[i][-1] != p["state"]:
                            states[i].append(p["state"])
                print("  %s %s: fighters, discs and floor equal at %d of %d passes (%d cell apart)%s; "
                      "Hatari states %s" % (name, mode, len(hat) - len(bad), len(hat), framed,
                                            "; first difference %s" % (bad[0],) if bad else "",
                                            states))
                hr.write(out, {"run": name, "mode": mode, "differ": len(bad),
                               "differ_at": bad[:8], "cell_apart": framed,
                               "passes": len(hat), "states": states})


if __name__ == "__main__":
    main()
