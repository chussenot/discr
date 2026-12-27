#!/usr/bin/env python3
"""Record player 1 claiming and using the tile breaker, shield and long reach
(bd discr-1e1.2.4.13).

As scripts/power_runs.py, but with player 1's joystick from a fixed programme:
``frame:byte`` events, written as an oracle script.  The programmes were found
by running random ones until player 1's disc claimed the bonus and the power
then did something (the claim at $9fc6; the use at $a04c, $1117c or $11334).
The generator $6c5d is changed so that a roll gives the wanted power.  The
tile breaker's run also gives every cell of the far wall 7 hit points, the
indestructible value, which this opponent's wall has none of.

    python3 scripts/player_power_runs.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --seeds seeds/powers --out tests/fixtures
"""
import argparse, hashlib, json, os, shutil, subprocess

from power_runs import DROP
from oracle_timing import LEGACY, ST  # reports/main-loop-pacing.md section 7

BREAKER = {0x7596 + 8 * c + 2: 7 for c in range(1, 9)}

# name: ($6c5d, {address: word}, frames, programme)
RUNS = {
    "power_p1_breaker": (177, BREAKER, 560,
        "1:81 5:88 15:08 24:04 34:80 45:80 50:00 52:82 59:80 62:08 71:00 81:08 91:00 99:08 107:82 "
        "111:88 122:82 131:88 138:00 146:80 150:88 162:80 166:00 176:81 178:04 186:81 197:88 "
        "200:80 209:80 217:80 223:04 233:84 246:82 248:04 250:82 255:80 266:84 268:82 277:82 "
        "289:82 299:08 311:82 317:04 320:84 322:80 332:82 336:80 347:84 349:88 351:04 353:08 "
        "357:00 368:81 371:80 382:84 390:82 402:04 407:08 420:80 427:84 436:81 446:88 451:81 "
        "463:81 470:00 476:80 480:08 486:88 491:81 497:80 510:82 514:80 526:82 531:82 533:80 "
        "542:88 554:82 558:04"),
    "power_p1_shield": (90, {}, 430,
        "1:81 14:84 32:82 71:00 101:80 133:00 165:02 179:08 181:88 193:88 206:80 244:84 263:80 "
        "270:02 286:04 313:04 330:01 388:02 397:00 405:88 413:00 424:02"),
    "power_p1_reach": (125, {}, 450,
        "1:88 14:82 27:80 30:80 33:88 46:82 51:82 55:80 66:84 69:08 75:80 84:00 87:00 89:04 95:00 "
        "97:84 106:80 117:80 124:80 137:00 141:80 150:80 157:81 163:80 175:80 181:80 188:88 "
        "197:80 210:84 213:88 223:84 228:08 234:00 243:04 256:82 262:04 273:80 278:00 289:82 "
        "296:08 307:84 309:88 313:80 315:84 328:80 333:88 345:84 357:82 365:88 373:08 376:80 "
        "384:81 391:08 400:88 410:80 420:00 422:84 430:88 440:84 445:04"),
}


# Under ST timing those programmes claim nothing and the rolls differ: values
# and programmes found again by random search (bd discr-1e1.1.2.19).
ST_RUNS = {
    "power_p1_breaker": (157, BREAKER, 560,
        "1:01 18:04 40:04 48:85 63:00 82:08 97:08 110:08 130:04 142:85 152:84 171:08 185:0a "
        "200:80 206:08 217:04 232:00 255:88 284:00 308:82 329:80 348:01 369:01 379:08 410:00 "
        "418:02 443:82 453:04 477:01 489:89 496:82 511:00 523:85 553:04"),
    "power_p1_shield": (4, {}, 450,
        "1:84 27:04 53:88 73:89 95:82 115:82 141:81 145:81 162:08 169:88 194:82 217:82 238:02 "
        "247:81 254:02 285:80 299:08 307:00 328:85 349:81 381:02 403:04 408:81 429:88 442:02"),
    "power_p1_reach": (96, {}, 450,
        "1:08 28:89 50:84 79:82 101:09 120:89 140:05 144:82 174:04 194:88 213:80 229:08 "
        "251:82 258:0a 272:04 300:02 321:85 327:08 348:02 364:00 391:80 398:88 430:00 435:02 "
        "440:08"),
}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for a in ("--seed", "--oracle", "--seeds", "--out"):
        ap.add_argument(a, required=True)
    args = ap.parse_args()
    meta = json.load(open(args.seed + ".json"))
    os.makedirs(args.seeds, exist_ok=True)
    for name, (rng, patches, frames, programme) in (ST_RUNS if LEGACY == ST else RUNS).items():
        ram = bytearray(open(args.seed, "rb").read())
        ram[0x6C5D] = rng
        for addr, word in patches.items():
            ram[addr : addr + 2] = word.to_bytes(2, "big")
        seed = os.path.abspath(os.path.join(args.seeds, name + ".seed"))
        open(seed, "wb").write(ram)
        sha = hashlib.sha256(ram).hexdigest()
        json.dump(dict(meta, sha256=sha, ram=name + ".seed"), open(seed + ".json", "w"))
        script = os.path.join(args.seeds, name + ".script")
        with open(script, "w") as f:
            for event in programme.split():
                frame, joy = event.split(":")
                f.write("j %s %s 00\n" % (frame, joy))
        out = os.path.join(args.out, name + ".ndjson")
        subprocess.run([args.oracle, *LEGACY, "--seed", seed, "--script", script, "--frames",
                        str(frames), "--trace", out], check=True, capture_output=True)
        rows = []
        for line in open(out):
            d = json.loads(line)
            for k in DROP:
                d.pop(k, None)
            for disc in d["disc"]:
                disc.pop("sx", None)
                disc.pop("sy", None)
            rows.append(json.dumps(d, separators=(",", ":")) + "\n")
        with open(out, "w") as f:
            f.write("".join(rows))
        # The opponent's plan at row 0, which no patch touches.
        shutil.copy(os.path.join(args.out, "rally.ai.json"),
                    os.path.join(args.out, name + ".ai.json"))
        print("%s: %d rows, sha256 %s, seed %s" % (
            name, len(rows), hashlib.sha256(open(out, "rb").read()).hexdigest(), sha))


if __name__ == "__main__":
    main()
