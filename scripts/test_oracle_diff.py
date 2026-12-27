"""Tests of oracle_diff.py itself, on synthetic traces: no emulator, no seed.

    mise run tools-check
"""
import contextlib, hashlib, io, json, os, sys, tempfile, unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import oracle_diff as od   # noqa: E402

LISTED = 0x70b8            # in the ignore list
UNLISTED = 0x6ca2          # player 1's x
BASE = 1000                # $6ab4 of the seed
FRAMES = 10


class Differ(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = d.name
        self.seed = self.path("seed")
        with open(self.seed, "wb") as f:
            f.write(b"seed")

    def path(self, name):
        return os.path.join(self.dir, name)

    def run_differ(self, changes=(), long_at=(4,), strict=False, min_agree=8):
        """`changes` is [(trace frame, address)] where Hatari differs from the
        oracle.  `long_at` are the first frames of the two-frame iterations."""
        second = {f + 1 for f in long_at}
        recs = [{"vbl_6ab4": BASE + i, "outer": 0 if i in second else 1,
                 "pc": 0x8198, "sr": 0, "mem": "00" * (od.WIN_HI - od.WIN_LO)}
                for i in range(FRAMES + 1)]
        snaps = []
        for i in range(FRAMES):
            mem = dict.fromkeys(range(od.WIN_LO, od.WIN_HI), 0)
            for f, x in changes:
                if f == i:
                    mem[x] = 1
            snaps.append((BASE + i, mem))
        meta = {"vbl_counter_6ab4": BASE,
                "sha256": hashlib.sha256(b"seed").hexdigest()}
        od.save_reference(self.path("ref.json"), meta, 1.0, snaps, [])
        argv = ["--cache", self.path("ref.json"), "--seed", self.seed,
                "--script", self.path("idle.script"), "--frames", str(FRAMES),
                "--min-agree", str(min_agree)] + (["--strict"] if strict else [])
        out = io.StringIO()
        with mock.patch.object(od, "oracle_side", lambda *a: (recs, 1.0)), \
                mock.patch.object(od, "load_scenario", lambda p: {}), \
                contextlib.redirect_stdout(out):
            rc = od.main(argv)
        return rc, out.getvalue()

    def test_identical(self):
        rc, out = self.run_differ(min_agree=FRAMES)
        self.assertEqual(rc, 0, out)
        self.assertIn("ignored 0 byte(s) in 0 frame(s)", out)

    def test_listed_byte_in_a_long_iteration_is_ignored_and_counted(self):
        # both frames of the iteration that starts in record 4
        rc, out = self.run_differ([(4, LISTED), (4, LISTED + 1), (5, LISTED)],
                                  min_agree=FRAMES)
        self.assertEqual(rc, 0, out)
        self.assertIn("ignored 3 byte(s) in 2 frame(s)", out)
        self.assertIn("frames compared 10, agreeing 10, differing 0", out)

    def test_listed_byte_in_a_one_frame_iteration_fails(self):
        for frame in (3, 6, 9):
            # even past --min-agree
            rc, out = self.run_differ([(frame, LISTED)], min_agree=1)
            self.assertEqual(rc, 1, out)
            self.assertIn("outside a long iteration", out)
            self.assertIn("ignored 0 byte(s)", out)

    def test_unlisted_byte_fails_even_in_a_long_iteration(self):
        rc, out = self.run_differ([(4, UNLISTED), (4, LISTED)])
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL: only 4 frames agreed", out)
        self.assertIn("ignored 1 byte(s) in 1 frame(s)", out)

    def test_the_list_is_the_ranges_the_owner_agreed_to(self):
        agreed = [(0x70b8, 2), (0x70d6, 2), (0x70f4, 2), (0x70fa, 2),
                  (0x733a, 1), (0x6e64, 2), (0x6f2a, 2), (0x6e6e, 2),
                  (0x707c, 2), (0x7082, 2)]
        bytes_ = {lo + i for lo, n in agreed for i in range(n)}
        path = os.path.join(os.path.dirname(os.path.abspath(od.__file__)),
                            "oracle_diff_ignore.json")
        with open(path) as f:
            ranges = json.load(f)["ranges"]
        self.assertEqual({int(r["lo"], 16) + i for r in ranges
                          for i in range(r["len"])}, bytes_)
        rc, out = self.run_differ([(4, x) for x in bytes_], min_agree=FRAMES)
        self.assertEqual(rc, 0, out)
        self.assertIn(f"ignored {len(bytes_)} byte(s) in 1 frame(s)", out)
        for x in bytes_:        # the neighbours are compared, and so are
            rc, out = self.run_differ([(3, x)], min_agree=1)    # these
            self.assertEqual(rc, 1, out)
            for y in {x - 1, x + 1} - bytes_:
                rc, out = self.run_differ([(4, y)])
                self.assertEqual(rc, 1, out)

    def test_strict_ignores_nothing(self):
        for x in (LISTED, UNLISTED):
            rc, out = self.run_differ([(4, x)], strict=True)
            self.assertEqual(rc, 1, out)
            self.assertIn("FAIL: only 4 frames agreed", out)
            self.assertIn("ignored 0 byte(s)", out)

    def test_reference_without_arrivals_is_refused(self):
        with open(self.path("old.json"), "w") as f:
            json.dump({"meta": {}, "secs": 1.0, "snaps": []}, f)
        with self.assertRaises(SystemExit) as e:
            od.load_reference(self.path("old.json"), "sweep")
        self.assertIn("--refresh", str(e.exception))
        od.load_reference(self.path("old.json"), None)     # idle needs none

    def test_each_report_becomes_a_script_line_with_its_cycle(self):
        # press at frame 2; the game clears the fire bit at frame 3; the
        # release arrives at frame 4 and shows as no change
        joy = [0, 0, 0x88, 0x08, 0x08, 0x08]
        snaps = [(BASE + 1 + i, {0x6c58: j}) for i, j in enumerate(joy)]
        ch = od.script_from_trace(snaps, BASE, self.path("s"),
                                  [(5000, BASE + 3, 0x88), (7000, BASE + 5, 0x08)])
        self.assertEqual(ch, [(2, 0x88, 0, 5000 - od.ARRIVAL_OFFSET),
                              (4, 0x08, 0, 7000 - od.ARRIVAL_OFFSET)])
        with open(self.path("s")) as f:
            self.assertIn("j 2 88 00 %d" % ch[0][3], f.read())

    def test_a_change_no_report_explains_is_refused(self):
        snaps = [(BASE + 1 + i, {0x6c58: 8 if i >= 2 else 0}) for i in range(4)]
        with self.assertRaises(SystemExit):
            od.script_from_trace(snaps, BASE, self.path("s"), [])

    def test_reference_without_report_bytes_is_refused(self):
        with open(self.path("old.json"), "w") as f:
            json.dump({"meta": {}, "secs": 1.0, "snaps": [], "ikbd": [[1, 2]]}, f)
        with self.assertRaises(SystemExit):
            od.load_reference(self.path("old.json"), "sweep")


if __name__ == "__main__":
    unittest.main()
