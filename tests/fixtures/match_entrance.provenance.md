# match_entrance.ndjson -- provenance

round-rules 1.4. Command: see `match_setup.provenance.md`.
sha256 `56e31c678800c7894467a7f022eced1977eb19bd685811c9c1f5621ca1aece31`. Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`,
resumed at `$963e` with opponent 15, player 1 holding right from frame 40,
`--permissive` (palette reads).

| row | event |
| --- | --- |
| 0..38 | the seed's old state, then the floor fade inside setup |
| 39 | both fighters at x 159, y 18 / 54, state `$1c`; clock 5:00, running |
| 86 | x first moves |
| 115 | state 0 at x 117: control |
| 116 | the held direction takes effect (state 2); player 2's AI also acts |

**Oracle only.** It runs one main-loop pass per VBL.

## Regenerated (bd discr-1e1.2.3.7)

The script no longer wrote the committed bytes because the oracle's trace had
grown since the recording: `grid` has 17 pairs and `banks` 33 (the 17th entry
of a tile bank, `fix(core)` d132b97), and the columns `barrier_6e17`,
`pos_6e36`, `life_6e38` and, in some, `pass_joy2` were added. Every value the
older file held is unchanged, row for row.
