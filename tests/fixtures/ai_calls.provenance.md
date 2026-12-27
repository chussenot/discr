# ai_calls.ndjson -- provenance

bd discr-rxx.3. 2,168 complete calls of the opponent AI routine `$d2cc`, each
one record: the state on entry, and what the original 68000 code left behind
(joystick byte `$6da1`, PRNG `$6c5d`, latch, priority, remaining plan,
watched disc). `crates/disc-core/tests/ai_calls.rs` replays every record
through `disc_core::ai::Ai::p2_policy` and requires all of them to match.

    python3 scripts/collect.py --scenario scenarios/oracle_seed.yaml
    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \
        --out full.ndjson --runs 3 --fuzz 2000 --rng 21 --per-key 1 -j2

then thinned to one record per `(table, latch before, latch after, priority
after, output byte)`, in file order. sha256 of the result:
`c56f55832a43496c27205a95a308443a511bd7b9019b139ea3add828aeb4bb95`.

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

This is a sample. The runs behind the bead matched every call of much larger
sets (see `reports/part15-ai.md`); replay one with
`AI_CALLS=<path> cargo test -p disc-core --test ai_calls`.
