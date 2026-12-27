#!/usr/bin/env python3
"""Record the original's sound in Hatari and compare it with the converted samples.

openspec `original-audio` task 2.2. Writes a WAV of one serve into --workdir
(audio of the original game: never commit it) and prints numbers only.

    python3 scripts/sound_capture.py --workdir /some/scratch/dir
    python3 scripts/sound_capture.py --workdir DIR --wav DIR/serve.wav   # analyse only

Needs what scripts/collect.py needs, a match savestate (made if absent), a
1 MB RAM image of a match (--ram, default seeds/match_challenge.seed) and
numpy. No sound device is needed: SDL's dummy driver drives Hatari's mixer,
and Hatari's own WAV recorder writes the file.
"""
import argparse, os, sys, wave

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect  # noqa: E402

RATE = 44100
# Volume levels, as crates/disc-app/src/audio/mixer.rs CURVE.
CURVE = [0, 369, 735, 1039, 1467, 2072, 2927, 4135,
         5841, 8250, 11654, 16462, 23253, 32845, 46395, 65535]
ADDRESS = {"CHUTE": 0x63312, "DESDALLE": 0x64d08, "IMPACT": 0x6664c,
           "LAUNCH": 0x66f16, "PARADE": 0x68272, "VICTOIRE": 0x689ca,
           "MORT": 0x80000, "GONG": 0x82710, "TOUCHDEF": 0x861a8,
           "DIC13": 0x87530, "VITRE15K": 0x89c40}


def capture(work, disk, tos):
    """Resume the match, start Hatari's WAV recorder, press fire once."""
    out = os.path.join(work, "serve.wav")
    cfg = os.path.join(work, "hatari.cfg")
    with open(os.path.join(collect.ROOT, "hatari.cfg")) as f:
        text = f.read()
    text = text.replace("szYMCaptureFileName = ", "szYMCaptureFileName = " + out)
    text = text.replace("bEnableSound = FALSE", "bEnableSound = TRUE")
    with open(cfg, "w") as f:
        f.write(text)
    os.environ["SDL_AUDIODRIVER"] = "dummy"
    popen = collect.subprocess.Popen

    def with_sound(args, *a, **k):
        if "hatari" in args:
            args = list(args)
            args[args.index("-c") + 1] = cfg
            args[args.index("--sound") + 1] = str(RATE)
        return popen(args, *a, **k)

    collect.subprocess.Popen = with_sound
    h = collect.Hatari(disk=disk, tos=tos, logpath=os.path.join(work, "hatari.log"),
                       shotdir=os.path.join(work, "shots"))
    try:
        h.start()
        h.enter_match(cache=os.path.join(work, "match.sav"), mode="challenge")
        h.wait_frames(40)
        h.cmd("hatari-shortcut recsound")
        h.wait_frames(5)
        h.hold("Fire", 3)
        h.wait_frames(150)
        h.cmd("hatari-shortcut recsound")
        h.wait_frames(5)
    finally:
        h.stop()
        collect.subprocess.Popen = popen
    return out


def converted(ram, name):
    """The sample through the table at $8410, held at RATE."""
    def level(b):
        e = ram[0x8410 + 8 * b:0x8418 + 8 * b]
        return sum(CURVE[e[i] & 15] for i in (1, 3, 5))

    table = np.array([level(b) for b in range(256)], float)
    start = ADDRESS[name]
    data = np.frombuffer(ram[start:ram.index(0, start)], np.uint8)
    n = -(-len(data) * 496 * RATE // 2457600)
    return table[data][np.arange(n) * 2457600 // (496 * RATE)], len(data)


def highpass(v):
    """Remove the slow offset (the chip's output is unipolar)."""
    return v - np.convolve(v, np.ones(441) / 441, "same")


def corr(a, b):
    return float(np.dot(a, b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


def envelope(v):
    return np.array([v[i:i + 441].std() for i in range(0, len(v) - 440, 441)])


def analyse(path, ram):
    w = wave.open(path)
    assert w.getframerate() == RATE and w.getsampwidth() == 2
    x = np.frombuffer(w.readframes(w.getnframes()), "<i2")
    x = x.reshape(-1, w.getnchannels())[:, 0].astype(float)
    hx = highpass(x)

    # Where each sample's first 50 ms fits best, and how well.
    found = []
    for name in ADDRESS:
        y, values = converted(ram, name)
        head = highpass(y - y[0])[:2205]
        n = 1 << 19
        dot = np.fft.irfft(np.fft.rfft(hx, n) * np.conj(np.fft.rfft(head, n)))
        energy = np.convolve(hx ** 2, np.ones(len(head)), "valid")
        r = dot[:len(energy)] / np.sqrt(energy + 1e6) / np.linalg.norm(head)
        p = int(np.argmax(r))
        if r[p] > 0.8:
            found.append((p, name, values, y))
    found.sort(key=lambda f: f[0])

    print("capture: %.3f s" % (len(x) / RATE))
    for k, (p, name, values, y) in enumerate(found):
        cut = found[k + 1][0] if k + 1 < len(found) else len(x)
        m = min(len(y), cut - p, len(x) - p)
        hy = highpass(y - y[0])[:m]
        seg = x[p:p + m]
        e1, e2 = envelope(seg), envelope(y[:m])
        raw = np.frombuffer(ram, np.int8, values, ADDRESS[name]).astype(float)
        raw = raw[np.arange(len(y)) * values // len(y)][:m]
        print("%-8s at %.3f s: %d values = %.3f s; heard %.3f s%s; waveform r=%.3f;"
              " 10 ms envelope r=%.4f (bytes as plain PCM: waveform %.3f,"
              " envelope %.4f)"
              % (name, p / RATE, values, values * 496 / 2457600, m / RATE,
                 " (cut by the next)" if m < len(y) else "",
                 corr(hx[p:p + m], hy), np.corrcoef(e1, e2)[0, 1],
                 corr(hx[p:p + m], highpass(raw - raw[0])),
                 np.corrcoef(e1, envelope(raw))[0, 1]))
        if m == len(y):
            drift(hx, highpass(y - y[0]), p)


def drift(hx, hy, start):
    """Where each 50 ms window of the sample is in the capture, against where
    4955 values per second puts it. Only windows that match well count."""
    worst, last = 0, 0
    for off in range(0, len(hy) - 2205 + 1, 2205):
        seg = hy[off:off + 2205]
        best = max((corr(hx[q:q + 2205], seg), q - start - off)
                   for q in range(start + off - 220, start + off + 221)
                   if q + 2205 <= len(hx))
        if best[0] > 0.9:
            worst, last = max(worst, abs(best[1])), off + 2205
    print("         windows with r>0.9 reach %.3f s of %.3f s, within %.2f ms of"
          " the expected place" % (last / RATE, len(hy) / RATE, worst * 1000 / RATE))


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--wav", help="analyse this capture instead of making one")
    ap.add_argument("--ram", default=os.path.join(collect.ROOT, "seeds/match_challenge.seed"))
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    a = ap.parse_args()
    work = os.path.abspath(a.workdir)
    os.makedirs(work, exist_ok=True)
    with open(a.ram, "rb") as f:
        ram = f.read()
    analyse(a.wav or capture(work, a.disk, a.tos), ram)


if __name__ == "__main__":
    main()
