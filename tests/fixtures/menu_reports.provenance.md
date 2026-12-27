# menu_reports.ndjson -- provenance

input-devices 6.1 ("Menu control"; bd discr-1e1.4.2.6). How many steps the
original's menus take per joystick report. Recorded on **Hatari** v2.6.1,
EmuTOS 1.4, plain ST, 1 MB, from a boot of the floppy image.

    python3 scripts/menu_hatari.py --work <scratch> \
        --out tests/fixtures/menu_reports.ndjson

Two runs, in two Hatari processes, gave byte-identical files.

| | sha256 |
|---|---|
| `menu_reports.ndjson` | `006007f4dba8bbd423c4098d53216fc87aaf9ad920c527ead10996bbc7f2c4ee` |
| disk image (gitignored) | `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b` |
| `etos512us.img` | `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9` |

Each record holds the keys of joystick port 1 down from then on, for 120
VBLs, and every step the menu took while they were: the handler that ran
(`row_*` in the loop of a row of buttons, `$91ea`; `grid_*` in the loop of a
grid of faces, `$8dd0`) and `$6c58` as it found it after its `bclr`. The
records run in order, on the player count, the character grid and the game
type row.

What it shows:

* A held direction or button is one step, however long it is held.
* Every change presents all that is still held again: adding DOWN to RIGHT
  steps down and then right, releasing DOWN steps right once more.
* One report with two bits is two steps, on two turns of the loop, in the
  order up, down, left, right, fire.
* A row does not take up or down: they stay in the byte (`modes_add_down`).

Not covered: the second joystick (`$6c59`, the same loops by `A2`, code-read
`$8fde`), and result screens, which only test fire (`$9514`, code-read).
