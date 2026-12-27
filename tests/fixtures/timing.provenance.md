# Timing of the recordings in this directory

Every oracle recording committed before `disc-oracle --timing` existed
(bd discr-1e1.1.2.6) was made under what is now `--timing legacy`. The scripts
that make or check them pass it. Its game rules are the original's; its
schedule of long iterations is not a real ST's
(`reports/main-loop-pacing.md` §7). Recordings under ST timing are added beside
them, under their own names, and say so in their provenance.
`cycles_hatari.ndjson` compares the ST timing with Hatari.
