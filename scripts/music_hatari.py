#!/usr/bin/env python3
"""Record the opening music of the original on Hatari (original-audio 5.1).

One run boots from the floppy, lets the title loop through one whole play of
the tune and the start of the next, leaves the title, walks the menus into a
CHALLENGE match and serves.  All the way Hatari traces every write to the sound
chip into a pipe, which this script reduces to numbers; breakpoints record
where the music starts and stops and every note the sequencer starts.  They
also read the mixer's interrupt counter ($258c) wherever the sequencer changes
a voice, which is what lets a port be compared with the sound chip writes
sample for sample (--ticks, music_ticks.provenance.md).

    python3 scripts/music_hatari.py --work /some/scratch/dir
        [--events tests/fixtures/music_events.ndjson]
        [--ym tests/fixtures/music_ym.ndjson] [--no-wav]
        [--ticks tests/fixtures/music_ticks.ndjson]

The WAV (audio of the original: never commit it) stays in --work; the fixture
gets its duration and levels only.  Needs what scripts/collect.py needs.
"""
import argparse, hashlib, json, os, re, struct, subprocess, sys, threading, time, wave

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect  # noqa: E402
import screens_hatari  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAM = 0x100000
RATE = 44100
CHUNK = 960                 # mixer samples, a tenth of a second
EXACT_CHUNKS = 40

# Program points in LAUNCHER.HA (load $1000), each printed with its VBL.
ONCE = {"logo": "pc = $2d50 && d0 & $ffff = 0",   # first LORI.NSQ frame shown
        "logo_end": "pc = $2d58",                 # LORI.NSQ done, floppy next
        "title": "pc = $2e32",                    # first 50.NSQ frame shown
        # PROGRAM.HA, resident after the title: none of these is in LAUNCHER.
        "credits": "pc = $9564",                  # first credit card
        "menu": "pc = $922c",                     # the pointer's loop
        "match": "pc = $9628",                    # versus screen and match
        "sample": "pc = $83d2"}                   # first sample of the match
# The player: init, stop, start of a pattern.  Hit every time.
EVERY = {"player_start": "pc = $1766", "player_stop": "pc = $195a",
         "pattern": "pc = $165a"}
# `subq.w #1,$2f92.l` at $1ac8: the player is in memory.  PROGRAM.HA is loaded
# over it and runs code at the same addresses; a breakpoint without this would
# fire there for ever and fill the disk.
PLAYER_LOADED = "($1ac8).l = $53790000"
# Ticks written: one play of the song and two bars of the next.
TICKS = 9216 + 2 * 192
# Hatari quits by itself here, far past the end of a good run (about 16000).
MAX_VBLS = 30000
NOTE_PC = 0x1992            # a voice starts: D0 note, D3 channel, A2 voice
# Where the sequencer's changes reach the mixer's records (the instruction
# that writes; the breakpoint stops before it), and the value that says which
# voice: (pc, expression).  "tick" is the end of the channels, just
# before the sample ends are looked at.
CHANGES = {"tick": (0x1bea, "($2f90).w"),     # the sample ends are looked at
           "table": (0x1a4c, "(a2+1).b"),     # a voice starts: volume table,
           "position": (0x1352, "(a2+1).b"),  # position,
           "step": (0x1356, "(a2+1).b"),      # step
           "sample": (0x135a, "(a2+1).b"),    # and sample
           "off_table": (0x1a6a, "(a2+1).b"),  # a note ends
           "off_step": (0x1a72, "(a2+1).b"),
           "check": (0x1c00, "(a2+1).b"),     # a voice's position is read
           "end_position": (0x1c0a, "(a2+1).b"),  # its sample has run out
           "end_table": (0x1c1a, "(a2+1).b"),
           "end_step": (0x1c22, "(a2+1).b")}


class Trace(threading.Thread):
    """Reads Hatari's psg_write trace and keeps numbers, not the trace."""
    LINE = re.compile(rb"^(?:VBL (\d+) |ym write data reg=0x([0-9a-f]+) "
                      rb"val=0x([0-9a-f]+) .* pc=([0-9a-f]+) )")

    def __init__(self, fifo):
        super().__init__(daemon=True)
        self.fifo = fifo
        self.vbl = 0
        # vbl -> [writes, bytearray of the mixer's volume triples]
        self.music = {}
        # (vbl, pc >> 8, reg) of every write not made by the mixer
        self.other = {}
        self.stream = bytearray()      # all triples since the player started

    def run(self):
        grep = subprocess.Popen(
            ["grep", "-E", "^VBL [0-9]+ |^ym write data", self.fifo],
            stdout=subprocess.PIPE, bufsize=1 << 16)
        triple = []
        for line in grep.stdout:
            m = self.LINE.match(line)
            if not m:
                continue
            if m.group(1):
                self.vbl = int(m.group(1))
                continue
            reg, val, pc = (int(m.group(i), 16) for i in (2, 3, 4))
            if 0x25c2 <= pc < 0x2700:          # the Timer A mixer
                cell = self.music.setdefault(self.vbl, [0, bytearray()])
                cell[0] += 1
                if reg == 8:
                    triple = [val]
                elif reg == 9 and len(triple) == 1:
                    triple.append(val)
                elif reg == 10 and len(triple) == 2:
                    triple.append(val)
                    cell[1] += bytes(triple)
                    self.stream += bytes(triple)
                    triple = []
            else:
                k = (self.vbl, pc >> 8, reg)
                n, top = self.other.get(k, (0, 0))
                self.other[k] = (n + 1, max(top, val))


class Run:
    def __init__(self, work, disk, tos, wav):
        os.makedirs(work, exist_ok=True)
        self.work, self.wav = work, os.path.join(work, "opening.wav") if wav else None
        fifo = os.path.join(work, "psg.fifo")
        if os.path.exists(fifo):
            os.unlink(fifo)
        os.mkfifo(fifo)
        self.trace = Trace(fifo)
        cfg = os.path.join(work, "hatari.cfg")
        with open(os.path.join(ROOT, "hatari.cfg")) as f:
            text = f.read()
        if wav:
            text = text.replace("szYMCaptureFileName = ",
                                "szYMCaptureFileName = " + self.wav)
            text = text.replace("bEnableSound = FALSE", "bEnableSound = TRUE")
            os.environ["SDL_AUDIODRIVER"] = "dummy"
        with open(cfg, "w") as f:
            f.write(text)
        popen = collect.subprocess.Popen

        def traced(args, *a, **k):
            if "hatari" in args:
                args = list(args)
                args[args.index("-c") + 1] = cfg
                if wav:
                    args[args.index("--sound") + 1] = str(RATE)
                args += ["--trace", "psg_write,video_vbl", "--trace-file", fifo,
                         "--run-vbls", str(MAX_VBLS)]
            return popen(args, *a, **k)

        self.popen, collect.subprocess.Popen = popen, traced
        self.s = screens_hatari.Session(work, disk, tos)
        self.h = self.s.h

    def arm(self, name, condition, commands, once):
        script = os.path.join(self.work, "%s.dbg" % name)
        with open(script, "w") as f:
            f.write("".join(c + "\n" for c in commands))
        out = self.h.dbg_capture("b %s %s:trace :file %s"
                                 % (condition, ":once " if once else "", script))
        if "added" not in out:
            raise ValueError("Hatari refused %r: %s" % (condition, out.strip()))

    def log(self):
        with open(self.h.logpath, errors="replace") as f:
            return f.read()

    def hits(self, marker):
        return len(re.findall(r"#%d \(dec\)" % marker, self.log()))

    def wait_hits(self, marker, n, timeout=600):
        deadline = time.time() + timeout
        while self.hits(marker) < n:
            if not self.h.alive() or time.time() > deadline:
                raise collect.Timeout("marker %d hit %d times, not %d"
                                      % (marker, self.hits(marker), n))
            time.sleep(0.5)

    def go(self):
        h = self.h
        self.trace.start()
        h.start()
        try:
            h.cmd("hatari-option --frameskips 0")
            if self.wav:
                h.cmd("hatari-shortcut recsound")
            h.fast_forward(True)
            marks = {}
            for i, (name, cond) in enumerate(list(ONCE.items()) + list(EVERY.items())):
                marks[name] = 710000 + i
                cmds = ["evaluate #%d" % marks[name], "evaluate VBL"]
                if name == "player_start":
                    cmds += ["r"]
                if name in ("menu", "match"):
                    cmds += ["m b $ff820a-$ff820b"]
                if name == "pattern":
                    cmds += ["m b $fffa19-$fffa22", "m b $ff820a-$ff820b"]
                self.arm(name, cond, cmds, name in ONCE)
            self.arm("note", "pc = $%x && %s" % (NOTE_PC, PLAYER_LOADED),
                     ["evaluate #720000", "evaluate VBL", "evaluate ($2f90).w",
                      "evaluate d0 & $ff", "evaluate d1 & $ffff",
                      "evaluate d3 & $ff", "evaluate (a2+1).b"], False)
            for i, (name, (pc, what)) in enumerate(CHANGES.items()):
                self.arm(name, "pc = $%x && %s" % (pc, PLAYER_LOADED),
                         ["evaluate #%d" % (730000 + i), "evaluate ($258c).w",
                          "evaluate %s" % what], False)
            # The whole tune, its second start and a few bars of it.
            self.wait_hits(marks["pattern"], 2)
            h.dump(os.path.join(self.work, "play.ram"), 0, RAM)
            h.wait_frames(500)
            h.navigate_to_match(boot_frames=50, mode="challenge")
            h.wait_frames(100)
            h.hold("Fire", 5)
            h.wait_frames(300)
            if not h.in_match():
                raise collect.Timeout("the match was not on screen at the end")
            self.end_vbl = h.vbl()
            if self.wav:
                h.cmd("hatari-shortcut recsound")
                h.wait_frames(5)
            self.marks = marks
            self.text = self.log()
        finally:
            h.stop()
            collect.subprocess.Popen = self.popen
        self.trace.join(60)


DEC = r"#(-?\d+) \(dec\)"
NOTE = re.compile(r"#720000 \(dec\)" + r".*?".join([""] + [DEC] * 6), re.S)


def parse(run):
    """The breakpoints' records."""
    text = run.text
    events = []
    for name, marker in run.marks.items():
        for m in re.finditer(r"#%d \(dec\).*?%s" % (marker, DEC), text, re.S):
            events.append({"event": name, "vbl": int(m.group(1))})
    notes = []
    for m in NOTE.finditer(text):
        vbl, tick, note, vel, channel, voice = (int(v) for v in m.groups())
        notes.append([vbl, tick & 0xffff, channel, note, vel, voice])
    mfp = re.search(r"^00FFFA19: ((?:[0-9a-f]{2} ?)+)", text, re.M)
    mfp = [int(x, 16) for x in mfp.group(1).split()]
    # The video sync byte at the pattern's start, the menu and the match, in
    # the order hit: bit 1 set is 50 Hz, clear 60 Hz.
    sync = [int(v, 16) for v in re.findall(r"^00FF820A: ([0-9a-f]{2})", text, re.M)]
    return sorted(events, key=lambda e: e["vbl"]), notes, mfp[:10], sync


def player_state(work):
    """The player's variables, read while it plays."""
    with open(os.path.join(work, "play.ram"), "rb") as f:
        ram = f.read()

    def be(a, n):
        return int.from_bytes(ram[a:a + n], "big")

    mode = be(0x32ac, 2)
    return {"tempo_2f86": be(0x2f86, 2), "mode_32ac": mode,
            "voices_2f7a": be(0x2f7a, 2), "timer_a_vector": "$%x" % be(0x134, 4),
            "timer_b_vector": "$%x" % be(0x120, 4),
            "song_2f88": "$%x" % be(0x2f88, 4),
            "echo_delay_258e": be(0x258e, 2),
            "echo_table_2590": "$%x" % be(0x2590, 4),
            "silent_table_32b0": "$%x" % be(0x32b0, 4),
            "tracks_281a": "$%x" % be(0x281a, 4),
            "samples_281e": "$%x" % be(0x281e, 4)}


def files_score():
    """The note list the game's files predict: LAUNCHER.HA's song names one
    pattern, whose four channels name four tracks of DISC.ALL."""
    with open(os.path.join(ROOT, "assets/original/LAUNCHER.HA"), "rb") as f:
        launcher = f.read()
    with open(os.path.join(ROOT, "assets/original/DISC.ALL"), "rb") as f:
        disc = f.read()
    # The third segment of the HABS file, loaded at $7dd7c.
    seg, base = launcher[-0x12c:], 0x7dd7c
    at = struct.unpack_from(">I", seg, 0x7de58 - base)[0] - base
    channels = struct.unpack_from(">H", seg, at)[0]
    tracks = []
    for c in range(channels):
        track = seg[at + 2 + 6 * c + 5]
        p = struct.unpack_from(">I", disc, 2 + 4 * (track - 1))[0]
        events = []
        while disc[p:p + 2] != b"\xff\xff":
            events.append(struct.unpack_from(">HBB", disc, p))
            p += 4
        tracks.append({"channel": c + 1, "track": track, "events": events})
    return tracks


def check_score(notes, records, stop):
    """The notes the sequencer started against the notes in the files: the
    whole first play of the pattern, then the second as far as it got."""
    want = sorted((tick, t["channel"], note, velocity)
                  for t in files_score() for tick, note, velocity in t["events"]
                  if velocity)
    plays = [[]]
    for vbl, tick, channel, note, velocity, voice in notes:
        if plays[-1] and tick < plays[-1][-1][0]:
            plays.append([])
        plays[-1].append((tick, channel, note, velocity))
    first = sorted(plays[0])
    again = sorted(plays[1])
    if first != want or again != [n for n in want if n[0] <= again[-1][0]]:
        sys.exit("music_hatari: the notes played differ from the files' notes")
    records.append({"score_check": "notes played equal the files' notes",
                    "first_play": len(first), "second_play_until_stop": len(again)})


def levels(path):
    """Duration and loudness of the capture: RMS of each second, offset off."""
    w = wave.open(path)
    assert w.getframerate() == RATE and w.getsampwidth() == 2
    x = np.frombuffer(w.readframes(w.getnframes()), "<i2")
    x = x.reshape(-1, w.getnchannels())[:, 0].astype(float)
    x -= np.convolve(x, np.ones(441) / 441, "same")
    return {"seconds": round(len(x) / RATE, 2),
            "rms": [int(round(float(np.sqrt(np.mean(x[i:i + RATE] ** 2)))))
                    for i in range(0, len(x), RATE)]}


def sha(b):
    return hashlib.sha256(bytes(b)).hexdigest()[:12]


def write(run, events_path, ym_path):
    events, notes, mfp, sync = parse(run)
    t = run.trace
    records = list(events)
    records.append({"player": player_state(run.work),
                    "mfp_fffa19_22": mfp,
                    # Bit 1 set would be 50 Hz.
                    "video_sync_ff820a": sync})
    # Writes outside the mixer, by the page of the program that made them,
    # summed between consecutive events.
    # The VBL of an event can be the one its first write lands in.
    cuts = [0] + [e["vbl"] - (e["event"] == "player_start") for e in events
                  if e["event"] in ("title", "player_start", "player_stop",
                                    "menu", "match")] + [run.end_vbl + 100]
    for a, b in zip(cuts, cuts[1:]):
        pages = {}
        volume = {}
        mixer = sum(c[0] for v, c in t.music.items() if a < v <= b)
        for (v, page, reg), (n, top) in t.other.items():
            if a < v <= b:
                key = "$%x" % (page << 8)
                pages[key] = pages.get(key, 0) + n
                if reg in (8, 9, 10):
                    volume[key] = max(volume.get(key, 0), top)
        records.append({"between": [a, b], "mixer_writes": mixer,
                        "other_writes": pages, "other_top_volume": volume})
    check_score(notes, records, next(e["vbl"] for e in events
                                     if e["event"] == "player_stop"))
    for track in files_score():
        records.append({"file_track": track["track"], "channel": track["channel"],
                        "events": len(track["events"]),
                        "notes": sum(1 for e in track["events"] if e[2]),
                        "last_tick": track["events"][-1][0]})
    if run.wav:
        records.append({"wav": levels(run.wav)})
    records += [{"note": n} for n in notes]
    with open(events_path, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records))

    start, loop = [e["vbl"] for e in events if e["event"] == "pattern"][:2]
    with open(ym_path, "w") as f:
        # What the mixer wrote over one whole play of the pattern, a line a
        # VBL: VBL since the pattern started, samples, mean volume A, B, C.
        # Where the VBL falls among the samples differs between runs.
        for v in sorted(t.music):
            if v >= loop:
                break
            triples = t.music[v][1]
            count = len(triples) // 3
            mean = [round(sum(triples[i::3]) / count, 2) if count else 0
                    for i in range(3)]
            f.write(json.dumps([v - start, count] + mean,
                               separators=(",", ":")) + "\n")
        # A hash of each tenth of a second of the first samples, which every
        # run so far wrote identically.  Hashes only: the volumes themselves
        # would be the music.
        for i in range(EXACT_CHUNKS):
            c = t.stream[i * 3 * CHUNK:(i + 1) * 3 * CHUNK]
            f.write(json.dumps({"chunk": i, "samples": len(c) // 3, "sha": sha(c)},
                               separators=(",", ":")) + "\n")
    with open(os.path.join(run.work, "stream.bin"), "wb") as f:
        f.write(t.stream)       # for the person measuring; not committed


def write_ticks(run, path):
    """A line for every sequencer tick of the first play and two bars of the
    second: [mixer interrupts before the sample ends are looked at, hash,
    changes].  The hash is of the samples between the line before and this one.
    The changes are four characters each: the kind, a letter in the order of
    CHANGES; the voice; and in two hex digits how many interrupts before the
    line's count it landed.  Interrupt n writes the second sample of pair n - 1
    and the first of pair n, so pairs p to q are stream[2 * p + 1 : 2 * q + 1].
    """
    kinds = list(CHANGES)
    count = last = 0
    changes, lines = [], []
    for m in re.finditer(r"#73(\d{4}) \(dec\).*?%s.*?%s" % (DEC, DEC),
                         run.text, re.S):
        kind, counter, value = kinds[int(m.group(1))], int(m.group(2)), int(m.group(3))
        # The counter goes up by 2 an interrupt and wraps at $1000.
        count += (counter // 2 - count) % 2048
        if kind != "tick":
            changes.append((kinds.index(kind), value & 0xff, count))
            continue
        part = run.trace.stream[3 * (2 * last + 1):3 * (2 * count + 1)]
        if len(part) != 6 * (count - last) or len(lines) == TICKS:
            break
        text = "".join("%s%d%02x" % (chr(ord("a") + k), v, count - at)
                       for k, v, at in changes)
        lines.append(json.dumps([count, sha(part)[:8], text],
                                separators=(",", ":")))
        changes, last = [], count
    if len(lines) != TICKS:
        sys.exit("music_hatari: %d ticks, not %d" % (len(lines), TICKS))
    with open(path, "w") as f:
        f.write("".join(line + "\n" for line in lines))


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--events", default=os.path.join(ROOT, "tests/fixtures/music_events.ndjson"))
    ap.add_argument("--ym", default=os.path.join(ROOT, "tests/fixtures/music_ym.ndjson"))
    ap.add_argument("--ticks", default=os.path.join(ROOT, "tests/fixtures/music_ticks.ndjson"))
    ap.add_argument("--no-wav", action="store_true")
    ap.add_argument("--disk", default=screens_hatari.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens_hatari.asset(collect.DEF_TOS))
    a = ap.parse_args()
    run = Run(os.path.abspath(a.work), a.disk, a.tos, not a.no_wav)
    run.go()
    write(run, a.events, a.ym)
    write_ticks(run, a.ticks)
    # The debugger's log is large and everything in it has been read.
    os.unlink(run.h.logpath)
    print("music_hatari: -> %s, %s" % (a.events, a.ym))


if __name__ == "__main__":
    main()
