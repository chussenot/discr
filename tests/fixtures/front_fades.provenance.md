# front_fades.ndjson -- the fades between the front screens

polish1 (bead discr-1e1.4.1.21). Hatari only (EmuTOS and disk image as
`screens.provenance.md`), with Hatari's fast floppy off.

    xvfb-run -a python3 scripts/front_fades_hatari.py --work DIR

One record per change of screen. `steps` is `[VBL, the sixteen words of
$ff8240, $6c4c set, $6c4d set]` at each VBL where one of them changes, read at
the tail of the VBL handler (`$82f4`); VBL 0 is the first with the fade-out
flag. `vbls` is the VBL at which the next fade in has ended (`vbls_runs`, over
the two runs; the steps are the first run's). Two boots: one with a rated
character (so CONTINUE / RESET comes up), one without for the two changes that
skip it. A character's rating is poked (`$79c6 + 32 i` = 100) in the first.

Where the program only draws between the fades (player count, grids, CONTINUE /
RESET, game types, opponents) the black lasts 3 to 14 VBLs and both runs agree.
Where it loads files it lasts 96 to 276 VBLs, shorter with `--fastfdc`, and
runs differ by up to 40. The two changes into the winner's screen have no fade
out (the match is wiped), so no record.
