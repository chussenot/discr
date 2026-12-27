# oracle_captures.ndjson

25 `oracle-check`-style differentials between Hatari and the oracle
(`--timing st`), each from its own seed, with the frame cycle at which every
joystick change reached Hatari (bd discr-1e1.1.2.17, discr-1e1.1.2.15;
`reports/main-loop-pacing.md` section 8).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/oracle_captures.py capture \
        idle_1 idle_2 idle_3 idle_4 idle_5 idle_6 idle_7 idle_8 \
        sweep_1 sweep_2 sweep_3 sweep_4 sweep_5 \
        leftright_1 leftright_2 leftright_3 leftright_4 leftright_5 \
        rightfire_1 rightfire_2 rightfire_3 rightfire_4 rightfire_5 \
        rightfire_6 rightfire_7
    python3 scripts/oracle_captures.py report --out tests/fixtures/oracle_captures.ndjson

* Seeds are captured from `scenarios/oracle_seed.yaml` with `settle`
  15 + 11 * (k - 1) for `<programme>_<k>`; each row carries its seed's sha256.
  `idle_1`'s is the seed `oracle-check` mints (`bcaa76f7...`).
* **It does not reproduce byte for byte**: the input programmes are timed by
  the host, so a second capture puts the changes on other frames and cycles.
  This file records one session.
* Fields: `arrivals` is [trace frame index, Hatari FrameCycles at `$83b2`] per
  joystick change; `agreement` maps a delay (`40000`, `80128`, `100000`, or
  `measured`) to [frames before the first difference, frames that differ,
  frames compared]; `first_difference` is [address, Hatari, oracle] of the
  first differing frame with measured arrivals; `parted_at` the first frame
  where more than 8 bytes differ.
* Compared with Hatari over the gate's window `$6a00`-`$76bf`, video pointers
  excluded.
