# match_hits.ndjson -- provenance

round-rules 3.2 (bd discr-1e1.2.3.3). Command: see `match_setup.provenance.md`
(the same script writes this file).
sha256 `6cbe21026a463cd691d9152ebc65ffe131e4db3daff3c84386724b7324857884`. Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

* **`hit`**: one `--call` of a side's body hit from the instruction after the
  box test (`$1116e` player 1, `$c9a6` player 2) with a disc of damage 3 in
  `a5`, outbound (`dir_kind` 1). `shield` is bonus code 4 on the struck side.
  Both score words start at `0x0009`, so a point shows the carry into the
  tens byte. `lost` is `+$0c` after the call.
* **`wall`**: one `--call` of the disc loop's wall code at `$a5b4`, with an
  RTS written over `$a640`, on a live disc past the far (`z` 80) or near
  (`z` -1) bound whose owner byte is the one that transfers. Both ledgers
  start at 2 out of a cap of 3, listed player 1 first. Mode 3 is tournament.

What it shows: a hit scores for the other side even under a shield; energy
taken to exactly 0 does not set the lost flag, only below 0 does; in mode 1
(training) neither wall changes the owner or the ledgers, and the disc still
turns round.

The score of a destroyed tile is in `match_tiles.ndjson`.

**Oracle only**, not compared with Hatari.
