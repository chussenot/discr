# match_end.ndjson -- provenance

round-rules 1.3. Command: see `match_setup.provenance.md`.
sha256 `46a50cdc04e14df51ca6ff6e358e8cbcc31e1a8fe9f2c9babd3b9ba0b8d9ae66`. Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

* **`block`**: one `--call` of the end block at `$9746` on a chosen state.
  Stubs over the two places it jumps to (`$9698`, loop again; `$97ea`,
  leave) record which was taken. `score` is the raw word per side (tens byte,
  ones byte). Flag pairs are `[+$0c lost, +$0d won]`.
* **`run`**: whole runs from the seed with the clock, scores or mode patched,
  or with keys scripted (`$01` escape, `$19` P). Only the rows where the
  match record changes are kept. The clock is patched to 0:01 for the time-up
  runs. The training run patches only the mode byte into a challenge snapshot.
* **Oracle only.** One Hatari check, kept here as numbers and not as a file:
  `scenarios/match_exit.yaml` (idle challenge match from a savestate at 4:58,
  opponent 15, caps 0 and 4) saw `$6c83` go to 1 from `$10abe` at VBL 19904,
  to 2 from `$c3b6` at VBL 20077, and `$6c4a` cleared from `$97f4` at VBL
  20097: 20 VBLs after the second sequence, as in the oracle (906 -> 926).
  The clock read 4:46 afterwards, 12 s after 4:58. The scores differ from the
  oracle's run (0-4 against 0-6): the two are different games.
