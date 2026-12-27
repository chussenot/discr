# p1_throw_st, p1_catch_st, p1_run_st -- provenance

bd discr-1e1.1.2.20. The counterparts under ST timing of `p1_throw.ndjson`,
`p1_catch.ndjson` and `p1_run.ndjson`.

    python3 scripts/p1_st.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, unpatched.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`). Oracle
  only, not compared with Hatari.
* The scripts are in `scripts/p1_st.py`. The legacy ones earn player 1 nothing
  here (it is out by frame 282). The shared programme was found by evolving
  random ones until player 1 held a disc cap of 3 (frame 265), each run's
  continuation by searching random ones; the running throws are one left and one
  right walk with the stick replaced between press and release, as in the legacy
  recipe.
* Columns as in the legacy files, plus `pass_read` where the trace has it: the
  replay takes it (`oracle/README.md`).

| file | rows | windows (frames, one run each) | sha256 |
|---|---|---|---|
| `p1_throw_st` | 223 | 275-370, 275-340, 275-335 | `ae1b9cbaf52e4c36f794b7aef1e776ea4ba60f5f3adcdb9d828683f493297a16` |
| `p1_catch_st` | 342 | 275-400 and 510-535 (one run), 263-390, 399-460 | `f0d4aa6102c553d962a38d83d3fb49df038c99496e85c79e08a7ecfcd1a07878` |
| `p1_run_st` | 753 | three left walks 275-375, three right 275-376, 275-341, 269-345 | `0a199f6e5313fb7e467815ef644e67634b081c3e3c9ba2c9a9b1e8629fd75206` |

## What they show (rows: the release or event frame)

* **Throws**: standing throws left (state 15, frame 356, `vx` -1), right (16,
  323, `vx` +1) and up (16, 321, `vy` -5).
* **Catches**: states 18, 19 and 27 catch (305, 523, 338, 378); commits
  (311, 529, 344); misses in 18 (315) and 19 (447); an own disc knocks player 1
  down with its energy unchanged (382).
* **Running throws**: after a left walk (entry 343, release 371) right `+2,0`,
  up-left `-2,-5`, none `0,0`; after a right walk (344, 372) right `+2,0`, up
  `0,-5`, left `-2,0`; from a walk with no room, states 15 (337) and 16 (333).

`crates/disc-core/tests/p1_st.rs` computes player 1 and its discs over every
window and asserts exactly these events, so a recording that loses one fails.
The full runs, everything computed including player 2
(`tracecheck --computed-opponent`, with `rally.ai.json`), agree to their last
row; they are not committed, for size.
