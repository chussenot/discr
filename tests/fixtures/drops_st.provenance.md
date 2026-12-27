# drop_*_st, hit_*_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR drops

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

`scripts/depth_probes.py`'s runs, unchanged (`drops.provenance.md`). Every row
replays (`mise run core-check`).

| file | rows | sha256 |
|---|---|---|
| `drop_back_p1_st.ndjson` | 90 | `dbd59ac1e3f5cb9b9834a8172c256621b856a0fca4fb71c3759d261bb99a6fed` |
| `drop_block_row_st.ndjson` | 60 | `e1da845c7db0ba8550794bd3a05eaf9801f3b62a40849ad1818d28b852595b4f` |
| `drop_block_side_left_st.ndjson` | 60 | `a91feb7c662707507a71acbec9546bf4696af032a0103fcfadfb44998232e63f` |
| `drop_block_side_st.ndjson` | 60 | `310e6449b458cc095031cfaf86440bf69ef022eba1ab3e0769b0b08a12b64c2c` |
| `drop_bug_down_left_p2_st.ndjson` | 100 | `16b7b8a65212580b2d886db84b3cb582f29942dcb4bf91fa3b0ef006f01f1620` |
| `drop_bug_down_right_p2_st.ndjson` | 100 | `8f7db8ddba70dc498090c043c307b11bfda9be3ab210898851579aef81488118` |
| `drop_bug_up_left_blocked_st.ndjson` | 40 | `14aa301d611f0fe41b8496a6fa97e956878b58f7b343d0b8f983be04ca3a894a` |
| `drop_bug_up_left_p2_st.ndjson` | 100 | `17dc89b67aa1863b9ca8f697ac5a8176f65fb314148c4997d65d88059ce71de4` |
| `drop_column_four_st.ndjson` | 60 | `1137b41a9c291f9fccc7b559d7521ba39d61a19ddab5fbf09b76ed34c56bda0e` |
| `drop_front_p2_st.ndjson` | 90 | `2c9f380735451da232503fd871957b435f4e440e99ec0ffd230d0055e910bb41` |
| `drop_hole_back_released_st.ndjson` | 70 | `6b0fd34bad89aa138bb200d2a28e760bd0c439bb403fa14ea631bc2e5b07723e` |
| `drop_hole_down_p1_st.ndjson` | 90 | `b3d29238d5be3451acf6510c32100776b28cee43cd1c7875c5e38e43ab9c0f4f` |
| `drop_hole_down_p2_st.ndjson` | 90 | `91dbb88f76559102acf5c8d8f4156035bda0a7c6652f1a080539de1d84c01639` |
| `drop_hole_released_st.ndjson` | 70 | `534fa1c2e8eb90ac1d4899f760176589f9ef67b9eb87b1d0a065f68d9eb1900d` |
| `drop_hole_up_p1_st.ndjson` | 90 | `262f2ab44037e0bfc7147b9031495926d69eb3ee1a13929d33d3d757a286518e` |
| `drop_hole_up_p2_st.ndjson` | 90 | `4e06e144971970bfabb541653558f314b4ec04782f4a0bafba4074937bf033b8` |
| `drop_jump_down_left_st.ndjson` | 60 | `c95957acd07d39d7a48c7d868907e30f4e17cf5231fafff8137fccea0ffda7c7` |
| `drop_jump_down_right_st.ndjson` | 60 | `b9fe6c726c8076630b8e8ab787226802881a2d85c95023bda1bc3469ca481964` |
| `drop_jump_up_left_st.ndjson` | 60 | `8818a5c0a4964e8a4a6ee5f5ecb60d97daa58f1fbcc068480008ba9ace20951f` |
| `drop_jump_up_right_st.ndjson` | 60 | `88a2d7e31e92eef0d911b160660747e44c7b15b638ce2ec9b590c9ae8bb21832` |
| `drop_limit_released_st.ndjson` | 70 | `40f11ea887dac5ef302a20daf063a8e04b8e1ae4a234dea500ac2303105e9bd2` |
| `drop_limit_safe_st.ndjson` | 140 | `94ac219db96b752707d53d17f88fa960971253fdfb9104565d6cd6f8d3349ed3` |
| `drop_side_limit_st.ndjson` | 70 | `1a723e1a535c17eaef003882adc5f21361d0347f43ec1b5e3f0e308c24d6e93b` |
| `hit_jump_left_st.ndjson` | 70 | `3e8db4e0a98e64ca40f719b41c96d48ad5ef0b71ff35bb7fbc431252fd4834c8` |
| `hit_jump_right_st.ndjson` | 70 | `1c2cf3d0d0088eeb028d7019da89126e3a2a7d459853a9ab0ba5a97ef4321694` |
| `hit_stumble_left_st.ndjson` | 70 | `3ea3d2124dcef6290d23f7df22929f3cbed8724757c3b063ea50352b2056b1d6` |
| `hit_stumble_right_st.ndjson` | 70 | `ce568be92190d2d3f1a2ae50198790e28835d890f41777dc802ccf547fb5d749` |
