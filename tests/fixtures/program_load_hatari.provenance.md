# program_load_hatari.ndjson -- PROGRAM.HA as the game loads it

bd discr-zg4 (misc8). Hatari 2.6.1 only (ST, 1 MB; EmuTOS and floppy image as
`screens.provenance.md`: `Disc (1990)(Loriciel)[cr Exo-7].st`, sha256
`d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/program_load_hatari.py --work DIR

Two boots, both alike. `LAUNCHER.HA` asks the disk's loader to execute
`PROGRAM.HA` at `$40000` (`$2e68`-`$2e7e`); the loader's copy loop moves each
segment home. At `pc=$30c` with `a2=$a4ea` the source `a1` is `$42506`, which is
`$40000` + the file's `$2506`: the file lies whole at `$40000`, as on the
floppy. Nothing depacks it.

`sha256` is of the 80340 bytes there. `differs_from_dsc` is every byte of them
(file offset, value) that is not the byte of `PROGRAM.HA` in `assets/disch/DSC`,
the hard disk copy the asset loader reads: eight, at three places of the code
segment. There the floppy's program sets 50 Hz (`$8164`), clears the key byte
(`$83aa`) and reads the answer of a disk trap (`$1556e`); the hard disk copy has
`bra`, `jmp $6b0.w` and `rts`.
