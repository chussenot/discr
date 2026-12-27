#!/usr/bin/env python3
"""Record the original's in-match status display for disc-app's renderer.

The display is drawn by seven routines, and lies in bit plane 2 of lines 0-39:

  $123be  the labels and the meters' frames, at a round's start
  $9a1a   the two names, at a round's start
  $9970   the scores        \\
  $99b8   the life meters    |  once a pass of the main loop,
  $998c   the timer          |  $96ec-$96fc, the last drawing before the
  $99d4   the disc icons     |  buffers are swapped at $9700
  $9a36   the bonus pictures /

It writes two kinds of record to tests/fixtures/hud_frames.ndjson:

  frame   the values the display is drawn from and the SHA-256 of the colour
          indices of lines 0-39 of the finished picture ($9700), in states the
          oracle plays out from the seed or from a poked copy of it
  call    one of the routines alone (--call), over lines 0-39 filled with
          colour 15, with the values it read: the SHA-256 of the result

The clock is read at $998c, where it is drawn (the VBL handler counts it down
and may do so before $9700). No pixel is written.

    python3 scripts/capture_hud.py            # regenerate the fixture
    python3 scripts/capture_hud.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import oracle_palette as op
from capture_players import PROGRAMMES
from capture_tile_frames import poked
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

LINES = 40
AREA = 160 * LINES
BUFFERS = (0x70600, 0x78300)
TIMER_PC = 0x998C
SOURCES = (0x6D00, 0x6E00)
CLOCK = (0x6C7C, 0x6C80)
NAME_PTR = (0x6D18, 0x6D96)
# word per player: (player 1, player 2)
WORDS = {"score": (0x6D12, 0x6D92), "energy": (0x6D16, 0x6D94),
         "discs_out": (0x6D0A, 0x6D8A), "discs": (0x6D0C, 0x6D8C),
         "bonus": (0x6D1C, 0x6D9A)}
# The roster's 32-byte records, opponent 15 first, the characters' and the
# training opponent's; each opens with the name.
ROSTER, CHARACTERS, TRAINING = 0x77DE, 0x79BE, 0x67F2


def held(code_at, code):
    """A held power that does not run out: code, 0x1388 frames, 5 uses."""
    return [(code_at, "%04x13880005" % code)]


# Poked states: name -> (pokes, frames at which to take a record).
POKED = {
    # Each bonus code, on each side.
    **{"bonus_%d_%d" % (a, b): (held(0x6D1C, a) + held(0x6D9A, b), [20])
       for a, b in ((1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (0, 1), (0, 2),
                    (0, 3), (0, 4), (0, 5), (4, 4), (1, 5))},
    # Scores about to carry: the points of the idle programme's first hits.
    "scores": ([(0x6D12, "0407"), (0x6D92, "0009")], [20, 180, 260]),
    # A minute about to roll over (01:00 -> 00:59).
    "minute": ([(0x6C7C, "00010000")], [20, 80]),
}
# Frames kept of the programmes: the first of each new state, up to this many.
KEPT = 14
# Frames at which the clock has just rolled a digit (tens of seconds).
ROLLS = 2


def word(mem, lo, at):
    return int.from_bytes(mem[at - lo:at - lo + 2], "big")


def play(oracle, seed, name, frames, script, tmp):
    """Yield (frame, sources, clock as drawn, names, lines 0-39, colours of
    those lines) at each $9700 hit of one run. The run may end in a disk access, once the match is
    over; the hits before it stand."""
    with open(seed, "rb") as f:
        ram = f.read()
    path = os.path.join(tmp, name + ".txt")
    with open(path, "w") as f:
        f.write("".join(line + "\n" for line in script))
    out = os.path.join(tmp, name + ".probe")
    cmd = [oracle, *LEGACY, "--seed", seed, "--script", path, "--frames", str(frames),
           "--trace", os.devnull, "--probe-out", out,
           "--palette-out", out + ".pal"]
    probes = [(TIMER_PC, CLOCK), (cf.PRESENT_PC, SOURCES),
              (cf.PRESENT_PC, (0x6AAC, 0x6AB0))]
    probes += [(cf.PRESENT_PC, (at, at + AREA)) for at in BUFFERS]
    for pc, (lo, hi) in probes:
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    subprocess.run(cmd, stderr=subprocess.DEVNULL)
    clock = sources = front = None
    palettes = op.load(out + ".pal")
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            pc, lo, mem = r["pc"], r["lo"], bytes.fromhex(r["mem"])
            if pc == TIMER_PC:
                clock = mem
            elif lo == SOURCES[0]:
                sources = mem
            elif lo == 0x6AAC:
                front = int.from_bytes(mem, "big")
            elif (lo == front and clock is not None
                  # The run's last pictures are never shown.
                  and r["frame"] + 1 in palettes):
                colours = op.shown(palettes, r["frame"])[:LINES]
                yield (r["frame"], sources, clock, names(ram, sources), mem,
                       op.sha(colours))
    os.unlink(out)


def names(ram, sources):
    """The eight bytes of each player's name, through the pointers."""
    out = []
    for at in NAME_PTR:
        ptr = int.from_bytes(sources[at - SOURCES[0]:at - SOURCES[0] + 4],
                             "big")
        out.append(ram[ptr:ptr + 8])
    return out


def lines_sha(area):
    """SHA-256 of the colour indices of `area`, whole screen lines."""
    return cf.sha(cf.decode(area + bytes(cf.SCREEN_BYTES - len(area)))
                  [:len(area) * 2])


def values(sources, clock, who):
    out = {"names": [n.hex() for n in who], "clock": clock.hex()}
    for key, (a, b) in WORDS.items():
        out[key] = [word(sources, SOURCES[0], a), word(sources, SOURCES[0], b)]
    return out


def frame_record(name, shot, script, pokes):
    frame, sources, clock, who, area, colours = shot
    return {"kind": "frame", "name": name, "frame": frame, "script": script,
            "pokes": ["%x=%s" % p for p in pokes],
            **values(sources, clock, who), "sha256": lines_sha(area),
            "palette_sha256": colours}


def state_key(shot):
    sources = shot[1]
    return tuple(word(sources, SOURCES[0], at)
                 for key in ("score", "energy", "discs", "bonus")
                 for at in WORDS[key])


def frames(oracle, seed, tmp):
    records, pictures = [], {}

    def add(name, shot, script, pokes=()):
        records.append(frame_record(name, shot, script, pokes))
        pictures[name] = shot[4]

    seen, rolls = set(), 0
    for name in ("idle", "walk"):
        _, script = PROGRAMMES[name]
        previous, kept = None, 0
        for shot in play(oracle, seed, name, 6000, script, tmp):
            key, clock = state_key(shot), shot[2]
            if key not in seen and kept < KEPT:
                seen.add(key)
                kept += 1
                add("%s_%03d" % (name, shot[0]), shot, script)
            elif previous and clock[2] != previous[2] and rolls < ROLLS:
                rolls += 1
                add("roll_%s_%03d" % (name, shot[0]), shot, script)
            previous = clock
    for name, (pokes, wanted) in POKED.items():
        path, _ = poked(seed, pokes, tmp, name)
        left = list(wanted)
        for shot in play(oracle, path, name, max(wanted) + 4, [], tmp):
            if left and shot[0] >= left[0]:
                left.pop(0)
                add("%s_%03d" % (name, shot[0]), shot, [], pokes)
        if left:
            sys.exit("capture_hud: %s: frames not reached: %s" % (name, left))
    return records, pictures


def call_cases(ram):
    """[(part, routine, [(address, bytes) poked for one call])]"""
    def words(at, a, b):
        return [(at[0], a.to_bytes(2, "big")), (at[1], b.to_bytes(2, "big"))]

    def pointers(a, b):
        return [(NAME_PTR[0], a.to_bytes(4, "big")),
                (NAME_PTR[1], b.to_bytes(4, "big"))]

    who = ([CHARACTERS + 32 * i for i in range(8)]
           + [ROSTER + 32 * i for i in range(15)] + [TRAINING])
    out = [("labels", 0x123BE, [[]])]
    out.append(("names", 0x9A1A,
                [pointers(a, b) for a, b in zip(who, who[1:] + who[:1])]))
    out.append(("scores", 0x9970,
                [words(WORDS["score"], a, b) for a, b in
                 ((0x0000, 0x0000), (0x0009, 0x0100), (0x0102, 0x0304),
                  (0x0506, 0x0708), (0x0909, 0x0a09))]))
    out.append(("timer", 0x998C,
                [[(CLOCK[0], bytes.fromhex(c))] for c in
                 ("00040509", "00040500", "00040409", "01020304",
                  "05060708", "09000000", "00000000")]))
    out.append(("meters", 0x99B8,
                [words(WORDS["energy"], a, 15 - a) for a in range(16)]))
    out.append(("discs", 0x99D4,
                [words(WORDS["discs"], a, b) for a, b in
                 ((0, 4), (1, 3), (2, 2), (3, 1), (4, 0), (1, 1), (0, 0),
                  (2, 1), (5, 3))]))
    out.append(("bonus", 0x9A36,
                [words(WORDS["bonus"], a, b) for a, b in
                 ((0, 0), (1, 2), (2, 3), (3, 4), (4, 5), (5, 1))]))
    return out


def calls(oracle, seed, tmp):
    with open(seed, "rb") as f:
        ram = f.read()
    front = int.from_bytes(ram[0x6AAC:0x6AB0], "big")
    windows = [SOURCES, CLOCK, (front, front + AREA)]
    records = []
    for part, routine, cases in call_cases(ram):
        inputs = []
        for pokes in cases:
            state = [bytearray(ram[lo:hi]) for lo, hi in windows[:2]]
            state.append(bytearray(b"\xff" * AREA))
            for at, data in pokes:
                for (lo, hi), mem in zip(windows, state):
                    if lo <= at < hi:
                        mem[at - lo:at - lo + len(data)] = data
            inputs.append(b"".join(bytes(m) for m in state))
        path_in = os.path.join(tmp, part + ".in")
        path_out = os.path.join(tmp, part + ".out")
        with open(path_in, "wb") as f:
            f.write(b"".join(inputs))
        cmd = [oracle, *LEGACY, "--seed", seed, "--call", hex(routine), path_in,
               path_out]
        for lo, hi in windows:
            cmd += ["--call-window", hex(lo), hex(hi)]
        subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
        with open(path_out, "rb") as f:
            out = f.read()
        size = len(inputs[0])
        for i, state in enumerate(inputs):
            result = out[i * (size + 1):(i + 1) * (size + 1)]
            if result[size] != 0:
                sys.exit("capture_hud: $%x did not return" % routine)
            sources = state[:0x100]
            records.append({
                "kind": "call", "name": "%s_%02d" % (part, i), "part": part,
                **values(sources, state[0x100:0x104], names(ram, sources)),
                "sha256": lines_sha(result[0x104:0x104 + AREA])})
    return records


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(cf.ROOT, "tests", "fixtures",
                                                  "hud_frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "hud"),
                    help="lines 0-39 per frame record (never commit these)")
    ap.add_argument("--check", action="store_true",
                    help="compare with --out instead of writing it")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_hud: missing %s" % path)
    seed, oracle = os.path.abspath(a.seed), os.path.abspath(a.oracle)
    with tempfile.TemporaryDirectory() as tmp:
        records, pictures = frames(oracle, seed, tmp)
        records += calls(oracle, seed, tmp)
    os.makedirs(a.dump, exist_ok=True)
    for name, area in pictures.items():
        with open(os.path.join(a.dump, name + ".bin"), "wb") as f:
            f.write(area)
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_hud: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    kinds = {k: sum(r["kind"] == k for r in records)
             for k in ("frame", "call")}
    print("capture_hud: %s: %s, %d bytes" % (a.out, kinds, len(text)))


if __name__ == "__main__":
    main()
