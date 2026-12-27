# ai_spins_st.ndjson -- provenance

bd discr-1e1.1.1.16. Calls of `$d2cc` in ordinary play, under the oracle's ST
timing, whose `$da0e` loop only a VBL could end. The worked example of calling
the AI with chosen memory: every rule table patched in, the frame counter set to
a multiple of 16 and the generator's low nibble to C..F.

    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \
        --runs 0 --spins 60 --timing st --out tests/fixtures/ai_spins_st.ndjson

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`,
  **PATCHED RAM** per run. Oracle only, not compared with Hatari.
* 34 records, sha256
  `114a4abeeb1a1e4c5dd1849af6d1b11f49c621e86ddd03e3dec8d3e518012d8f`.
* As `ai_calls.ndjson` (`ai_calls.py`), plus `spin`, the draws of `$da0e`, and
  `vbl_after`, the draws of the whole call made before the VBL (probes on the
  four `add.b $6ab5` sites, the frame counter read at each).
* `vbl_after` is 985 to 1,899. The simulation reproduces each call, the whole
  generator included, from it (`crates/disc-core/tests/ai_calls.rs`).
