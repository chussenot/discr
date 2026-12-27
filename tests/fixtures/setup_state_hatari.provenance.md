# setup_state_hatari.ndjson -- provenance

bd discr-1e1.1.2.26. What the game holds when it enters a match set-up
($963e) and when it leaves a match loop ($980e), on Hatari, over three
CHALLENGE matches against DOUGH played in one boot: left with Escape, lost on
time (score and clock poked), left with Escape.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/setup_state_hatari.py \
        --work /some/scratch/dir --out tests/fixtures/setup_state_hatari.ndjson

* sha256 093bdde7f1e8232ab5bd66c2bf2a8c6efa512f3e7ea7ffd0f3badfd6c0055f68; Hatari , TOS and disk
  image of `scripts/fetch_assets.sh`, `--run-vbls 400000`.
* Run twice. In all six set-ups and six exits: $6c4a, $6c4b (entry),
  $6c4c-$6c57 as recorded, the sixteen colour registers zero, Timer A and B
  stopped, $6d96 the opponent's record. **These repeat.** The clock bytes, $6c5a-$6c5d,
  player two's cell $6d30 and the computer's byte $6da1 are what the match
  before left, and **differ between the two runs** (the matches are played in
  wall-clock time).
* `cycles_to_9658`/`cycles_to_969e`: from $963e, 5.95 to 6.14 million, the
  spread between runs included.
* No RAM image is committed.
