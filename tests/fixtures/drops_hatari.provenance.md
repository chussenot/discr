# `drops_hatari.ndjson` -- provenance

bd discr-1e1.2.2.11. **Hatari** 2.6.1 (ST, EmuTOS 1.4 512k US) against
disc-oracle on all 23 `drop_*` runs and the 4 `hit_*` runs (struck in a
diagonal jump or a stumble).

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/drops_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" --seeds seeds/drops_hatari \
        --disk "Disc (1990)(Loriciel)[cr Exo-7].st" \
        --tos emutos-512k-1.4/etos512us.img --out tests/fixtures/drops_hatari.ndjson

The pokes are those of `depth_probes.py` and `edge_probes.py`, on
`seeds/match_challenge.seed` (sha256 `e0132ceb...`, `drops.provenance.md`), and
Hatari is given the poked RAM itself. Method and modes:
`p1_hatari.provenance.md`. Each oracle run is first checked against its
committed fixture.

## Result

**All 27 runs agree, in `natural` mode (nothing fed) as well as `synced`**: the
two fighters (state, position, cell, energy, animation, hit box), the discs,
both floor banks and the finished count are equal at every pass. That includes
the original bugs kept: `drop_bug_up_left_p2` (player 2 jumps into a hole),
`drop_bug_up_left_blocked`, `drop_bug_down_right_p2` and
`drop_bug_down_left_p2`. The only differing bytes are `$6c58`/`$6c59` at the
pass where the script writes them and, in `hit_stumble_left`, bytes outside the
decoded state with `$6ab4` a frame apart.

The rows: per run and mode the number of differing passes and the sequence of
states Hatari went through; then Hatari's state where it changed.
