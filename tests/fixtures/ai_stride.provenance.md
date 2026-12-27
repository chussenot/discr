# ai_stride.ndjson -- provenance

openspec `main-loop-pacing` task 1.2 (bd discr-1e1.1.2.1). 1,934 calls of the
opponent AI `$d2cc` with the stride `$6ab5` each of its draws read, recorded on
the Musashi oracle. Format: the docstring of `scripts/pacing_probe.py`.

    python3 scripts/pacing_probe.py --seed seeds/match_challenge.seed \
        --out tests/fixtures/ai_stride.ndjson

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **sha256** of the fixture:
  `e0e7ac05077fab170f74174fecee3146da251424e76841ccfd7c150f42cdfe6f`.
* **Runs**: `idle` (no input) and `rand3` (random joystick, fixed Python seed),
  every call; then 54 runs over the 18 rule tables with patched states
  (`ai_calls.scenario`), 34,516 calls in all, of which only those that cross a
  VBL or are the first to reach a draw site are kept from the table runs.
* **What it shows**: 135,166 draws; 135,162 read the low byte of the `$6ab4`
  the trace row samples. The other 4 belong to the 2 calls that spun in `$da0e`
  until a VBL changed the stride.
* **Oracle only.** Not compared with Hatari.
