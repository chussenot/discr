# Seed provenance

Seed binaries are derived from the disk image and are gitignored; this file records where each one came from so a result can be traced back to a frame-exact origin.

A relayed seed is only listed once `scripts/seed_verify.sh` has confirmed it: both emulators identical at frame 0 and agreeing for a short differential run.

| seed | sha256 | $6ab4 | parent | programme | frame | parent validated to |
|---|---|---|---|---|---|---|
| `rally_f100.seed` | `f256ebf6a1eba811` | 7058 | `diff.seed` | rightfire | 100 | 116 |
| `rally_f100.seed` (2026-12-27) | `061ded425929d8e8` | 7332 | `diff.seed` `bcaa76f7` | rightfire | 100 | 346 |
| ~~`quiet_f100.seed`~~ REJECTED | `2f39c96e789b741f` | 7053 | `diff.seed` | rightpause | 100 | 109 |

## Rejected seeds

`quiet_f100.seed` (rightpause frame 100) did **not** verify and must not be used. Hatari dropped a frame inside the ~5-frame gap between minting and the start of the reference trace -- the gap is the cost of the 1 MB `savebin` and is not under our control -- so the two sides start one frame apart. Oracle frame 4 matches Hatari trace 0 to within 5 bytes (the per-frame counters) while frame 5 differs in 70; per the tier-2 finding, once they are off by one they part.

Its **Hatari reference is still ground truth** and is used as such: states 11 and 19 were read from it directly. What is unusable is the seed as an oracle starting point.
| `rally_f100.seed` | `bb3cf70118694674` | 7057 | `diff.seed` | rightfire | 100 | 116 |

## Menu seeds (captured directly from Hatari)

| seed | sha256 | what | how to rebuild |
|---|---|---|---|
| `match_challenge.seed` | `e0132ceb5b8d9273` | CHALLENGE match | `scripts/collect.py --scenario scenarios/oracle_seed.yaml` |
| `match_training.seed` | `2a920ae7618601cb` | TRAINING stage 1, MACDO, 00:57 left, `$6ab4` 4757 | `xvfb-run -a python3 scripts/collect.py --scenario scenarios/oracle_seed_training.yaml --fresh --state ''` |

A new capture does not give the same bytes (the frame it lands on varies), so a
rebuilt seed changes `tests/fixtures/modes_training.*`.

## The kept differential seed

| seed | sha256 | $6ab4 | made | how to rebuild |
|---|---|---|---|---|
| `diff.seed` | `bcaa76f768ea1c3730238acd3b4b6a5056509b90b16996a205b8c78c6a49e00e` | 7224 | 2026-12-27 | `xvfb-run -a python3 scripts/collect.py --scenario scenarios/oracle_diff_seed.yaml` |

`mise run oracle-check` runs it twice for determinism and names that command
when it is missing; it is also the parent of relayed seeds. The differentials
mint their own seeds (`seeds/oracle_check_<programme>.seed`), one with each
Hatari reference. Captured from the cached savestate `tmp/match_challenge.sav`:
from the same savestate the bytes repeated on 2026-12-27, from another they
need not. The `diff.seed` the rows above name as parent is an earlier one,
now lost.

## Poked copies for the Hatari comparisons and the power runs

Rebuilt byte for byte from `match_challenge.seed` (sha256 `e0132ceb...`); never
committed.

| seeds | what | how to rebuild |
|---|---|---|
| `powers/power_{breaker,shield,reach}.seed` | `$6c5d` changed (and one tile's hit points, breaker) so a power is rolled | `scripts/power_runs.py --seeds seeds/powers` |
| `drops_hatari/{drop,hit}_*.seed` | the pokes of `depth_probes.py` and `edge_probes.py` | `scripts/drops_hatari.py --seeds seeds/drops_hatari` |
