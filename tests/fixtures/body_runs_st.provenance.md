# body_runs_st, body_struck_p{1,2}_st -- provenance

bd discr-1e1.1.2.21. `body_runs.provenance.md` under ST timing
(`timing.provenance.md`): the same pokes and scripts.

    python3 scripts/capture_body_runs.py --timing st

Seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, poked. Oracle
only, not natural play. The other runs' traces are the `_st` recordings already
committed, which the script checks it rewrites. Compared in
`crates/disc-tools/src/bodies_runs.rs`. `body_frames` (whole frames) is not
recorded under ST timing.

| file | sha256 |
|---|---|
| `body_runs_st.ndjson` | `c55e5048f5391eecdf3b2aa71ad0b5c5a56267fe30927bf728ab1fd2487618c0` |
| `body_struck_p1_st.ndjson` | `57262a515f86aaceb01c016778e3f3dde8b5e0969de43b3cc283bfc983fb5164` |
| `body_struck_p2_st.ndjson` | `0622ec706e6ca432d97b877d5b55028f3db1ec3120f1f37bd73550107423e5cc` |
