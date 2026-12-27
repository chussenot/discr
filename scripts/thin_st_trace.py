#!/usr/bin/env python3
"""Drop the columns no replay reads (`state_sha256`, the discs' `sx`/`sy`) from
a full oracle trace, keeping every row.

    python3 scripts/thin_st_trace.py IN.ndjson OUT.ndjson
"""
import json, sys

with open(sys.argv[1]) as src, open(sys.argv[2], "w") as out:
    for line in src:
        row = json.loads(line)
        row.pop("state_sha256", None)
        for disc in row["disc"]:
            disc.pop("sx", None)
            disc.pop("sy", None)
        out.write(json.dumps(row, separators=(",", ":")) + "\n")
