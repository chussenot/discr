"""The colours of a video frame, from `disc-oracle --palette-out`.

The oracle writes one line per video frame: the sixteen palette registers as
display line 0 shows them and every later write with the line it happened on
(VBL handler, fades, and the two Timer B bands; oracle/README.md).  Nothing
here knows what the game is meant to write: these are the program's writes.

A picture finished at $9700 during video frame N is on screen from frame
N + 1 ($9702 swaps the buffers; the video chip takes the new base at the next
VBL), so its colours are `shown(frames, N)`.
"""
import hashlib, json

# The bits of a colour word the ST keeps.
COLOUR_BITS = 0x0777


def load(path):
    """{video frame: record} of a --palette-out file."""
    out = {}
    with open(path) as f:
        for line in f:
            r = json.loads(line)
            out[r["frame"]] = r
    return out


def lines(record):
    """The sixteen colours of each of the 200 lines of one video frame."""
    colours = list(record["colours"])
    changes = sorted(record["changes"], key=lambda c: c[0])
    out, at = [], 0
    for line in range(200):
        while at < len(changes) and changes[at][0] <= line:
            _, reg, value = changes[at]
            colours[reg] = value
            at += 1
        out.append([c & COLOUR_BITS for c in colours])
    return out


def sha(table):
    """SHA-256 over the lines' colours as big-endian words."""
    return hashlib.sha256(b"".join(c.to_bytes(2, "big") for line in table
                                   for c in line)).hexdigest()


def shown(frames, presented):
    """The lines under a picture presented ($9700) during frame `presented`."""
    return lines(frames[presented + 1])
