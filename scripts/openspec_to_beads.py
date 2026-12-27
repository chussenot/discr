#!/usr/bin/env python3
"""Mirror the OpenSpec task groups into Beads.

OpenSpec is the source of truth; this only creates the execution graph. Each
`## N. Title` group in `openspec/changes/<change>/tasks.md` becomes one bead:

    top epic
      milestone epic            (MILESTONES below)
        change epic             one per OpenSpec change
          task group bead       one per `## N.` heading

A group's three header lines are read as written:

    Implements: <capability> / "<Requirement>" [; ...]
    Depends on: none | 2, 3 | other-change#4 | other-change (all of it)
    Validation: <commands>

Dependencies become blocking edges, so `bd ready` never offers a group whose
prerequisites are open. Re-running is safe: beads are found again by their
external reference (`openspec:<change>#<group>`) and only missing ones are
created.

    python3 scripts/openspec_to_beads.py --dry-run
    python3 scripts/openspec_to_beads.py
    python3 scripts/openspec_to_beads.py --matrix reports/traceability.md
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHANGES = ROOT / "openspec" / "changes"
ARCHIVE = CHANGES / "archive"


def change_dir(change):
    """Where a change lives: active, or archived as `archive/<date>-<name>`."""
    live = CHANGES / change
    if live.is_dir():
        return live
    found = sorted(ARCHIVE.glob("????-??-??-%s" % change)) if ARCHIVE.is_dir() else []
    if len(found) != 1:
        sys.exit("change %s: %d archive directories" % (change, len(found)))
    return found[0]


def change_path(change):
    """The change's directory relative to the repository root."""
    return change_dir(change).relative_to(ROOT).as_posix()

TOP = ("openspec:root", "DISC: faithful Rust recreation of the 1990 original")
MILESTONES = [
    ("M1", "Deterministic core: nothing fed from traces",
     ["live-opponent-animation", "main-loop-pacing"]),
    ("M2", "Complete match simulation",
     ["player-one-offense", "falling-and-floor-loss", "round-rules", "bonus-system"]),
    ("M3", "Faithful graphics",
     ["offline-asset-pipeline", "faithful-arena-rendering"]),
    ("M4", "A whole playable match",
     ["match-hud-and-screens", "input-devices"]),
    ("M5", "Opponents, modes and progression",
     ["game-modes-and-progression"]),
    ("M6", "Audio and polish",
     ["original-audio"]),
]

GROUP = re.compile(r"^## (\d+)\. (.+)$")
FIELD = re.compile(r"^(Implements|Depends on|Validation):\s*(.*)$")
TASK = re.compile(r"^- \[[ xX]\] (.+)$")
CROSS = re.compile(r"([a-z][a-z0-9-]+)#(\d+)")


def parse(change):
    """The task groups of one change, in file order."""
    groups, cur = [], None
    for line in (change_dir(change) / "tasks.md").read_text().splitlines():
        m = GROUP.match(line)
        if m:
            cur = {"change": change, "n": int(m[1]), "title": m[2].strip(),
                   "Implements": "", "Depends on": "", "Validation": "", "tasks": []}
            groups.append(cur)
            continue
        if cur is None:
            continue
        m = FIELD.match(line)
        if m:
            cur[m[1]] = m[2].strip()
            continue
        m = TASK.match(line)
        if m:
            cur["tasks"].append(m[1].strip())
    return groups


def deps_of(group, known):
    """`(change, n)` pairs this group waits for. Unknown targets are errors.

    `other-change#4` is one group; a bare `other-change` is all of its groups.
    """
    text = group["Depends on"]
    out, errors = [], []
    for change, n in CROSS.findall(text):
        key = (change, int(n))
        (out if key in known else errors).append(key)
    rest = CROSS.sub(" ", text)
    for change in sorted({c for c, _ in known}, key=len, reverse=True):
        if re.search(r"(?<![a-z0-9-])%s(?![a-z0-9-])" % re.escape(change), rest):
            rest = rest.replace(change, " ")
            if change != group["change"]:
                out += sorted(k for k in known if k[0] == change)
    for n in re.findall(r"\b(\d+)\b", rest):
        key = (group["change"], int(n))
        (out if key in known else errors).append(key)
    return sorted(set(out)), errors


def ref(change, n=None):
    return "openspec:%s" % change if n is None else "openspec:%s#%d" % (change, n)


def bd(*args, check=True):
    r = subprocess.run(["bd", "-C", str(ROOT), *args], capture_output=True, text=True)
    if check and r.returncode:
        sys.exit("bd %s\n%s%s" % (" ".join(args), r.stdout, r.stderr))
    return r.stdout


def existing():
    out = bd("list", "--all", "--limit", "0", "--json")
    return {i["external_ref"]: i for i in json.loads(out[out.index("["):])
            if i.get("external_ref")}


def describe(group):
    spec_dir = change_path(group["change"])
    lines = [
        "OpenSpec change: %s (%s/tasks.md, group %d)" % (group["change"], spec_dir, group["n"]),
        "Implements: %s" % (group["Implements"] or "(prerequisite)"),
        "Design: %s/design.md" % spec_dir,
        "",
        "Tasks:",
    ]
    lines += ["- %s" % t for t in group["tasks"]]
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--matrix", help="write the traceability matrix to this file")
    a = ap.parse_args()

    on_disk = sorted(
        [p.name for p in CHANGES.iterdir() if p.is_dir() and (p / "tasks.md").exists()]
        + [p.name[11:] for p in (ARCHIVE.iterdir() if ARCHIVE.is_dir() else [])
           if p.is_dir() and (p / "tasks.md").exists()])
    planned = [c for _, _, cs in MILESTONES for c in cs]
    if sorted(planned) != on_disk:
        sys.exit("MILESTONES and openspec/changes disagree:\n  planned %s\n  on disk %s"
                 % (sorted(planned), on_disk))

    groups = {c: parse(c) for c in planned}
    known = {(g["change"], g["n"]) for gs in groups.values() for g in gs}
    edges, bad = [], []
    for gs in groups.values():
        for g in gs:
            if g["title"].endswith("(dropped)"):
                # Dropped by an owner decision recorded in the change: nothing to do.
                continue
            if not g["tasks"]:
                bad.append("%s#%d has no tasks" % (g["change"], g["n"]))
            if not g["Validation"]:
                bad.append("%s#%d has no Validation line" % (g["change"], g["n"]))
            deps, errors = deps_of(g, known)
            bad += ["%s#%d depends on missing %s#%d" % (g["change"], g["n"], *e) for e in errors]
            edges += [((g["change"], g["n"]), d) for d in deps]
    if bad:
        sys.exit("\n".join(bad))

    # A cycle here would deadlock `bd ready`; refuse before creating anything.
    waits = {}
    for a_, b_ in edges:
        waits.setdefault(a_, set()).add(b_)
    state = {}

    def visit(k, path):
        if state.get(k) == 1:
            sys.exit("dependency cycle: %s" % " -> ".join("%s#%d" % p for p in path + [k]))
        if state.get(k) == 2:
            return
        state[k] = 1
        for d in waits.get(k, ()):
            visit(d, path + [k])
        state[k] = 2

    for k in sorted(known):
        visit(k, [])

    # Keep only the edges that say something: `a` need not wait for `c`
    # directly when it already waits for `b` and `b` waits for `c`.
    def reaches(src, dst, skip):
        todo, seen = [d for d in waits.get(src, ()) if (src, d) != skip], set()
        while todo:
            k = todo.pop()
            if k == dst:
                return True
            if k not in seen:
                seen.add(k)
                todo += waits.get(k, ())
        return False

    for waiter, blocker in sorted(edges):
        if reaches(waiter, blocker, (waiter, blocker)):
            waits[waiter].discard(blocker)
    edges = sorted((w, b) for w, bs in waits.items() for b in bs)

    print("%d changes, %d task groups, %d blocking edges" % (len(planned), len(known), len(edges)))
    if a.dry_run:
        for c in planned:
            for g in groups[c]:
                d = ", ".join("%s#%d" % x for x in waits.get((c, g["n"]), ())) or "-"
                print("  %-28s %d. %-52s waits for %s" % (c, g["n"], g["title"][:52], d))
        return

    have = existing()

    def ensure(key, title, kind, parent=None, extra=()):
        if key in have:
            return have[key]["id"]
        args = ["create", title, "-t", kind, "--external-ref", key, "--silent", *extra]
        if parent:
            args += ["--parent", parent]
        new = bd(*args).strip().splitlines()[-1].strip()
        have[key] = {"id": new}
        return new

    top = ensure(TOP[0], TOP[1], "epic", extra=[
        "-p", "0", "-d",
        "Source of truth: openspec/ (specs and changes). Audit: reports/audit-2026-12.md. "
        "This epic and its children are generated by scripts/openspec_to_beads.py."])
    ids = {}
    for m, m_title, changes in MILESTONES:
        mid = ensure("openspec:%s" % m, "%s: %s" % (m, m_title), "epic", top, ["-p", "1"])
        for c in changes:
            cid = ensure(ref(c), "%s (OpenSpec change)" % c, "epic", mid, [
                "-p", "1", "--spec-id", change_path(c),
                "-d", "%s/proposal.md" % change_path(c)])
            for g in groups[c]:
                ids[(c, g["n"])] = ensure(ref(c, g["n"]), "%s: %s" % (c, g["title"]), "task", cid, [
                    "-p", "2", "--spec-id", "%s/tasks.md#%d" % (change_path(c), g["n"]),
                    "-d", describe(g),
                    "--acceptance", "Implements %s. Validation: %s"
                    % (g["Implements"] or "(prerequisite)", g["Validation"])])
    for waiter, blocker in edges:
        bd("dep", "add", ids[waiter], ids[blocker], check=False)
    print("top epic %s; %d task-group beads" % (top, len(ids)))

    if a.matrix:
        rows = ["# OpenSpec to Beads traceability", "",
                "Generated by `scripts/openspec_to_beads.py --matrix`. Do not edit.", "",
                "| Milestone | Change | Group | Bead | Implements | Waits for | Validation |",
                "| --- | --- | --- | --- | --- | --- | --- |"]
        for m, _, changes in MILESTONES:
            for c in changes:
                for g in groups[c]:
                    key = (c, g["n"])
                    w = ", ".join(sorted(ids[d] for d in waits.get(key, ()))) or "-"
                    rows.append("| %s | `%s` | %d. %s | `%s` | %s | %s | %s |" % (
                        m, c, g["n"], g["title"], ids[key],
                        g["Implements"].replace("|", "/") or "(prerequisite)", w,
                        g["Validation"].replace("|", "/")))
        pathlib.Path(a.matrix).write_text("\n".join(rows) + "\n")
        print("wrote %s" % a.matrix)


if __name__ == "__main__":
    main()
