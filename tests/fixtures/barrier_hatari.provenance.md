# barrier_hatari.ndjson -- the barrier on Hatari

bd discr-1e1.2.4.12. **Hatari** 2.6.1 (ST, EmuTOS 1.4 512k US) against
disc-oracle on the runs of `barrier_match.ndjson` (200 frames, `$6c5d` patched
to 31) and `barrier_window.ndjson` (600 frames, unpatched).

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/barrier_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" \
        --disk "Disc (1990)(Loriciel)[cr Exo-7].st" \
        --tos emutos-512k-1.4/etos512us.img \
        --out tests/fixtures/barrier_hatari.ndjson

Method and modes: `p1_hatari.provenance.md`. Seed
`seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
`barrier_hatari.ndjson` sha256
`94818ed296b3d78d290f606a6f889823660d4c5e64943efd9c648ee420242df9`.

Rows: per run and mode the usual summary; how many passes have any of the
barrier's words apart (`$6e17`, `$6e18`, `$6e36`, `$6e38`); the frames'
hashes; and, per run, every change of those words on Hatari (`synced`), with
`oracle` where it differs.

## Result

* **The barrier is confirmed.** It appears on the same pass with the same x, its
  life counts the same, it turns the disc back on the same pass (life 0) and
  leaves at the same pass. In `barrier_match`, `synced` and `clocked`, the only
  decoded fields apart are two bytes of the bonus object for one or two passes.
* **The drawing is confirmed** on two frames: the buffer complete at `$9700`
  with the barrier's life 245 and 231 is byte for byte the same on both.
* **The picture cursor `$6e18` is not the same** once the main loops part
  (pass 140 of `barrier_match`, 418 of `barrier_window`): it steps once per
  drawn frame, and Hatari draws less often. From there the two show different
  pictures of the barrier for the same state. It follows timing, not state, as
  `reports/main-loop-pacing.md` describes for the rest of the loop.
