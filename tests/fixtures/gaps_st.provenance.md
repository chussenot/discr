# gap_*_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR edges

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

`scripts/edge_probes.py`'s runs, unchanged (`edges.provenance.md`). The dropped
columns are `fall_st.provenance.md`'s: `gate_6e3c` is kept. Every row replays.

| file | rows | sha256 |
|---|---|---|
| `gap_fall_left_p1_st.ndjson` | 100 | `c974297045e04329c644c8363926009b806f3835873836676385f895065979f2` |
| `gap_fall_left_p2_st.ndjson` | 100 | `ecbe0f60e73b5b969c13d126dcc46955fadca02843f0523108e8bc090ec46aeb` |
| `gap_fall_right_p1_st.ndjson` | 100 | `75022e5cac7fa0ebf278bf40e65f9659907b2fd6294d5bd8347ed5ac5a20e26d` |
| `gap_fall_right_p2_st.ndjson` | 100 | `7e1c940e696986a26727527c84f3bdd9550333b059d44073c5a5c9d819dde01e` |
| `gap_jump_left_b_st.ndjson` | 75 | `0062cba958c1e8fe363fbf103b69fd4c0777bb422d42822a21c1ee8c2347c1bd` |
| `gap_jump_left_st.ndjson` | 75 | `c321fb4533fd745c3794a33b4c0416a5b06599f3be127c4fb87708d530ae0c7e` |
| `gap_jump_released_st.ndjson` | 60 | `8d5a0b9eac58cbab7fab37a1d6feba38c1eb19b55f6a824cdf51459b8e51fb48` |
| `gap_jump_right_b_st.ndjson` | 75 | `f4518362d1761792d62334ebe22a1665746678542ef5b323eb86d51533476814` |
| `gap_jump_right_st.ndjson` | 75 | `0db3dfae034fe47525dc53f1e9605355568ec89ac932804aa24d4afd3c96c5dc` |
| `gap_side_st.ndjson` | 60 | `9b6136063b8316a9e0c8bf9029f3a6f23f3b1234f269592165f7fa91aa977936` |
| `gap_stumble_left_st.ndjson` | 75 | `f3c56576d65c801733305de60d7355b5fcbdefe340ce58e2f5c87aca30fb1d3a` |
| `gap_stumble_right_st.ndjson` | 60 | `8000f7def395652639604b4e62e8ba03fc073702d762f8e9f6ce64e89b153435` |
| `gap_wall_st.ndjson` | 240 | `82fbc66fe1bc5eb1ecde1bda9dc54a03fa055aee17daa841de4414b2491a543a` |
