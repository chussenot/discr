# match_setup.ndjson -- provenance

round-rules 1.3 and 1.4.

    python3 scripts/match_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

(writes all four `match_{setup,clock,end,entrance}` fixtures).
sha256 `64ff6e5f680a4fd5501843a0427cf7b8b754eb66434256af6f3370b3d4f28973`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **`setup` records**: the original setup chain (`$116ac`, then the calls of
  `$9628` without the screen and file loaders) run with `--call` on a state
  whose floors, discs, scores, clock and flags were filled with junk first.
  Cases: mode 2 with opponents 1..18; opponent 15 with player 1's strength
  value at and below every threshold of `$11542`; mode 1 (training); mode 0
  (two players). The one change to the code is that `$9eda`
  (`jsr $121d0`, floor drawing, which never returns with interrupts masked)
  is replaced by NOPs.
* **`far` / `near`**: the 16 cells `$9e92` writes from `$759e` and from
  `$761e`, stride 8, as `[type, hp]`: 8 hit tiles then 8 walkable ones.
* **`entrance` records**: whole-machine runs resumed at `$963e` (the
  interrupted PC on the seed's stack is replaced), `--permissive` because the
  palette fade reads the palette registers. `control_frame` is the first row
  after player 1 leaves state `$1c`.
* **Oracle only**, not compared with Hatari.
