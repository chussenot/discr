# `powers_hatari.ndjson` -- provenance

bd discr-1e1.2.4.11. **Hatari** 2.6.1 (ST, EmuTOS 1.4 512k US) against
disc-oracle on the three runs of `powers.provenance.md`.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/powers_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" --seeds seeds/powers \
        --disk "Disc (1990)(Loriciel)[cr Exo-7].st" \
        --tos emutos-512k-1.4/etos512us.img --out tests/fixtures/powers_hatari.ndjson

Method and modes: `p1_hatari.provenance.md`. Hatari is given the poked seed;
player 1's stick is the oracle autopilot's, tied to the pass. Rows: per run and
mode the summary, then `synced` state rows, then how many passes differ and
every change of either side's held power.

## Result

**All three are confirmed in `synced` mode.**

| run | passes equal, `synced` | what is apart |
|---|---|---|
| `power_breaker` | 200 of 200 | nothing but a retired slot's countdown byte |
| `power_shield` | 392 of 400 | a collapsing cell's walk copy, 8 passes |
| `power_reach` | 198 of 200 | an object's removal byte at frame 44, its countdown at 45 |

Same claims, same uses, same energies and tiles. `natural` mode (nothing fed)
parts on the generator as soon as a frame is lost (frames 40, 166, 40), and in
`power_shield` the roll then gives another power (2, not 4): a frame's timing
changes which bonus comes out. `clocked` mode is as `synced` for the first two;
`power_reach` needs the countdown fed too (44 of 200 without).
