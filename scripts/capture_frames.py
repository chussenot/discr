#!/usr/bin/env python3
"""Capture the original's own frames as the reference for disc-app's renderer.

Runs disc-oracle from a seed and probes two points of the main loop:

  $969e  before the frame's first draw call (state as drawing starts)
  $9700  before the buffer swap: the buffer at ($6aac) holds a finished frame

For each frame of FRAMES it decodes that buffer to 320x200 colour indices,
takes the sixteen colours of every line from the program's own palette writes
(disc-oracle --palette-out, oracle_palette.py) and writes one record: state
plus the SHA-256 of the indices and of the colours. palette_lines is what
those writes come to in a settled match, for check_frames_hatari.py. No pixel is written to the
committed fixture. The pictures go to --dump (under tmp/, gitignored), which
disc-app's tests read to count differing pixels.

    python3 scripts/capture_frames.py            # regenerate the fixture
    python3 scripts/capture_frames.py --check    # compare, write nothing
"""
import argparse, hashlib, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import oracle_palette as op
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

DRAW_PC, PRESENT_PC = 0x969E, 0x9700
STATE = (0x6A00, 0x7800)
PALETTE = (0x156FC, 0x1571C)
SCREENS = (0x70600, 0x80000)
SCREEN_BYTES = 32000
# The restore buffer: the backdrop with the tiles drawn in.
RESTORE = (0x1571C, 0x1571C + SCREEN_BYTES)
# Timer B count $28 at $81a6, then $55 at $8350.
SPLIT_1, SPLIT_2 = 40, 40 + 85
TOP_COLOUR = 0x0752  # $81c0..$81d4

# $998c draws the clock; the VBL handler may count it down before $9700.
TIMER_PC, CLOCK = 0x998C, (0x6C7C, 0x6C80)

# What the status display is drawn from, per player: (player 1, player 2).
STATUS_WORDS = {"score": (0x6D12, 0x6D92), "energy": (0x6D16, 0x6D94),
                "discs": (0x6D0C, 0x6D8C), "bonus": (0x6D1C, 0x6D9A)}
STATUS_NAMES = (0x6D18, 0x6D96)

# Input programmes in the oracle's script format (oracle/README.md).
SCRIPTS = {
    "idle": [],
    "play": ["j 20 04 00", "j 45 00 00", "j 60 80 00", "j 64 00 00",
             "j 90 08 00", "j 130 00 00", "j 150 81 00", "j 156 00 00"],
}
# (name, programme, oracle frame): the first $9700 hit at or after that frame.
FRAMES = [
    ("idle_001", "idle", 1),
    ("idle_160", "idle", 160),
    ("idle_300", "idle", 300),
    ("idle_400", "idle", 400),
    ("idle_700", "idle", 700),
    # Player 1 has ended and is drawn no more; the opponent celebrates to the
    # last frame before the match loop exits.
    ("end_850", "idle", 850),
    ("end_904", "idle", 904),
    ("play_070", "play", 70),
    ("play_230", "play", 230),
]


def word(mem, at):
    return int.from_bytes(mem[at:at + 2], "big")


def status_of(ram, state, clock):
    """The values the status display shows, from the STATE window `state`, the
    clock as $998c found it, and the names the pointers lead to in `ram`."""
    out = {"clock": clock.hex(), "names": []}
    for at in STATUS_NAMES:
        ptr = int.from_bytes(state[at - STATE[0]:at - STATE[0] + 4], "big")
        out["names"].append(ram[ptr:ptr + 8].hex())
    for key, pair in STATUS_WORDS.items():
        out[key] = [word(state, at - STATE[0]) for at in pair]
    return out


def decode(screen):
    """32000 bytes of ST low resolution -> 64000 colour indices."""
    out = bytearray()
    for group in range(0, SCREEN_BYTES, 8):
        planes = [word(screen, group + 2 * p) for p in range(4)]
        for bit in range(15, -1, -1):
            out.append(sum(((planes[p] >> bit) & 1) << p for p in range(4)))
    return bytes(out)


def palette_lines(table, court_15):
    """The 16 colours of each of the 200 lines of a match frame.

    table    the 16 words at $156FC (the fade target at $6c4e, and what
             Timer B $8320 copies from $15704); its colour 15 is $1571a
    court_15 the word at $6c54, colour 15 of the middle band
    """
    top = list(table)
    for i in (4, 5, 6, 7, 12, 13, 14, 15):
        top[i] = TOP_COLOUR
    middle = list(table)
    middle[15] = court_15
    return ([top] * SPLIT_1 + [middle] * (SPLIT_2 - SPLIT_1)
            + [list(table)] * (200 - SPLIT_2))


def palette_bytes(lines):
    return b"".join((c & 0x777).to_bytes(2, "big") for line in lines for c in line)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def probes(oracle, seed, name, last_frame, tmp, palettes):
    """Yield (pc, frame, lo, bytes) from one oracle run; `palettes` is filled
    with the colours of its video frames."""
    script = os.path.join(tmp, name + ".txt")
    with open(script, "w") as f:
        f.write("".join(line + "\n" for line in SCRIPTS[name]))
    out = os.path.join(tmp, name + ".probe")
    cmd = [oracle, *LEGACY, "--seed", seed, "--script", script,
           "--frames", str(last_frame + 4), "--trace", os.devnull,
           "--probe-out", out, "--palette-out", out + ".pal"]
    for pc, (lo, hi) in ((DRAW_PC, STATE), (PRESENT_PC, STATE),
                         (PRESENT_PC, PALETTE), (PRESENT_PC, RESTORE),
                         (PRESENT_PC, SCREENS)):
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    run = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    if run.returncode:
        sys.exit("capture_frames: oracle failed:\n" + run.stderr)
    palettes.update(op.load(out + ".pal"))
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            yield r["pc"], r["frame"], r["lo"], bytes.fromhex(r["mem"])
    os.unlink(out)


def capture(oracle, seed, tmp):
    """Return [(record, screen bytes)] for FRAMES, plus the seed's own frame."""
    with open(seed, "rb") as f:
        ram = f.read()
    seed_sha = sha(ram)
    done = {}
    for programme in SCRIPTS:
        wanted = [(n, at) for n, p, at in FRAMES if p == programme]
        draw, present, palettes = None, {}, {}
        for pc, frame, lo, mem in probes(oracle, seed, programme,
                                         max(at for _, at in wanted), tmp,
                                         palettes):
            if pc == DRAW_PC:
                draw = mem
                continue
            present[lo] = mem
            if lo != SCREENS[0]:
                continue
            names = [n for n, at in wanted if n not in done and frame >= at]
            for n in names:
                done[n] = record(n, programme, frame, seed_sha, draw,
                                 present[STATE[0]], present[PALETTE[0]], mem,
                                 present[RESTORE[0]],
                                 op.shown(palettes, frame))
        missing = [n for n, _ in wanted if n not in done]
        if missing:
            sys.exit("capture_frames: no frame reached for %s" % missing)

    # The seed itself: the displayed buffer, ($6ab0), holds a finished frame,
    # so a reader of the seed needs no oracle to get this one. It is on screen
    # in video frame 0.
    palettes = {}
    list(probes(oracle, seed, "idle", 1, tmp, palettes))
    rec, screen = record("seed", None, 0, seed_sha, None,
                         ram[STATE[0]:STATE[1]], ram[PALETTE[0]:PALETTE[1]],
                         ram[SCREENS[0]:SCREENS[1]],
                         ram[RESTORE[0]:RESTORE[1]], op.lines(palettes[0]),
                         pointer=0x6AB0)
    return [(rec, screen)] + [done[n] for n, _, _ in FRAMES]


def record(name, programme, frame, seed_sha, draw, state, table, screens,
           restore, lines, pointer=0x6AAC):
    at = lambda a: a - STATE[0]
    flags = state[at(0x6C4A):at(0x6C4D) + 1]
    fade_to = int.from_bytes(state[at(0x6C4E):at(0x6C52)], "big")
    if not flags[0] or flags[2] or flags[3] or fade_to != PALETTE[0]:
        sys.exit("capture_frames: %s is not a settled match frame "
                 "($6c4a..d=%s, $6c4e=$%x): its palette cannot be rebuilt"
                 % (name, flags.hex(), fade_to))
    buffer = int.from_bytes(state[at(pointer):at(pointer) + 4], "big")
    if buffer not in (0x70600, 0x78300):
        sys.exit("capture_frames: %s: screen pointer $%x" % (name, buffer))
    screen = screens[buffer - SCREENS[0]:buffer - SCREENS[0] + SCREEN_BYTES]
    colours = [word(table, 2 * i) for i in range(16)]
    court_15 = word(state, at(0x6C54))
    rec = {
        "name": name,
        "seed_sha256": seed_sha,
        "script": SCRIPTS.get(programme, []),
        "frame": frame,
        "vbl_6ab4": word(state, at(0x6AB4)),
        "buffer": buffer,
        "palette_156fc": "".join("%04x" % c for c in colours),
        "colour15_6c54": court_15,
        "index_sha256": sha(decode(screen)),
        "palette_sha256": op.sha(lines),
        "restore_sha256": sha(decode(restore)),
        "state_lo": STATE[0],
        "state": state.hex(),
    }
    if draw is not None:
        rec["state_draw"] = draw.hex()
    return rec, screen


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle", default=os.path.join(ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(ROOT, "tests", "fixtures",
                                                  "frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(ROOT, "tmp", "frames"),
                    help="where the screen buffers go (never commit these)")
    ap.add_argument("--check", action="store_true",
                    help="compare with --out instead of writing it")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_frames: missing %s" % path)

    with tempfile.TemporaryDirectory() as tmp:
        frames = capture(os.path.abspath(a.oracle), os.path.abspath(a.seed), tmp)
    os.makedirs(a.dump, exist_ok=True)
    for rec, screen in frames:
        with open(os.path.join(a.dump, rec["name"] + ".scr"), "wb") as f:
            f.write(screen)
    # The end of the match has a fixture of its own, beside the other.
    end_out = os.path.join(os.path.dirname(a.out), "end_" + os.path.basename(a.out))
    files = [(out, "".join(json.dumps(rec, separators=(",", ":")) + "\n"
                           for rec, _ in frames
                           if rec["name"].startswith("end_") == end))
             for out, end in ((a.out, False), (end_out, True))]
    if a.check:
        for out, text in files:
            with open(out) as f:
                if f.read() != text:
                    sys.exit("capture_frames: %s differs from a fresh capture" % out)
        print("capture_frames: %d frames identical" % len(frames))
        return
    for out, text in files:
        with open(out, "w") as f:
            f.write(text)
    for rec, _ in frames:
        print("%-9s frame %3d vbl %5d index %s palette %s"
              % (rec["name"], rec["frame"], rec["vbl_6ab4"],
                 rec["index_sha256"][:16], rec["palette_sha256"][:16]))


if __name__ == "__main__":
    main()
