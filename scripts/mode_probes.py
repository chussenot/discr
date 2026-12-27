#!/usr/bin/env python3
"""Ground truth for game modes and progression (game-modes-and-progression 1).

Everything here is the original 68000 code run by disc-oracle; nothing comes
from disc-core.  Three files are written to --out:

modes.ndjson           --call records: the roster and tables as data, the
                       opponent choice ($116ac, $11716, $11744), strength from
                       rating ($11512, $cd7c), progression after a match
                       ($11782) and what training changes inside a match
                       ($9a52, $81dc, $9c52, $9f5e/$a24c, $11096)
modes_training.ndjson  one whole-machine run of the three training stages from
                       the training seed: the stage changes, the points, and
                       the word added to the rating
modes_training.script  the joystick input of that run

The two routines that end in a screen ($942c, $95ac) are replaced by a stub
that notes it was reached and returns; the code under test is otherwise the
original's.

    python3 scripts/mode_probes.py --seed seeds/match_challenge.seed \
        --training-seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

The training seed is only read for modes_training.*; --call records come from
the challenge seed alone.
"""
import argparse, json, os, random, struct, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from match_probes import (CHAIN, DRAW_FLOORS, Ram, RTS, TRAMP, call, fighter,  # noqa: E402
                          jsr, write)
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

STATE = (0x6A00, 0x7AC0)        # globals, players, discs, tiles, records
OPPONENTS = 0x77DE              # 15 records of 32 bytes, EAGLE first
PLAYERS = 0x79BE                # 8 records, MACDO first
LORI = 0x67F2                   # the training opponent's record
P1 = PLAYERS                    # ($6d18) points here in the challenge seed
MARK = TRAMP + 0x70
CHAMPION = 0x4010


def opp_record(n):
    """Opponent n (1 WEIRD .. 15 EAGLE), as $116dc computes it."""
    return OPPONENTS + (15 - n) * 32


def stub(v):                    # move.b #v,MARK.l ; rts
    return b"\x13\xfc\x00" + bytes([v]) + struct.pack(">I", MARK) + RTS


def pl(a, m, addr):
    m.put(addr, struct.pack(">I", a))


def long(m, a):
    return struct.unpack_from(">I", m.m, a - m.base)[0]


def lea_a5(addr):               # movea.l #addr,a5
    return b"\x2a\x7c" + struct.pack(">I", addr)


# ---- data ----------------------------------------------------------------
def data_records(ram):
    m = Ram(ram)

    def rec(a):
        return {"name": bytes(m.m[a:a + 8]).decode("ascii").rstrip(), "rating": m.w(a + 8)}
    for n in range(1, 16):
        yield dict({"kind": "opponent", "n": n}, **rec(opp_record(n)))
    for i in range(8):
        yield dict({"kind": "character", "i": i}, **rec(PLAYERS + 32 * i))
    yield dict({"kind": "character_training_opponent"}, **rec(LORI))
    for i in range(8):
        yield {"kind": "strength_row",
               "row": [m.s(0x11542 + 10 * i + 2 * k) for k in range(5)]}
    # $154dc: the arena list of an opponent ($67a6); $9e92/$ce7e use the same
    # number for tiles and for the AI table ($e3f2).
    for n in range(1, 19):
        p = long(m, 0x67A6 + 4 * n)
        yield {"kind": "arena_ai", "opp": n,
               "arena": [long(m, p + 4 * k) for k in range(4)],
               "ai_table": long(m, 0xE3F2 + 4 * (n - 1))}


# ---- opponent choice -----------------------------------------------------
def choice_records(a, ram):
    code = jsr(0x116AC) + RTS

    def patch(c):
        def f(m):
            m.put(TRAMP, code)
            m.pb(0x6C96, c["two"])
            m.pb(0x6CA0, c["mode"])
            m.pw(0x6C60, c["opp"])
            m.pb(0x6C5D, c["rng"])
            m.pb(0x6AB5, c["vbl"])
            pl(0, m, 0x6D96)
            for x in (0x6C9E, 0x6C84, 0x6C98, 0x6C9A):
                m.pw(x, 0x0909)
            m.put(0x6C86, b"\x09" * 16)
        return f

    def case(mode=2, opp=7, two=0, rng=0, vbl=0):
        return {"mode": mode, "opp": opp, "two": two, "rng": rng, "vbl": vbl}
    cases = [case(mode=1), case(mode=4)]
    cases += [case(mode=2, opp=n) for n in range(1, 16)]
    # The draws: every value of the low four bits, with and without a carry in.
    cases += [case(mode=3, rng=r, vbl=1) for r in range(16)]
    cases += [case(mode=0, two=0xFF, rng=r, vbl=1) for r in range(16)]
    cases += [case(mode=3, rng=10, vbl=5), case(mode=0, two=0xFF, rng=200, vbl=100)]
    for c, (_, out) in zip(cases, call(a, ram, TRAMP, [STATE, (TRAMP, TRAMP + 0x80)],
                                       [patch(x) for x in cases])):
        m = out[0]
        yield {"kind": "choice", "in": c,
               "out": {"opp": m.w(0x6C60), "record": long(m, 0x6D96), "rng": m.b(0x6C5D),
                       "stage": m.w(0x6C9E), "match": m.w(0x6C84),
                       "drawn": list(m.m[0x6C86 - m.base:0x6C96 - m.base]),
                       "series": [m.w(0x6C98), m.w(0x6C9A)]}}

    # $11744 alone, with opponents already drawn.
    def dpatch(c):
        def f(m):
            m.put(TRAMP, jsr(0x11744) + RTS)
            m.pb(0x6C5D, c["rng"])
            m.pb(0x6AB5, c["vbl"])
            m.put(0x6C86, bytes(0xFF if i + 1 in c["taken"] else 0 for i in range(16)))
        return f
    every = list(range(1, 16))
    cases = [{"rng": r, "vbl": v, "taken": t}
             for t in ([], [1], [3, 4, 5], [x for x in every if x != 9],
                       [x for x in every if x != 1])
             for r, v in ((0, 1), (2, 1), (15, 3), (100, 7), (255, 13))
             # an even stride from an odd start can miss the only free value
             if len(t) < 14 or v % 2]
    for c, (_, out) in zip(cases, call(a, ram, TRAMP, [STATE, (TRAMP, TRAMP + 0x80)],
                                       [dpatch(x) for x in cases])):
        m = out[0]
        yield {"kind": "draw", "in": c,
               "out": {"opp": m.w(0x6C60), "record": long(m, 0x6D96), "rng": m.b(0x6C5D),
                       "drawn": list(m.m[0x6C86 - m.base:0x6C96 - m.base])}}


# ---- a two-player match set up -------------------------------------------
def two_player_records(a, ram):
    """$9628's whole setup chain with $6c96 set, as the menus leave it: player
    1's record is character i ($6d18, $8fda), player 2's character j ($6d96,
    $9022), each with a rating of its own."""
    code = b"".join(jsr(x) for x in CHAIN) + RTS
    pairs = ((0, 1, 0, 0), (4, 5, 0, 16384), (4, 5, 16384, 0), (2, 3, 1024, 255),
             (6, 7, 256, 8192), (1, 0, CHAMPION, 4096), (3, 2, 2048, 512))
    cases = [{"p1_char": i, "p2_char": j, "p1_rating": x, "p2_rating": y,
              "rng": r, "vbl": 1}
             for n, (i, j, x, y) in enumerate(pairs) for r in (n, 14 - n)]

    def patch(c):
        def f(m):
            m.put(TRAMP, code)
            m.put(DRAW_FLOORS, b"\x4e\x71" * 3)
            m.pb(0x6C96, 0xFF)
            m.pb(0x6CA0, 0)
            m.pw(0x6C60, 7)
            m.pb(0x6C5D, c["rng"])
            m.pb(0x6AB5, c["vbl"])
            pl(PLAYERS + 32 * c["p1_char"], m, 0x6D18)
            pl(PLAYERS + 32 * c["p2_char"], m, 0x6D96)
            m.pw(PLAYERS + 32 * c["p1_char"] + 8, c["p1_rating"])
            m.pw(PLAYERS + 32 * c["p2_char"] + 8, c["p2_rating"])
            for x in (0x6D2B, 0x6D2C, 0x6D2D):
                m.pb(x, 0)
            m.put(0x6C7C, b"\x09" * 4)
            pl(0, m, 0x6DA2)
        return f
    windows = [STATE, (TRAMP, TRAMP + 0x80), (DRAW_FLOORS, DRAW_FLOORS + 6)]
    for c, (_, out) in zip(cases, call(a, ram, TRAMP, windows, [patch(x) for x in cases])):
        m = out[0]
        yield {"kind": "two_player_setup", "in": c,
               "out": {"opp": m.w(0x6C60), "record": long(m, 0x6D96),
                       "clock": list(m.m[0x6C7C - m.base:0x6C80 - m.base]),
                       "far": [[m.w(0x759E + 8 * i), m.w(0x759E + 8 * i + 2)]
                               for i in range(16)],
                       "ai_table": long(m, 0x6DA2),
                       "p2_in_play": m.b(0x6D2B) != 0,
                       "p1": fighter(m, False), "p2": fighter(m, True)}}


# ---- strength ------------------------------------------------------------
def strength_records(a, ram):
    ratings = [0]
    for t in (256, 512, 1024, 2048, 4096, 8192, 16384):
        ratings += [t - 1, t]
    ratings += [CHAMPION]
    for side, entry, record, fields in (
            ("p1", 0x11512, P1, (0x6D16, 0x6CB2, 0x6D0E, 0x6D10)),
            ("p2", 0xCD7C, opp_record(15), (0x6D94, 0x6D32, 0x6D8E, 0x6D90))):
        def patch(r):
            def f(m):
                m.put(TRAMP, jsr(entry) + RTS)
                pl(record, m, 0x6D18 if side == "p1" else 0x6D96)
                m.pw(record + 8, r)
            return f
        for r, (_, out) in zip(ratings, call(
                a, ram, TRAMP, [STATE, (TRAMP, TRAMP + 0x80)], [patch(r) for r in ratings])):
            m = out[0]
            yield {"kind": "strength", "side": side, "rating": r,
                   "out": dict(zip(("energy", "reach", "speed", "damage"),
                                   [m.s(x) for x in fields]))}


# ---- progression ---------------------------------------------------------
def progress_case(mode, **kw):
    c = {"mode": mode, "two": 0, "p1": 0, "opp": 7, "opp_rating": 1024, "won": 0,
         "time_up": 0, "stage": 0, "points_6d14": 0, "match": 1, "drawn": [],
         "series": [0, 0], "swapped": 0, "escaped": 0, "rng": 3, "vbl": 1}
    assert set(kw) <= set(c)
    c.update(kw)
    return c


def progress_records(a, ram):
    """$11782.  d0 = 0: the next match follows; $ffff: back to the menus."""
    code = jsr(0x11782) + b"\x33\xc0" + struct.pack(">I", MARK + 2) + RTS  # move.w d0

    def patch(c):
        def f(m):
            record = LORI if c["mode"] == 1 else opp_record(c["opp"])
            m.put(TRAMP, code)
            m.put(MARK, bytes(4))
            m.put(0x942C, stub(1))              # the screen after a game
            m.put(0x95AC, stub(2))              # the victory picture
            m.pb(0x6C96, c["two"])
            m.pb(0x6CA0, c["mode"])
            m.pw(0x6C60, c["opp"])
            pl(P1, m, 0x6D18)
            pl(record, m, 0x6D96)
            m.pw(P1 + 8, c["p1"])
            if c["mode"] != 1:
                m.pw(record + 8, c["opp_rating"])
            m.pb(0x6CAD, c["won"])
            m.pb(0x6C82, c["time_up"])
            m.pw(0x6C9E, c["stage"])
            m.pw(0x6D14, c["points_6d14"])
            m.pw(0x6C84, c["match"])
            m.put(0x6C86, bytes(0xFF if i + 1 in c["drawn"] else 0 for i in range(16)))
            m.pw(0x6C98, c["series"][0])
            m.pw(0x6C9A, c["series"][1])
            m.pb(0x6C97, c["swapped"])
            m.pb(0x6C5A, c["escaped"])
            m.pb(0x6C5D, c["rng"])
            m.pb(0x6AB5, c["vbl"])
        return f

    ratings = (0, 1000, 1024, 4000, 16000, 16383, CHAMPION)
    cases = [progress_case(2, p1=p, opp_rating=o, won=w, time_up=t)
             for p in ratings for o in (0, 1024, 4096, 16384)
             for w in (0, 0xFF) for t in (0, 0xFF)]
    cases += [progress_case(md, p1=p, opp_rating=o, won=w, time_up=t,
                            match=2, drawn=[7, 3])
              for md in (3, 4) for p in (0, 1024, 16000, CHAMPION)
              for o in (0, 1024, 16384) for w in (0, 0xFF) for t in (0, 0xFF)]
    # Tournament: each match number, and the bonus after the final.
    cases += [progress_case(3, p1=p, opp_rating=o, won=0xFF, match=n,
                            drawn=[7, 1, 2, 3][:n])
              for p in (0, 15000, 15999, 16000, 16383, CHAMPION)
              for o in (0, 4096) for n in (1, 2, 3, 4)]
    # Championship: from the first, the last but one and the last opponent.
    cases += [progress_case(4, p1=p, opp=n, opp_rating=o, won=w)
              for p in (0, 16383) for n, o in ((1, 64), (14, 12288), (15, 16384))
              for w in (0, 0xFF)]
    cases += [progress_case(1, p1=p, stage=s, opp=16 + s, points_6d14=d, won=w)
              for p in (0, 1000, 16383, CHAMPION) for s in (0, 1, 2) for d in (0, 7, 100)
              for w in (0, 0xFF)]
    # Abandoned: the end block has cleared the mode byte.
    cases += [progress_case(0, p1=1000, opp_rating=4096, won=w) for w in (0, 0xFF)]
    cases += [progress_case(0, two=0xFF, p1=1000, won=w, series=[x, y], swapped=s,
                            escaped=e, opp=4, opp_rating=4096)
              for w in (0, 0xFF) for x, y in ((0, 0), (1, 0), (0, 1), (2, 1), (1, 2))
              for s in (0, 0xFF) for e in (0, 0xFF)]
    windows = [STATE, (TRAMP, TRAMP + 0x80), (0x942C, 0x9436), (0x95AC, 0x95B6)]
    for c, (_, out) in zip(cases, call(a, ram, TRAMP, windows, [patch(x) for x in cases])):
        m, scratch = out[0], out[1]
        record = LORI if c["mode"] == 1 else opp_record(c["opp"])
        d0 = struct.unpack_from(">H", scratch.m, MARK + 2 - TRAMP)[0]
        assert d0 in (0, 0xFFFF), (c, d0)
        yield {"kind": "progress", "in": c,
               "out": {"next_match": d0 == 0,
                       "screen": {0: None, 1: "after_game", 2: "victory"}[scratch.b(MARK)],
                       "rating": m.w(P1 + 8),
                       "opp_record_rating": None if c["mode"] == 1 else m.w(record + 8),
                       "opp": m.w(0x6C60), "record": long(m, 0x6D96),
                       "p1_record": long(m, 0x6D18), "stage": m.w(0x6C9E),
                       "match": m.w(0x6C84), "series": [m.w(0x6C98), m.w(0x6C9A)],
                       "swapped": m.b(0x6C97), "won": m.b(0x6CAD)}}


# ---- training inside a match ---------------------------------------------
def codes(m):
    """[code, frames left, hits left] of each side."""
    return {"p1": [m.w(0x6D1C), m.w(0x6D1E), m.w(0x6D20)],
            "p2": [m.w(0x6D9A), m.w(0x6D9C), m.w(0x6D9E)]}


def training_records(a, ram):
    windows = [STATE, (TRAMP, TRAMP + 0x90)]
    disc = TRAMP + 0x40

    def run(entry, cases, patch, at=TRAMP):
        return zip(cases, call(a, ram, at, windows, [patch(c) for c in cases]))

    # $9a52: what match setup puts into the two bonus codes.
    def spatch(mode):
        def f(m):
            m.put(TRAMP, jsr(0x9A52) + RTS)
            m.pb(0x6CA0, mode)
        return f
    for mode, (_, out) in run(0x9A52, [1, 2, 3, 4, 0], spatch):
        yield {"kind": "codes_at_setup", "mode": mode, "out": codes(out[0])}

    # Setup, then a body hit of each side: what protection does.
    def hpatch(c):
        def f(m):
            entry, off = ((0x1116E, 0x6D16), (0xC9A6, 0x6D94))[c["side"] == "p2"]
            m.put(TRAMP, jsr(0x9A52) + lea_a5(disc) + jsr(entry) + RTS)
            m.put(disc, bytes(0x42))
            m.pb(disc + 0x11, 0 if c["side"] == "p1" else 0xFF)
            m.pw(disc + 0x0A, 1)
            m.pw(disc + 0x16, 3)
            m.pb(0x6CA0, c["mode"])
            m.pw(off, c["energy"])
            m.pw(0x6D12, 0)
            m.pw(0x6D92, 0)
            for x in (0x6CAC, 0x6D2C):
                m.pb(x, 0)
        return f
    cases = [{"side": s, "mode": md, "energy": e}
             for s in ("p1", "p2") for md in (1, 2) for e in (1, 5)]
    for c, (_, out) in run(None, cases, hpatch):
        m = out[0]
        yield {"kind": "hit_after_setup", "in": c,
               "out": {"energy": m.s(0x6D16 if c["side"] == "p1" else 0x6D94),
                       "down": m.b(0x6CAC if c["side"] == "p1" else 0x6D2C) != 0,
                       "score": [m.w(0x6D12), m.w(0x6D92)]}}

    # $81dc: the VBL counts that end the codes, while the clock runs.
    count = TRAMP + 0x60
    loop = jsr(0x81DC) + b"\x52\xb9" + struct.pack(">I", count) + b"\x4a\x78\x6d\x1c"
    code = jsr(0x9A52) + loop + bytes([0x66, (-(len(loop) + 2)) & 0xFF]) + RTS

    def vpatch(c):
        def f(m):
            m.put(TRAMP, code if c == "until_clear" else
                  jsr(0x9A52) + b"".join([jsr(0x81DC)] * 4) + RTS)
            m.put(count, bytes(4))
            m.pb(0x6CA0, 1)
            m.put(0x6C7C, bytes([0, 5, 0, 0]) if c != "time_up" else bytes(4))
            m.pb(0x6C81, 0 if c == "time_up" else 0x31)
            m.pb(0x6C80, 0 if c == "clock_stopped" else 0xFF)
            m.put(0x8250, RTS)
        return f
    w = windows + [(0x8250, 0x8252)]
    cases = ["until_clear", "clock_stopped", "time_up", "four_vbls"]
    for c, (_, out) in zip(cases, call(a, ram, TRAMP, w, [vpatch(x) for x in cases])):
        yield {"kind": "code_timer", "case": c,
               "vbls_to_clear": struct.unpack_from(">I", out[1].m, count - TRAMP)[0]
               if c == "until_clear" else None,
               "out": codes(out[0])}

    # $9c52: the mark spawner, with nothing showing and its delay at zero.
    def mpatch(c):
        def f(m):
            m.put(TRAMP, jsr(0x9C52) + RTS)
            m.pb(0x6CA0, c["mode"])
            m.pw(0x6C9E, c["stage"])
            m.pb(0x6E16, 0)
            m.pb(0x6E17, 0)
            m.pw(0x6E38, 0)
            m.pw(0x6E3A, 0)
            m.pw(0x6E3C, 1)             # the ordinary game's countdown ends now
            m.pb(0x6C5D, c["rng"])
            m.pb(0x6AB5, 0)
            for i in range(32):
                m.put(0x759E + 8 * i, b"\x00\x01\x00\x07")
        return f
    cases = [{"mode": 1, "stage": s, "rng": r} for s in (0, 1, 2) for r in range(8)]
    cases += [{"mode": 2, "stage": 0, "rng": r} for r in (0, 5)]
    for c, (_, out) in run(0x9C52, cases, mpatch):
        m = out[0]
        yield {"kind": "mark", "in": c,
               "out": {"mark": m.b(0x6E16) != 0, "item": m.b(0x6E17) != 0,
                       "cell": m.w(0x6E36), "code": m.w(0x6E3A), "frames": m.w(0x6E38),
                       "rng": m.b(0x6C5D),
                       "countdown": m.w(0x6E3C),
                       "far_flagged": [i for i in range(16) if m.w(0x759E + 8 * i + 2) & 0x80],
                       "near_flagged": [i for i in range(16) if m.w(0x761E + 8 * i + 2) & 0x80]}}

    # A disc reaching a marked cell that holds 7, as training's arena does.
    def cpatch(c):
        routine, cell, x = ((0x9F5E, 0x759E, 0x14), (0xA24C, 0x761E, 0x14))[c["bank"] == "near"]
        code = lea_a5(disc) + bytes.fromhex("303c0014323c0040") + jsr(routine) + RTS

        def f(m):
            m.put(TRAMP, code)
            m.put(disc, bytes(0x42))
            m.pw(disc + 0x16, 1)
            m.pw(cell, 1)
            m.pw(cell + 2, c["hp"])
            for base in (0x6D1C, 0x6D9A):
                m.pw(base, 4)
                m.pw(base + 2, 1000)
                m.pw(base + 4, 0)
            m.pw(0x6E3A, 10)
            m.pb(0x6CA0, c["mode"])
            m.pw(0x6D12, 0)
            m.pw(0x6D92, 0)
        return f
    cases = [{"bank": b, "mode": md, "hp": h}
             for b in ("far", "near") for md in (1,) for h in (0x87, 0x07)]
    for c, (_, out) in run(None, cases, cpatch):
        m = out[0]
        cell = 0x759E if c["bank"] == "far" else 0x761E
        yield {"kind": "mark_claim", "in": c,
               "out": dict(codes(m), score=[m.w(0x6D12), m.w(0x6D92)],
                           cell=[m.w(cell), m.w(cell + 2)], mark_code=m.w(0x6E3A))}

    # $11096: player 1's racket return, from past the reach test.
    def rpatch(c):
        def f(m):
            m.put(TRAMP, lea_a5(disc) + jsr(0x11096) + RTS)
            m.put(disc, bytes(0x42))
            m.pb(disc + 0x11, c["owner"])
            m.pw(disc + 0x0A, -3)
            m.pb(0x6CA0, c["mode"])
            m.pw(0x6C9E, c["stage"])
            m.pw(0x6D12, 0x0009)
            m.pw(0x6D92, 0)
            for x in (0x6D0A, 0x6D8A):
                m.pw(x, 1)
            for x in (0x6D0C, 0x6D8C):
                m.pw(x, 3)
        return f
    cases = [{"mode": md, "stage": s, "owner": o}
             for md in (0, 1, 2, 3, 4) for s in (0, 1, 2) for o in (0, 0xFF)]
    for c, (_, out) in run(0x11096, cases, rpatch):
        m = out[0]
        yield {"kind": "racket", "in": c,
               "out": {"score": [m.w(0x6D12), m.w(0x6D92)], "owner": out[1].b(disc + 0x11),
                       "discs_out": [m.w(0x6D0A), m.w(0x6D8A)],
                       "disc_cap": [m.w(0x6D0C), m.w(0x6D8C)]}}


# ---- a whole training session --------------------------------------------
SCRIPT_SEED, SCRIPT_END, RUN_FRAMES = 64, 9500, 9500


def training_script():
    """Random joystick input, chosen among seeds 0..79 as one that hits a mark
    in stage 1 and returns the opponent's disc in stage 3."""
    r = random.Random(SCRIPT_SEED)
    lines, f = [], 80
    while f < SCRIPT_END:
        j = r.choice([0, 0, 1, 2, 4, 8, 0x80, 0x81, 0x82, 0x84, 0x88, 0x80, 0x89, 0x85])
        lines.append("j %d %02x 00" % (f, j))
        f += r.randint(3, 25)
    return "\n".join(lines) + "\n"


PROBES = (  # name, pc, window
    ("claim", 0x9FB6, (0x6C9E, 0x6CA0)),
    ("claimed", 0x9FE0, (0x6D1C, 0x6D22)),
    ("racket_point", 0x110D6, (0x6C9E, 0x6CA0)),
    ("p1_hit", 0x1116E, (0x6D16, 0x6D18)),
    ("p1_hit_done", 0x111CE, (0x6D16, 0x6D18)),
    ("added_word", 0x117B2, (0x6D14, 0x6D16)),
    ("rating_written", 0x117C4, (0x6C9E, 0x6CA0)),
)


def training_run(a, script_path, path):
    with tempfile.TemporaryDirectory() as tmp:
        trace, probes = os.path.join(tmp, "t"), os.path.join(tmp, "p")
        cmd = [a.oracle, *LEGACY, "--seed", a.training_seed, "--script", script_path,
               "--frames", str(RUN_FRAMES), "--permissive", "--trace", trace,
               "--watch", "0x6d14", "0x6d16", "--probe-out", probes]
        for _, pc, (lo, hi) in PROBES:
            cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
        p = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
        assert p.returncode == 0, p.stderr[-500:]
        out = []
        for line in p.stderr.splitlines():
            if line.startswith("watch frame"):
                w = line.split()
                out.append({"kind": "write_6d14", "frame": int(w[2]), "pc": w[4],
                            "value": w[-1]})
        names = {pc: name for name, pc, _ in PROBES}
        for line in open(probes):
            h = json.loads(line)
            mem = bytes.fromhex(h["mem"])
            out.append({"kind": names[h["pc"]], "frame": h["frame"],
                        "words": list(struct.unpack(">%dH" % (len(mem) // 2), mem))})
        prev = None
        for line in open(trace):
            f = json.loads(line)
            cur = {"opp": f["opp_6c60"], "mode": f["mode_6ca0"], "score": f["score"],
                   "finished": f["finished"], "time_up": f["time_up"],
                   "energy": [x["energy"] for x in f["player"]]}
            if cur != prev:
                out.append(dict({"kind": "state", "frame": f["frame"], "clock": f["clock"],
                                 "states": [x["state"] for x in f["player"]]}, **cur))
            prev = cur
    out.sort(key=lambda r: r["frame"])
    write(path, out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--training-seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", default="tests/fixtures")
    a = ap.parse_args()
    ram = open(a.seed, "rb").read()
    out = lambda n: os.path.join(a.out, n)
    write(out("modes.ndjson"),
          list(data_records(ram)) + list(choice_records(a, ram))
          + list(two_player_records(a, ram))
          + list(strength_records(a, ram)) + list(progress_records(a, ram))
          + list(training_records(a, ram)))
    open(out("modes_training.script"), "w").write(training_script())
    training_run(a, out("modes_training.script"), out("modes_training.ndjson"))


if __name__ == "__main__":
    main()
