# menu_reports_port0.ndjson -- provenance

bd discr-1e1.4.2.13. The second player's menu pages worked by a joystick in
port 0: how many steps the original takes per report, and what it leaves in
`$6c59`. Recorded on **Hatari** v2.6.1, EmuTOS 1.4, plain ST, 1 MB, from a boot
of the floppy image.

    python3 scripts/menu0_hatari.py --work <scratch> \
        --out tests/fixtures/menu_reports_port0.ndjson

Two runs, in two Hatari processes, gave identical records.

| | sha256 |
|---|---|
| `menu_reports_port0.ndjson` | `5b61383c456a3bac32dc921fa9f3395dc61061e44c926664fe161353d9c13c50` |
| disk image (gitignored) | `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b` |
| `etos512us.img` | `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9` |

Both joysticks are Hatari's emulation from host keys, so the reports are the
IKBD's own: the script writes a copy of `hatari.cfg` with keys in port 0 too.

**One poke**: the seven characters after the first are given 100 points before
the menus, so that the second player is asked the rating question.

Each record is a step of the script: the port whose keys are held from then on,
the keys, and every step the menu took (`row_*`, `grid_*`, and `$6c59` after
its `bclr`). The last record is what was chosen.

What it shows:

* The second player's grid and rating question step as port 1's do
  (`menu_reports.ndjson`): one step per bit per report, a row leaving up and
  down in the byte.
* Port 1 does nothing on the second player's page.
* From YEYE: RIGHT, DOWN+RIGHT, RIGHT, UP, LEFT, RIGHT, RIGHT+FIRE takes
  ZAPPY, so the wraps pass over MACDO, the first player's character.
