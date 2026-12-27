# match_clock.ndjson -- provenance

round-rules 1.3. Command: see `match_setup.provenance.md`.
sha256 `060faa4de16f32f895bd3ee6c5101135c59aaf40b8740525317b4107c9d500e1`. Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

* **`tick`**: one `--call` of the clock code at `$81dc` in the VBL handler,
  with an RTS written over its two exits (`$8230`, `$8250`). `clock` is the
  four digit bytes `$6c7c` (mm:ss), `sub` is `$6c81`, `run` is `$6c80`.
* **`countdown`**: the same routine called in a loop until `$6c82` is set,
  counting the calls, i.e. the VBLs.
* **Oracle only.**
