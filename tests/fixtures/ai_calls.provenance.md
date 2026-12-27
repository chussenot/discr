# ai_calls.ndjson -- provenance

bd discr-rxx.3 and discr-rxx.8. 2,389 complete calls of the opponent AI
routine `$d2cc`, each one record: the state on entry, and what the original
68000 code left behind (joystick byte `$6da1`, PRNG `$6c5d`, latch, priority,
remaining plan, watched disc). `crates/disc-core/tests/ai_calls.rs` replays
every record through `disc_core::ai::Ai::p2_policy` and requires all of them to
match.

    python3 scripts/collect.py --scenario scenarios/oracle_seed.yaml
    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \
        --out full.ndjson --runs 3 --fuzz 2000 --rng 21 --spins 12

then thinned, in file order, to the first record per `(table, latch before,
latch after, priority after, output byte)`, the first per `(near, latch after,
output byte)` among those with a straight disc at x = 9, every `spin` record,
and (appended) the 22 other records that fail if `near` is taken as false.
sha256 of the result:
`3e1064e509d744c7fbc9c8222c7b5fdbaa75ab99c818b9e9a3b0499dde735f93`.

The unthinned file had 66,538 calls and all of them were reproduced.

* `near`: whether `$7718` and `$7738` were not zero. A disc at x = 9 makes
  `$d336` read them as the hit points of cells 47 and 51.
* `spin`: the draws `$da0e` made, in play (`--probe 0xda12`), before a VBL
  ended its loop: a stride of 0 mod 16 with the generator's nibble in `C..=F`.
  Seven calls, 1,344 to 2,008 draws; all leave the stick 0 and the generator's
  low nibble 0. Only that nibble of the generator is compared for them.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Where the expected values come from**: the Musashi oracle running the
  original code. `--runs` records are probed out of ordinary play
  (`--probe 0xd2cc` on entry, `--probe 0x10eca` on return) under random
  joystick scripts, with the opponent, tile damage, bonus and PRNG patched per
  scenario. `--fuzz` records are single calls on synthetic states
  (`--call 0xd2cc`), interrupts masked. Nothing in the file was produced by
  the Rust implementation.
* **Not compared with Hatari.** The oracle is the only source.
* **Coverage**: tables 1..=18. Table 16 is empty, so it has one record.
* 17 fuzzed calls never returned with interrupts masked and are not records.

This is a sample. The runs behind the bead matched every call of much larger
sets (see `reports/part15-ai.md`); replay one with
`AI_CALLS=<path> cargo test -p disc-core --test ai_calls`.

## ai_calls_flash.ndjson (polish1, bd discr-1e1.1.1.15)

    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \
        --out tests/fixtures/ai_calls_flash.ndjson --slot3 4000

Direct calls on synthetic states with a disc at x = 9 and `$7718` = 7, each
made twice: `$76d8` (the low word of the fourth tile flash slot's list pointer)
zero, and `$5e34` as a used slot holds (`flash3`). Only pairs whose output
differs are written, three a table at most. Oracle only.
