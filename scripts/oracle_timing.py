"""Which CPU time `disc-oracle` counts, for every script that runs it.

The recordings under tests/fixtures (and the local reference pictures) were
made under the oracle's earlier timing, and stay reproducible: whatever makes
or checks one passes LEGACY.  Its game rules are the original's; its schedule
of long iterations is not a real ST's.  Comparisons with Hatari pass ST.
See reports/main-loop-pacing.md section 7 and oracle/README.md.
"""
LEGACY = ("--timing", "legacy")
ST = ("--timing", "st")


def add_argument(parser):
    """`--timing`, for a capture recipe that makes both recordings.  The default
    is `legacy`, what the committed fixtures without `_st` were made under."""
    parser.add_argument("--timing", choices=("legacy", "st"), default="legacy")


def flags(name):
    # Not `LEGACY`, which scripts/st_record.py rebinds.
    return ST if name == "st" else ("--timing", "legacy")
