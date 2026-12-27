# cycles_hatari.ndjson -- provenance

bd discr-1e1.1.2.6. Hatari 2.6.1 against `oracle/disc-oracle` from one seed,
no input, one row per main-loop iteration:

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/cycles_hatari.py \
        --seed seeds/match_challenge.seed --state "$W"/match_challenge.sav \
        --work "$W" --out tests/fixtures/cycles_hatari.ndjson

* seed `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`
* savestate `tmp/match_challenge.sav` (gitignored), sha256
  `c7d7ebad779642dbc0af457a31552036c76d36eafa90381cd0c9342bcb31a634`
* sha256 `e2922c671ec7ed0ef89543c1c39862edfb3fc722d1f5c85394e6d4108fad5802`

Row: `{"iteration", "frame", "hatari": [span, work, irqs], "oracle": [...]}`:
the video frames the iteration took, the CPU cycles from its start to the VBL
wait, and the Timer A interrupts served in it.

585 iterations; 24 take two frames on each side; no frame or span differs; work,
oracle minus Hatari, is −280 .. +352 (mean +3). Compared with Hatari. Read by no
gate.
