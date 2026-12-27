# Disc (Loriciel, 1990, Atari ST) -- reverse-engineering notes

Confirmed memory map and code entry points. Generated lines come from
`reports/findings.md`, which `scripts/analyze.py` regenerates from real runs;
each line names the evidence behind it.

Conventions: addresses are ST physical addresses. Game state lives below
$8000, code from ~$8000 up. `$6ca0` is the player-1 entity record and `$6d20`
the player-2 one (same layout, stride $80).

**Oracle timing.** Until commit `10d0834` the oracle counted Musashi's cycles,
not the ST's, so which main-loop iterations last two video frames was not a real
ST's. Every oracle figure about pass counts, frame numbers or draw order in a
section written before then is from that timing, kept as `disc-oracle --timing
legacy`; the rules read from the program do not depend on it. The default,
`--timing st`, follows Hatari's schedule on the runs compared
(`reports/main-loop-pacing.md` §7); the `*_st` recordings are made with it.

## Confirmed variables and entry points

```
$6ca2  player_x  (word, high byte always 0, unsigned screen/grid coordinate)  idle 117; Right -> 152; Left -> 8; unchanged across the other axis
$6ca6  player_y  (word, high byte always 0, unsigned screen/grid coordinate)  idle 18; Up -> 25; Down -> 2; unchanged across the other axis
$6ab4  vbl_frame_counter  (word, wraps)  increments by exactly 1 per PAL VBL across 11 equal-gap samples, never reverses; note this is $6ab4, NOT the $6ab6 given in the brief, which is zero in every in-match dump
$6c58  joystick_decoded  (byte)  $01 up $02 down $04 left $08 right $80 fire, ORed; read as (a0) by the movement code; fire bit cleared on use by bclr #7 at $f606/$f81a/$fb90
$6cae  player_state  (byte)  index into the 32-entry jump table at $10e2c; 1 = walk left ($f5e2), 2 = walk right ($f7f6)
$10e2c  player_state_table  (32 longs)  state handler addresses
$6ca9  player_prev_state  (byte)  the PREVIOUS frame's state_index -- NOT facing
$6cda  anim_cursor  (long)  steps by 6 through the table at $2988
$6ce2  anim_countdown  (word)  frames left on the current anim cell
$f658/$f86c  player_walk  (code)  subq/addq #3 on $6ca2; walkable X is 8..152, probed +/-24 ahead and range-checked against 8 and $98
$f838  player_row_test  (code)  cmp.w #$000e,$6ca6 -- Y > 14 selects the far row of the floor grid
$6e3e  disc[0].world_x  (word, signed)  integrates by vel_x at $6e44 while world_z advances (47/48 frames verified); disc array is 8 x $42 bytes from $6e3e
$a722-$a860  disc_steer  (code)  nudges vel_x +/-1 toward playerX+offset, clamped [-2,+2] -- there is no angle table
$a6b2/$a6b6  disc_project  (code)  writes screen_x/screen_y from world (x,y,z) via LUTs $7abe, $7b5e, $59952, $5b252
$7616  tile_grid  (17 cells x 8 bytes)  cell = column($6ca2) + 8 + (4 if $6ca6 > 14); column from the byte table at $7bfe; verified on 4 independent samples
$6cb0  player_cell  (word)  the player's current grid cell index, 9..16 over the 4x2 floor
$7bfe  x_to_column  (145 bytes, index = world X 8..152)  4 columns of 40 X-units; 0 outside the arena
$6ca2  writers  $f65c, $f870, $f908, $f11c  43 changes while driving that axis; dominant writer just above $f65c
$6ca6  writers  $fe7a, $fbb6, $fbc6, $fe8a  34 changes while driving that axis; dominant writer just above $fe7a
```

## Record layouts

```
player entity record -- $6ca0 (player 1), $6d20 (player 2), stride $80
  +$02  world X          walkable 8..152, +/-3 per frame
  +$06  world Y (row)    > 14 = far row
  +$09  facing           1 = left, 2 = right
  +$0e  state index      into the jump table at $10e2c
  +$10  grid cell index  8 + column(X) + (4 if Y > 14)

disc record -- $6e3e, 8 records, stride $42
  +$00  world X          integrated by +$06
  +$02  world Y/height   $52 at round init
  +$04  world Z (depth)  +1 per frame while in flight
  +$06  X velocity       signed, clamped [-2,+2]
  +$0a  live flag
  +$0c  screen X         projected each frame at $a6b2
  +$0e  screen Y         projected each frame at $a6b6
  +$1a  long  -> $4a46
  +$3e  long  -> this disc's sub-record in the array at $704e (stride $1e)

tile grid cell -- $7616, 17 entries, stride 8 (0 unused; the far bank at $7596 overlaps it at 0)
  +$00  word  occupancy / owner, {0,1,2}; tst.w'd as a walkability gate
  +$02  word  per-cell property, {1,4,5}
  +$04  long  zero
```

## Interrupts and I/O (Phase 0, measured in a live match)

```
$70   -> $8198   level-4 VBL, once per frame; first instruction is
                 addq.w #1,$6ab4, and $819c then does subq.w #1,$6ab6
$118  -> $8370   MFP 6, IKBD ACIA.  Self-modifying vector state machine:
                 $8370 reads $FFFC02; $FF re-points $118 to $83b2 (next byte
                 -> $6c58, joystick 1), $FE re-points to $83c2 (-> $6c59,
                 joystick 0), otherwise the byte is a key code -> $6c56.
                 Packets arrive on state CHANGE only, not per frame.
$120  -> $8362   MFP 8, Timer B; the VBL handler re-points it to $8320 each
                 frame.  Both handlers write only palette + MFP registers.
$134  -> $83d2   MFP 13, Timer A, ~4.9 kHz PSG sample streamer.  Its cursor
                 is USP.  Its EXIT path at $83fe clears $6c5b and $6c5c.

Enabled: IERA/IMRA $21 (Timer A + Timer B), IERB/IMRB $40 (ACIA).
Timer C and Timer D are off; HBL is never taken; no ROM executes in a match.
Hardware touched per frame: PSG $FF8800-$FF8806, palette $FF8248-$FF825E,
screen base $FF8201/$FF8203, MFP $FFFA19/$FFFA1B/$FFFA1F/$FFFA21.  No FDC.
```

## Addresses added in Phase 6

```
$6c59  joystick_0        (byte)  mouse/joystick port 0, decoded at $83c2
$6c56  last_key          (byte)  raw key scancode, stored at $8378
$6c5b  sfx_active        (byte)  $FF while a sample plays; set st.b at $a6e4,
                                 cleared by Timer A's exit path at $8402
$6c5c  sfx_busy          (byte)  1 while a sample plays; set at $a6ca,
                                 cleared at $8406
$6aac  screen_buf_a      (long)  $00070600 / $00078300, swapped every frame
$6ab0  screen_buf_b      (long)  the other half of the pair
$6ab6  vbl_down_counter  (word)  decremented at $819c every frame
```

## Disc owner/direction field (Part 7)

`record+$0a` is not a boolean "live" flag. Observed values are `+1`, `-1` and
`-3`, and the code says why:

```
$a606  neg.w  ($000a,a5)      ; negated when the disc turns around
$a618  move.w #$0001,($000a,a5)
$a9b4  move.l d2,($0008,a1)   ; written as part of the spawn record store;
$a9aa  addq.w #$01,$6d8a      ; the same routine bumps this counter
```

So the **sign is the travel direction** (flipped by `neg.w`, not by a
comparison) and the magnitude distinguishes at least two kinds of disc. A
parked disc reads `-3` at world `(140, 53)`; when it launches it becomes `+1`
at world `(135, 0)` and `world_z` starts climbing. Up to 3 discs were seen
live at once, out of the 8 records.

Disc `world_x` spans **0..153**, i.e. the same range as the player's walkable
X (8..152) -- an earlier trace that only showed 0..48 had simply caught one
leg of a flight.

## Tile damage (Part 8, tier 1)

The cell is `{+$00 type, +$02 hit points}` -- **not** occupancy in `+$02`; that
was a Part-5 misreading, and `+$00` is the occupancy/type word the movement
code `tst.w`s as a walkability gate. This **resolves the design-intent
conflict in favour of the creator interview's HP model**, the same way the
angle-table claim was resolved against it earlier.

```
$a31c  sub.w  ($0016,a5),d6      ; HP -= the DISC record's damage field (+$16)
$a34a  clr.w  d6                 ; clamped at 0, never negative
$a34c  move.w d6,($02,a0,d5.w)   ; writer; Hatari reports PC $a350
$a354  clr.w  ($00,a0,d5.w)      ; HP == 0 also clears the TYPE word
$a360  move.b #$03,$6c5c         ; and queues the destruction sample
```

Observed tier 1: `(2,4)->(2,1)`, `(1,4)->(1,1)`, `(2,5)->(2,2)` (all -3, the
damage that disc carried), then `(2,1)->(0,0)` and `(1,1)->(0,0)` on the
killing hit. A second, unidentified writer sets bit 7 of the HP word
(`(1,5)->(1,133)`) and clears it later; not explained.

```
$a2ec/$a300  destroyed_cell_guard  (code)  tst.w on the cell TYPE word; beq
                                     skips to $a3ea, so a type-0 cell never
                                     reaches the damage code at all
$a314        damage_multiplier     (code)  cmp.w #$0001,$6d9a -- when $6d9a is
                                     1 the disc's damage is subtracted a
                                     SECOND time at $a31c; $a32e tests 3 for a
                                     further path.  Semantics undecoded, see
                                     bd discr-z8m
$7616+cell*8 +$00  tile_type      (word) {0,1,2}; 0 = destroyed; walkability gate
$7616+cell*8 +$02  tile_hp        (word) -= disc[+$16] per hit, clamped at 0
$a34c              tile_damage    (code) the HP store; $a354 destroys the cell
```

## Disc steering and possession (Part 8, tier 1)

There is **no possession**. A disc is always in flight and always homing on a
target player's coordinates; the engine has serve, home and reflect, and no
held state. `disc-core` should model `Disc { aim: PlayerId, .. }`, not
`held_by: Option<PlayerId>`.

```
$6e3e+n*$42 +$06  vel_x   (word) steered +/-1 per frame toward $6ca2, clamped [-2,+2]
$6e3e+n*$42 +$08  vel_y   (word) steered the same way toward $6ca4 -- see below
$6e3e+n*$42 +$16  damage  (word) subtracted from tile HP on impact
$a71a  steer_at_p1_x  (code)  $6ca2 - $13
$a758  steer_at_p1_y  (code)  $6ca4 - $10
$a7d8  steer_at_p2_x  (code)  $6d22 - 4     ($a816 uses $6d22 - $13)
```

## Player +$04 is NOT the player's Y (resolved, Part 9)

`contract` flagged an apparent conflict: the record layout puts the player's Y
at `+$06` (`$6ca6`), but `$a758 steer_at_p1_y` homes the disc's `vel_y` on
`$6ca4` = `player+$04`. Both are right; they are different quantities.

From the Part-5 hexdump of the player record:

```
$6ca0:  0001   0075   0063   0012
        +$00   +$02   +$04   +$06
        flag   X=117  99     Y=18
```

`+$04` is a **constant 99** -- a height/altitude reference, not a coordinate
the player moves along. It never changed across the X and Y hunts. The disc's
`vel_y` homes on `$6ca4 - $10` = 83, and the observed disc `world_y` converges
81 -> 82 -> 83. That is the confirmation: the disc rises to the player's
height, while `$6ca6` (18 / 25 / 2) is the walkable row that selects the near
or far half of the floor grid.

```
$6ca4  player_height_ref  (word)  constant 99; disc vel_y homes on this - $10
$6ca6  player_y           (word)  the walkable row; > 14 = far row
```

So: player movement and the grid cell use `+$06`; disc vertical homing uses
`+$04`. A core that steers the disc at `+$06` will diverge from the trace.

## The disc flight cycle (Part 9) -- resolves the "freeze" and the "turnarounds"

Segmenting `tests/fixtures/tile_damage.ndjson` by `(dir_kind, world_z step)`
shows disc 0 running a four-phase cycle, twice over, with hard boundaries:

```
f0  ..34    dir_kind +1   z +1    wz 20 -> 54     outbound
f35 ..51    dir_kind +1   z  0    wz 54           DWELL, whole record frozen
f52 ..52    dir_kind -3   z -1    wz 53           turn
f53 ..69    dir_kind -3   z -3    wz 50 -> 2      return, three times faster
f70 ..70    dir_kind +1   z -2    wz 0            turn
f71 ..124   dir_kind +1   z +1    wz 1 -> 54      outbound again
f125..151   dir_kind +1   z  0    wz 54           dwell again
```

So:

* `world_z` runs between **0 and 54** and the sign of `dir_kind` says which way;
* the magnitude of `dir_kind` **is** the z step -- outbound `+1`, return `-3`,
  so the disc comes back three times faster than it goes out;
* the **"freeze" is a dwell at the far end** (`wz` = 54), about 17 frames, with
  the entire record static including `world_x`. That is bd discr-0fm, and it is
  a phase of the cycle rather than an anomaly;
* what `disc` read as "upper turnarounds at `world_x` 45 and 113" were these
  dwells. They differ because `world_x` simply stops wherever it had got to.

`world_x` keeps integrating by `vel_x` during outbound and return, and holds
during the dwell. The one-step `vel_x` decay on the frame the dwell begins
(2 -> 1 at f34) is not explained.

Note the racked disc of the earlier notes sits at world `(140, 53)` -- the same
depth this cycle turns at. The rack is the far end of the run.

## THE SERVE, decoded (Part 9)

Found with Hatari's instruction history (`history cpu 60` + `lock history 40`
on a breakpoint at `$a9b4`), which showed the whole path in one hit.

**`$a972` is the serve routine.** It claims the sound-effect slot, points USP
at sample `$66f16` and starts Timer A, then fills the first free disc slot:

```
$a972  cmp.b #$01,$6c5c        ; sfx priority
$a97a  move.b #$01,$6c5c
$a982  lea.l  $00066f16,a0     ; the serve sample
$a988  st.b   $6c5b
$a98c  move.l a0,usp           ; Timer A's stream cursor
$a98e  move.b #$7c,$fffa1f     ; TADR
$a994  move.b #$01,$fffa19     ; TACR -- start it
$a99c  lea.l  $6e3e.w,a1       ; the disc array
$a9a0  moveq  #$07,d3          ; 8 slots
$a9a2  tst.b  ($0010,a1)       ; free?
$a9a6  bne.w  $aa46            ;   no -> next slot
$a9aa  addq.w #$01,$6d8a
$a9ae  move.l d0,(a1)          ; +$00 world_x : +$02 world_y
$a9b0  move.l d1,($0004,a1)    ; +$04 world_z : +$06 vel_x
$a9b4  move.l d2,($0008,a1)    ; +$08 vel_y   : +$0a dir_kind
```

**Its caller is `$c06e`-`$c0fa`, and the serve is PLAYER 2's action.** Every
parameter comes from player 2:

```
$c07a  move.w $6d22,d0 ; sub.w #9 ; swap ; move.w #$0051,d0
                                 -> world_x = p2.x - 9,  world_y = $51 = 81
$c088  move.w $6d26,d1 ; subq #1 ; swap ; (later) clr.w d1
                                 -> world_z = p2.y - 1,  vel_x = 0
$c090  move.w $6d8e,d2 ; swap ; clr.w d2
                                 -> vel_y = $6d8e,       dir_kind = 0
$c094  cmp.w #$0002,$6d9a        ; the damage-multiplier variable, again
$c0b0  btst.b #2,(a0) -> $c0ce   ; p2 LEFT  : subq #1,d1 (twice if d2 = -1)
$c0b8  btst.b #3,(a0) -> $c0e6   ; p2 RIGHT : addq #1,d1 (twice if d2 = -1)
$c0c0  bsr.w  $a972              ; straight
$c0c4  move.b #$11,$6d2e         ; p2 state_index := $11 = 17
```

So the throw direction is **player 2's own left/right input**: straight gives
`vel_x` 0, left -1 or -2, right +1 or +2. `world_y` = 81 is exactly the value
every served disc has been observed to carry.

`$c0c4` settles a loose end: the serve **sets player 2's `state_index` to 17**.
The n=2 correlation between the dwell exit and p2 entering state 17 was not a
correlation at all -- it is the same instruction sequence, three lines apart.

### Where the served `dir_kind` comes from

The register shuffle is easy to misread -- there are **two** swaps, and
stopping at the first one inverts the answer:

```
$c090  move.w $6d8e,d2        ; d2.low  = $6d8e            (reads -3)
$c094  cmp.w  #$0002,$6d9a
$c09a  bne.b  $c0a0
$c09c  move.w #$fffb,d2       ; $6d9a == 2 -> -5 instead
$c0a0  swap.w d2              ; d2.high = that value
$c0a2  clr.w  d2              ; d2.low  = 0
$c0a4  btst.b #0,(a0)
$c0a8  beq.b  $c0ac
$c0aa  subq.w #$05,d2         ; p2 flag bit 0 -> d2.low = -5
$c0ac  swap.w d2              ; SWAP BACK
```

After the second swap `d2.low` is the `$6d8e` value again and `d2.high` is 0
or -5, so `move.l d2,($0008,a1)` lands:

```
+$08 vel_y    = d2.high = 0, or -5 when player 2's flag bit 0 is set
+$0a dir_kind = d2.low  = $6d8e, or -5 when $6d9a == 2
```

which is exactly what the traces show -- `vel_y` 0 and `dir_kind` -3 on every
served disc.

**So `dir_kind = -3` is not a constant in the code: it is the contents of
`$6d8e`**, which reads -3 for the whole of the idle reference and never moves
(bd discr-qqt). Given the magnitude is the per-frame `world_z` step, `$6d8e` plausibly
sets how fast a served disc travels -- a rank or difficulty knob.

**RETRACTED by Part 10c -- this had the branch backwards.** The full sequence is

```
$c0e6  addq.w #1,d1
$c0e8  cmp.w  #-1,d2
$c0ec  beq.b  $c0f0        ; d2 == -1 SKIPS the second addq
$c0ee  addq.w #1,d1
$c0f0  bsr    $a972
```

so the `beq` is a skip, not a doubling: **a `dir_kind` of -1 gets the single
sideways step and every other kind gets two.** The traces settle it -- golden
frame 52 serves a `dir_kind` -3 disc with the joystick's right bit set and
`vel_x` reads +2, which the "doubled only when -1" reading cannot produce.

Note `$6d9a` appears here too, tested against 2, having already appeared in the
tile-damage path tested against 1 and 3 (bd discr-z8m). Whatever it is, it
modulates both damage and serves.

## The dwell exit IS a serve (Part 9) -- two unknowns collapse into one

Watching `$6e48` (disc 0's `dir_kind`) in Hatari over 180 in-match frames gives
three writers, **twice each**, and they map one-for-one onto the three turn
events of the flight cycle:

| PC | instruction | fires | which turn |
|---|---|---|---|
| `$a9b8` | after `$a9b4 move.l d2,($0008,a1)` in the spawn routine `$a9a0` | 2 | the **dwell exit** |
| `$a61e` | after `$a618 move.w #$0001,($000a,a5)` | 2 | the near-bound turn (`wz` 0) |
| `$a60a` | after `$a606 neg.w ($000a,a5)` | 2 | the `world_x` floor flip |

The dwell exit is not a sign flip -- `dir_kind` goes `+1` to `-3`, and `neg.w`
of `+1` is `-1`, so it never could be. It is the **spawn routine rewriting the
whole record**, which also explains the rest of that frame: `world_x` jumps
45 -> 48 with `vel_x` dropping to 0, which is a rewrite, not an integration.

**So "what ends the dwell" and "what triggers a serve" are the same question.**
The disc is not turning round at the far end; it is being served again from
there, which is consistent with the rack sitting at world `(140, 53)` -- the
far end of the run. bd discr-fnl folds into bd discr-m4x: find `$a9a0`'s
caller and both are answered.

The n=2 correlation with player 2 entering `state_index` 17 now reads as the
opponent *playing* the disc, which is what a serve is.

**Careful with the entry point.** A breakpoint on `$a9a0` did **not** fire in a
180-frame window where `$a9b8` wrote `dir_kind` twice, and `find l $0-$18000
$a9a0` finds no absolute reference. `$a9a0` is only the loop *setup*
(`moveq #$07,d3`); `$aa4a dbf d3,$a9a2` loops back to **`$a9a2`**, which is the
body -- it tests `($0010,a1)` and skips busy slots, so it is scanning the 8
records for a free one. The real entry is above `$a9a0` and is not yet
identified, so "the spawn routine `$a9a0`" in the entries above should be read
as "the slot-fill loop whose body is `$a9a2`". Finding its caller is bd
discr-m4x.

## The tile type word: gate polarity confirmed, second writer found (Part 9)

The walkability gate polarity is settled by `$f634`-`$f64e`:

```
$f63e  tst.w ($00,a1,d0.w)   ; the cell's TYPE word
$f642  bne.b $f648           ; type != 0 -> d0 = $ff
$f644  moveq #$00,d0         ; type == 0 -> d0 = 0
$f64a  bne.w $f650           ; d0 != 0 skips the next instruction
$f64e  st.b  d2              ; ...so type == 0 SETS the blocked flag
```

So **type 0 blocks and non-zero is walkable** -- read it as tile presence, not
occupancy. A hole, not a person standing there.

But something else clears it. In the idle Hatari reference, inside the
275-frame validated window:

| frame | cell | change | |
|---|---|---|---|
| 65 | 6 | `(1,1) -> (0,0)` | destroyed by `$a354` |
| **114** | **14** | **`(1,1) -> (0,1)`** | **type cleared, hp still 1 -- NOT `$a354`** |
| 165 | 7 | `(2,4) -> (2,1)` | damaged -3 |
| 203 | 8 | `(1,4) -> (1,1)` | damaged -3 |
| 273 | 7 | `(2,1) -> (0,0)` | destroyed by `$a354` |

`$a354` only clears the type *after* hp reaches 0, so frame 114 has a second
writer punching a hole with hp intact (bd discr-b4q).

Finding these at all required widening the memdump window: at
`nMemdumpLines = 200` it stopped at `$767f` and cells **13-16 were never
compared** -- the far row, where the player stands (idle cell 15). The differ
skipped the absent bytes silently. It now asserts coverage.

## Two corrections from trace comparison (Part 9)

Both were found by replaying an oracle trace through the Rust core and asking
where it disagreed. Neither was visible from the disassembly alone.

### `$6ca9` is the previous state, not facing

The earlier note read "1 = left, 2 = right; set at `$f5e2`/`$f7f6`". That was an
over-reading: those two handlers are states 1 and 2, so "facing" and "the state
we were just in" take the same values and cannot be told apart from them alone.

In `tests/fixtures/golden.ndjson`, `+$09` takes **exactly the same value set as
`state_index`** -- player 1 {0,1,11,20,23}, player 2 {0,1,2,15,16,18,20} -- and
equals the previous frame's state on **96 of 99** frame pairs:

```
frame  11(0,20)  12(20,20)  13(20,20)  14(20,1)  15(1,1)      (+$09, state_index)
```

At frame 11 the state becomes 20 while `+$09` is still 0; at frame 12 `+$09`
becomes 20. It lags by one frame. Read it as `player_prev_state`.

### `world_z` advances by `dir_kind`, not by a constant +1

The earlier note said "+1 per frame while in flight". That is the `dir_kind = +1`
case. Over the fixture:

| `dir_kind` | `world_z` step | frames |
|---|---|---|
| +1 | +1 | 68 |
| +1 | 0 | 19 (a full-record freeze) |
| -3 | -3 | 11 |
| -3 | -1 | 1 |

So the step is the **`dir_kind` value itself**, which sharpens what that field
is: its sign is the travel direction *and* its magnitude is the per-frame z
step. The freeze frames and the single -1 are not explained -- see bd discr-0fm.

## The steering rule, literally (Part 9)

`$a722`-`$a758`, three cases and no others. `d5` is the aim point, `d0` the
disc's coordinate, `($0006,a5)` the velocity:

```
$a722  cmp.w d0,d5
$a724  bgt -> $a74c   aim > pos:  if vel < +2 then vel += 1     (clamp +2)
$a726  blt -> $a73c   aim < pos:  if vel > -2 then vel -= 1     (clamp -2)
       else  $a728    aim == pos: vel decays TOWARD ZERO by 1
                        $a72c bmi -> $a736 addq  (vel < 0: += 1)
                        $a72e beq -> done        (vel == 0: nothing)
                        $a730      subq          (vel > 0: -= 1)
```

The at-target decay is the whole of the damping. There is **no** gap limiting
and no proportional term: the velocity is a bounded integer nudged one step
per frame, and it unwinds only once the disc is level with the aim point.

## RETRACTED: "the steering block is gated off" -- it aims at PLAYER 2 (Part 9)

An earlier revision of this file claimed the `$a71a` steering block never
fires, on the evidence that with the aim at `$6ca2 - $13` = 98 the rule would
increment `vel_x` on eleven consecutive frames where the ST holds it at -2.
**That was the wrong conclusion from a correct observation.** The block runs;
it is simply not aimed at player 1.

Re-tested against `tests/fixtures/tile_damage.ndjson` with the `$a816` aim,
`$6d22 - $13` (player TWO's X):

```
frames 12..34:  23 of 23 velocity transitions predicted exactly
```

and frame 34 is the at-target decay itself -- p2 X 63, aim 44, disc at 44,
`vel_x` 2 -> 1 -- which is the `$a728` case, not an anomaly. The "unexplained
one-step decay at the dwell" recorded above is explained: it is the steering
rule reaching its target.

`$a7d8` (`$6d22 - 4`) fits a different stretch of the same run, f99..f124,
exactly. So **both player-2 aim variants are live within one round** and the
open question is which is selected when -- not whether the block runs.

Where it does NOT fit:

* **f1..f11**, the descent to the near bound: aim 44 sits above the disc, so
  the rule says raise `vel_x`, and the ST holds it at -2 until the bound flips
  it. The bound governs, not the steering.
* **the dwell** (f35 on): the whole record is frozen, so nothing updates.

The lesson is worth keeping: testing one aim variant and concluding "the block
is gated off" was a claim about the code drawn from a single hypothesis about
its input. bd discr-217 is retargeted from "what gates it" to "which aim
variant is selected when".

## RETRACTED by Part 10: "vel_y is inert in all the evidence we have" (Part 9)

**This section is wrong and is kept for the record.** `$a556 add.w ($08,a5),d1`
integrates `world_y` by `vel_y` unconditionally, and `$a640` decays `vel_y`
toward zero *after* the integration -- so a one-frame impulse is invisible at
the sampling point. See "RETRACTED: vel_y is inert" under the `$a4ea` section
above. What follows is the original text.

Do not model vertical motion as `world_y += vel_y`. In `dumps/disc_trace`
(84 frames) **`vel_y` (+$08) is 0 on every single frame**, while `world_y`
(+$02) changes on 3 frame pairs only, 81 -> 82 -> 83. So:

* `world_x` is integrated by `vel_x` -- verified 47/48 in flight;
* `world_y` is **not** integrated by `vel_y`, and whatever advances it is
  unknown (bd discr-tan);
* the `$a758` vertical steering block never fired for that disc, so its gate
  is unknown too.

A core that integrates `world_y` by `vel_y` will overshoot the aim point and
oscillate. That is a symptom of modelling a rule the evidence does not show,
not a missing damping term.

## Player states validated tier 1 (Part 8)

Handlers from the `$10e2c` jump table; each seen inside a window where the
oracle and Hatari agree byte-for-byte.

```
$6cae = 1   walk left       $f5e2      $6cae = 2   walk right      $f7f6
$6cae = 5   $fb6e (tests fire, btst #7,(a0) at $fb74)
$6cae = 14  $106b2   entered under Right+Fire; idle play never reaches it
$6cae = 20  $1094a   transient entered when walking starts
$6cae = 21  $109aa   $6cae = 24  $10ac4   $6cae = 27  $10c8a
```

```
$6cae = 11  $10554   $6cae = 19  $108f4
$6cae = 23  $10a72   $6cae = 31  $10dda
```

States 16 and 17 are still NOT recorded: they have only ever been seen in an
oracle autopilot run, never in Hatari. See reports/exploration-report.md.

**Grading rule (corrected).** Earlier notes said notes-grade required a
differ-validated window. That conflated two questions. A differ window tests
whether *the oracle* is faithful; it says nothing extra about the game. A state
seen in a **Hatari** memdump trace is the game doing it, and Hatari is the
reference. So: observed in Hatari -> notes-grade. Observed only in the oracle
-> needs a validated window before it can be promoted.

## Ghidra bookmark set

```
$f5d0   player state dispatch (jump table at $10e2c)
$f5e2   state 1 -- walk left      $f658  subq.w #3,$6ca2
$f7f6   state 2 -- walk right     $f86c  addq.w #3,$6ca2
$fe7a   dominant writer of $6ca6 (player Y)
$a4ea   disc update loop entry (lea $6e3e,a5)
$a6b2   disc perspective projection -> screen X/Y
$a722   disc X-velocity steering (clamped [-2,+2])
$aa50   round initialiser: 8 disc records + their sub-records
$8198   VBL handler (the game's per-frame entry point)
$8370   IKBD ACIA handler / joystick decode
$83d2   Timer A PSG streamer; $83fe is its end-of-stream path
$a6c2   disc engine sound trigger (sets $6c5b/$6c5c, arms Timer A)
$a606   disc turn-around: neg.w on the owner/direction field
$a9a0   disc spawn/serve (stores the record, bumps $6d8a)
$a34c   tile damage store; $a354 destroys the cell
$a71a   disc steering, homes on a player's coordinates
```

## How Part 10 was read: Ghidra headless over a RAM image

Everything in the Part 10 sections below came out of Ghidra 12.1.3 running
headless over `seeds/rally_f100.seed` — the 1 MB RAM image of a live match —
loaded as a raw `68000:BE:32` binary at address 0 and seeded with the entry
points this file already knew. `scripts/ghidra/` has the harness; three
commands do the work:

```
scripts/ghidra/import.sh              # one-off: import + analyse (about 90 s)
scripts/ghidra/q.sh xref 6c59         # every reference to an address
scripts/ghidra/q.sh scan a7d8         # every instruction with that operand
scripts/ghidra/q.sh dis a4ea 60       # 60 instructions from there
```

Seeding 70 entry points was enough for auto-analysis to reach the whole game
loop by following calls. `xref` and `scan` differ in an important way: `xref`
uses Ghidra's reference model, `scan` walks every disassembled instruction and
matches operands literally, so it finds `move.l #$a7d8,(a5+$12)` — an address
used as *data* — which the reference model files elsewhere.

**Two rules were kept.** A static read is a hypothesis until a trace shows it,
so each finding below is tagged either **[code+trace]** (the oracle run named
in the section confirms it) or **[code only]** (the instruction is there, no
trace reaches it yet). And retractions are written down rather than edited out.

The oracle grew columns for the fields this phase found — `vy`, `dk` (the
signed `+$0a`), `act`, `own`, `hook`, `dmg` per disc, and `joy_6c59`,
`ai_6da1`, `mode_6da0`, `bonus_6d9a` per frame. The reference run cited below
is 240 frames from `seeds/rally_f100.seed`, whose first 116 frames are inside
the window where that seed was verified against Hatari.

## The control-mode dispatcher: where player 2's input comes from (Part 10)

`$10eac` — immediately after the state jump table — chooses who drives whom.
**[code+trace]**

```
$10eac  tst.b $6da0            ; != 0 -> ONE PLAYER
$10eb0  beq.b $10ed4
$10eb2  tst.b $6cab ; bpl      ; player 1 active?  (bit 7)
$10eb8  lea $6c58,a0 ; bsr $f104      ; p1 = human on joystick 0
$10ec0  tst.b $6d2b ; bpl      ; player 2 active?
$10ec6  bsr $d2cc                     ; RUN THE AI
$10eca  lea $6da1,a0 ; bsr $abb2      ; p2 = the byte the AI just wrote
$10ed2  rts

$10ed4  tst.b $6c97 ; bne $10ef8      ; two players, joysticks swapped?
$10eda  lea $6c58,a0 ; bsr $f104      ; p1 joystick 0
$10ee8  lea $6c59,a0 ; bsr $abb2      ; p2 joystick 1
$10ef8  lea $6c59,a0 ; bsr $f104      ; swapped: p1 joystick 1
$10f0c  lea $6c58,a0 ; bsr $abb2      ;          p2 joystick 0
```

So:

* **`$6da0`** selects one-player mode. It is `$ff` in `rally_f100.seed`.
* **`$6c97`** swaps the two joysticks in two-player mode.
* **`$6cab` (p1+$0b) and `$6d2b` (p2+$0b)** gate control per player, tested
  `tst.b` + `bpl` — **bit 7 set means "may act"**. They are counters, not
  flags: `$10aba addq.b #3,$6cab` (state 23's handler) and `$12d36 subq.b
  #1,$6cab`, mirrored for p2 at `$c3b2`/`$14078`. Read them as a recovery
  timer whose sign bit is the lockout.
* **`$f104` is player 1's control routine and `$abb2` is player 2's.** They are
  different code, not one routine parameterised by player.
* **`$6da1` is the byte the AI synthesises, and it is fed to `$abb2` at exactly
  the position a human joystick byte occupies.** So the AI has no privileged
  channel: it presses the same five bits a person does.

The 240-frame reference run confirms it end to end: `mode_6da0` is 255 on every
frame, **`joy_6c59` is 0 on every frame** — player 2's real joystick byte is
never written in one-player mode — and `ai_6da1` takes ten distinct values,
all of them joystick bit patterns:

```
0    2 (down)   4 (left)   5 (up|left)   6 (down|left)   8 (right)
129 (fire|up)   133 (fire|up|left)   136 (fire|right)   137 (fire|up|right)
```

That answers the architecture half of bd discr-b6x: **whatever writes `$6da1`
IS the opponent, and it is `$d2cc`.**

## The AI is a priority rule table with a random gate (Part 10)

`$d2cc`, in full. **[code+trace]**

```
$d2cc  lea $6da1,a0 ; clr.b (a0)      ; start from "no buttons"
$d2d2  bsr $cea6                      ; sensor pass (not yet decoded)
$d2d6  movea.l $6da2,a6               ; a6 = the rule table
$d2da  tst.w (a6) ; beq $d324         ; word 0 terminates
$d2de  clr.w d6 ; clr.w d2
$d2e2  move.b (a6)+,d6                ; priority
$d2e4  move.b (a6)+,d2                ; random threshold
$d2e6  movea.l (a6)+,a2               ; TEST   routine
$d2e8  movea.l (a6)+,a3               ; ACTION routine
$d2ea  movea.l (a6)+,a4               ; BEHAVIOUR identity / continuation
$d2ec  cmpa.l $6da6,a4  ; beq skip    ; already doing this -> skip
$d2f2  cmp.w  $6daa,d6  ; ble skip    ; priority <= current -> skip
$d2fa  move.b $6c5d,d0
$d2fe  add.b  $6ab5,d0                ; += low byte of the frame counter
$d302  move.b d0,$6c5d                ; the PRNG is one accumulating byte
$d306  cmp.w  d2,d0     ; bgt skip    ; random > threshold -> skip
$d30a  jsr (a2)                       ; TEST; d0 == 0 means "fires"
$d30c  tst.w d0 ; bne skip
$d310  lea $6dac,a1 ; move.l a1,$6dfc
$d318  jsr (a3)                       ; ACTION -- writes bits into $6da1
$d31a  move.l a4,$6da6                ; remember the behaviour
$d31e  move.w d6,$6daa                ; and its priority
       bra $d2da                      ; next entry
$d324  tst.l $6da6 ; beq rts
$d32a  movea.l $6dfc,a1 ; movea.l $6da6,a2 ; jsr (a2)   ; else CONTINUE
$d334  rts
```

Each table entry is **14 bytes**: `byte priority, byte threshold, long test,
long action, long identity`. A word of 0 ends the table. `$6da2` holds the
table base — nothing in the disassembled image writes it, so the initialiser
that does has not been found; in `rally_f100.seed` it is **`$efa8`**, and the
table there has **20 entries**:

```
 #  entry     prio thresh  test     action   identity
 0  $efa8      50   255    $e0d8    $e214    $e290
 1  $efb6      30   255    $e158    $e214    $e290
 2  $efc4      20   200    $d4ea    $d6a2    $e222
 3  $efd2      20   150    $d554    $d672    $e222
 4  $efe0      10   100    $d5fe    $d672    $e222
 5  $efee      12   230    $d6b4    $d6da    $e244
 6  $effc      10    90    $dd68    $deea    $e274
 7  $f00a      10    90    $dd68    $df58    $e274
 8  $f018      10    90    $de8e    $deea    $e274
 9  $f026      10    90    $de8e    $df58    $e274
10  $f034      10    90    $de12    $deea    $e274
11  $f042      10    90    $de12    $df58    $e274
12  $f050      10    90    $ddd4    $deea    $e274
13  $f05e      10    90    $ddd4    $df58    $e274
14  $f06c      10    90    $ddc4    $deea    $e274
15  $f07a      10    90    $ddc4    $df58    $e274
16  $f088      10    90    $da84    $deea    $e274
17  $f096      10   100    $da84    $df58    $e274
18  $f0a4       9    60    $da04    $df1c    $e274
19  $f0b2       8    50    $dff6    $e04a    $e290
20  $f0c0      terminator
```

Structural readings that follow directly:

* **Priority is a latch, not a sort key.** `$6daa` holds the priority of the
  behaviour currently running and a rule only fires if it *beats* that number.
  So a committed behaviour cannot be interrupted by an equal or lower one, and
  the four routines that `clr.l $6da6` / `clr.w $6daa` (`$e236`, `$e266`,
  `$e282`, `$e29e` — the identity routines themselves) are how a behaviour
  releases the latch when it is finished.
* **The threshold is a per-rule reaction probability out of 255.** Entries 0
  and 1 (priorities 50 and 30) are 255 — unconditional, so they are the
  reflexes. The eight pairs at priority 10 are 90/255 ≈ 35%, and the two
  lowest are 60 and 50. That is where "the AI gets tougher" most plausibly
  lives, and it is a table in RAM, so a per-rank table is exactly the shape the
  code would take. **Not yet demonstrated: only one table has been seen.**
* **The PRNG is `$6c5d += $6ab5` — the accumulating low byte of the frame
  counter.** It is shared: `$d07a`, `$da0e` and `$df8c` advance the same byte.
  So the AI's randomness is a deterministic function of frame history, which is
  why the oracle reproduces it at all.
* **Rules 6..17 are eight tests each paired with two alternative actions**
  (`$deea` and `$df58`), same priority and same threshold, consecutive in the
  table. The first to pass its random roll wins, so the pair is a coin flip
  between two responses to the same situation.

What is **not** decoded yet: the 11 distinct test routines, the 7 action
routines, `$cea6`'s sensor pass, and what `$6dac`/`$6dfc` carry. bd discr-b6x
stays open for those, retargeted from "find the AI" to "name each rule".

## The disc update loop `$a4ea`, in full (Part 10)

This is the routine `disc-core`'s `disc::step` mirrors, and reading it resolves
five open beads at once. **[code+trace]**

```
$a4ea  lea $6e3e,a5 ; moveq #7,d3          ; 8 records, stride $42
$a4f0  tst.b ($10,a5) ; beq next           ; +$10 == 0  -> slot is FREE
       ... copies the sprite record through +$1a / +$3e ...
$a534  tst.b ($10,a5) ; bpl next           ; +$10 bit 7 clear -> do not simulate
$a53c  move.w (a5),d0                      ; d0 = world_x  (+$00)
$a53e  move.w ($02,a5),d1                  ; d1 = world_y  (+$02)
$a542  move.w ($04,a5),d2                  ; d2 = world_z  (+$04)
$a546  tst.l ($12,a5) ; beq $a552
$a54c  movea.l ($12,a5),a0 ; jsr (a0)      ; the per-disc HOOK
$a552  add.w ($06,a5),d0                   ; world_x += vel_x
$a556  add.w ($08,a5),d1                   ; world_y += vel_y
$a55a  add.w ($0a,a5),d2                   ; world_z += dir_kind
$a55e  tst.b ($11,a5)                      ; the OWNER byte
       ... per-owner housekeeping on $6d8a/$6d0a ...
$a58e  cmp.w #$9b,d0 ; ble $a5a6           ; x > 155
$a594    clr.l ($12,a5) ; neg.w ($06,a5) ; d0 = $9b ; d4 = d2 ; a1 = $4f00
$a5a6  tst.w d0 ; bpl $a5ba                ; x < 0
$a5aa    clr.l ($12,a5) ; neg.w ($06,a5) ; d0 = 0   ; d4 = d2 ; a1 = $4f00
$a5ba  cmp.w #$4f,d2 ; ble $a5fe           ; z > 79  -- the FAR wall
$a5c0    clr.l ($12,a5) ; neg.w ($0a,a5) ; d2 = $4f ; d4 = d2 ; a1 = $4eb6
$a5d0    tst.b ($11,a5)
$a5d6      owner != 0: dir_kind := -1 ; bsr $9f5e      ; far tile grid
$a5e2      owner == 0: if $6ca0.b != 1 -> st ($11,a5)
                       $6d8a-- $6d8c-- $6d0c++ $6d0a++
$a5fe  tst.w d2 ; bpl $a640                ; z < 0   -- the NEAR wall
$a602    clr.l ($12,a5) ; neg.w ($0a,a5) ; d2 = 0   ; d4 = d2 ; a1 = $4f4a
$a612    tst.b ($11,a5)
$a618      owner == 0: dir_kind := +1 ; bsr $a24c      ; near tile grid
$a624      owner != 0: if $6ca0.b != 1 -> clr.b ($11,a5)
                       $6d0a-- $6d0c-- $6d8c++ $6d8a++
$a640  tst.w ($08,a5)                      ; VEL_Y DECAYS TOWARD ZERO
$a644  beq $a652
$a646  bmi $a64e -> addq.w #1,($08,a5)
$a648            -> subq.w #1,($08,a5)
$a652  bsr $10fd8                          ; player 1's hit test
$a656  bsr $c826                           ; player 2's hit test
$a65a  bsr $9b3e
$a65e  move.w d0,(a5) ; move.w d1,($02,a5) ; move.w d2,($04,a5)   ; write back
$a668  ... perspective projection -> +$0c / +$0e ...
$a6ba  tst.w d4 ; bmi done                 ; d4 >= 0 -> a bound was hit
$a6be  bsr $aae8 ; ... play the sample at a1
```

### `disc+$10` is the active byte and `disc+$11` the owner — un-waive both

`+$10` is tested twice: `beq` for "free" and `bpl` for "simulate", so it is a
byte whose **bit 7 means live**. It reads `$ff` on both live slots and `0` on
all six free ones across the whole reference run, and `$a9a2 tst.b ($10,a1)` in
the slot-fill loop is the same test. `+$11` reads `0` on both live slots and is
the byte `$a55e`, `$a5d0` and `$a612` branch on.

So `discs[n].active` and `discs[n].aim` are **mirrored ST fields, not models**,
and the "the ST encoding of an unused slot is unknown" note in
`docs/state-schema.md` is wrong. That half of bd discr-m4x is closed.

The owner polarity is *not* settled. At the far wall an owner of 0 becomes `$ff`
and simultaneously `$6d8a--`, `$6d8c--`, `$6d0c++`, `$6d0a++`; at the near wall
`$ff` becomes 0 with the four counters moving the other way. Which of the two
values names which player is a guess until a trace shows a disc changing hands,
and no trace does yet — 240 frames of `own` are all 0.

### The bounds: `world_x` in 0..155, `world_z` in 0..79 — [code only]

Four bounds, each with the same three-part response: **clear the hook, negate
the velocity, clamp the coordinate, and set `d4` so a sound plays.** So the
"floor at `world_x == 0` that sign-flips `vel_x`" that `disc-core` inferred from
golden frames 10-12 is the real rule, and the **ceiling it deliberately did not
invent is at `$9b` = 155** (bd discr-1q7). The z bounds are 0 and `$4f` = 79.

`world_z` was observed running 0..54, not 0..79, so the upper z bound is a code
read with no trace behind it. `world_x` reaches 151 in the seed, never 155.

### RETRACTED: "vel_y is inert -- do not model `world_y += vel_y`"

The Part 9 section above says a core that integrates `world_y` by `vel_y` is
"modelling a rule the evidence does not show". **`$a556 add.w ($08,a5),d1` is
that rule, and it is unconditional.** The observation behind the retracted claim
was correct — `vel_y` is 0 at every sampling point — and the inference from it
was wrong, for a reason the code makes obvious:

**`vel_y` is decayed toward zero by 1 at `$a640`, *after* the integration and
before the sample.** A single-frame impulse of +1 therefore moves `world_y` by 1
and is back to 0 by the time the VBL handler is reached. It is structurally
invisible at the sampling point.

The reference run shows it directly. At frames 113-115 the hook `$a816` is
installed on disc 0 and `world_y` goes 81 -> 82 -> 83 while `vy` samples 0 on
every one of those frames:

```
frame  hook   wy  vy
  113  a816   81   0
  114  a816   82   0
  115  a816   83   0
  116  a816   83   0
```

So bd discr-tan's answer is `$a556`, `world_y += vel_y`, with the caveat that
**what sets `vel_y` is the hook, and the hooks are not fully decoded** — the
81->82->83 pattern is consistent with the hook writing +1 on three frames, and
that specific claim is still an inference.

### bd discr-217 answered: the steering "gate" is the hook pointer `disc+$12`

`disc+$12` is a longword function pointer, called at `$a54c` before the
integration and **cleared by every one of the four bounds** and by `$a276` in
the tile-damage path. Three routines are ever installed in it, and `scan` finds
every site:

| installed | by | inside |
|---|---|---|
| `$a71a` (aims via `$6ca2`, player 1's X) | `$113e2` | `$10fd8`, **player 1's hit test** |
| `$a7d8` (aims via `$6d22 - 4`) | `$cb70`, `$cbae` | `$c826`, **player 2's hit test** |
| `$a816` (aims via `$6d22 - $13`) | `$cc1e` | `$c826`, player 2's hit test |

That is the whole selector. The steering block is not gated by a flag: **it runs
exactly while a hook is installed, a player's hit test installs it, and any wall
clears it.** Which of `$a7d8` and `$a816` p2's test installs depends on where in
`$c826`'s cascade of range checks the disc was caught — `$cb70` is the first
`vel_x`-side branch, `$cc1e` a later one.

The reference run shows `hook` taking `0`, `$a7d8` and `$a816` on disc 0 within
120 frames, which is why the Part 9 retraction found `$a816` fitting one stretch
and `$a7d8` another: **both are live in one round because each is installed by a
different catch.**

### bd discr-5w5 answered: the collision test is `world_z` crossing a wall

There is no geometric disc-vs-tile test. The disc reaches a wall — `z < 0` or
`z > 79` — and the wall routine decides which cell it struck from the disc's
`(world_x, world_y)`:

```
$a24c  lea $7bfe,a0
$a250  move.b ($04,a0,d0.w),d5      ; d5 = colTable[$7c02 + world_x]
$a254  cmp.w #$46,d1 ; ble $a25c
$a25a  addq.b #4,d5                 ; world_y > 70 -> the far row
$a25c  ext.w d5 ; lsl.w #3,d5       ; x8 -- the tile stride
$a260  lea $7616,a0                 ; THE NEAR GRID
$a264  move.w ($02,a0,d5),d6        ; the cell's HP word
```

So `d5` is `colTable[$7c02 + world_x]`, plus 4 when `world_y > $46`, times 8.
The same `$7bfe` table the player's `grid_cell` uses, read at offset +4 rather
than +0 — and the row threshold is `$46` = 70, not the player code's 14,
because a disc's `world_y` runs around 81 while a player's runs 18/25.

**There are two tile grids.** `$9f5e` is `$a24c` instruction-for-instruction
with two substitutions: `lea $7596,a0` instead of `$7616`, and `$6d1c` instead
of `$6d9a`. So `$7596` is the far wall's grid and `$7616` the near one, and each
player has their own bonus-code word. `disc-core` and the differ have only ever
looked at `$7616`. **[code only]** — no trace has covered `$7596`.

## `$6d9a` is the active bonus code, NOT a difficulty rank (Part 10)

The standing hypothesis was that `$6d9a` tested against 1, 2 and 3 was the
interview's three ranks. **It is refuted, and by one instruction:**

```
$8240  tst.w $6d9c ; beq $8250
$8246  subq.w #1,$6d9c            ; a countdown, every VBL
$824a  bne $8250
$824c  clr.w $6d9a                ; timer expired -> the code goes away
```

A per-match rank is not decremented to zero by the VBL handler. `$6d9a` is a
**timed effect currently in force**, and `$a24c` is where one is picked up:

```
$a292  andi.w #$80,d6 ; beq $a30c     ; bit 7 of the cell's HP word?
$a298  move.w ($02,a0,d5),d6
$a29c  andi.w #$0f,d6
$a2a0  move.w d6,($02,a0,d5)          ; strip bit 7 -- the cell is spent
$a2a8  bsr $9956
$a2ac  move.w $6e3a,d0
$a2b0  move.w d0,$6d9a                ; the code
$a2b4  subq.w #1,d0 ; lsl.w #2,d0 ; lea $9aa2,a0
$a2be  move.w (a0,d0),$6d9e           ; its payload
$a2c4  move.w ($02,a0,d0),$6d9c       ; its duration in frames
$a2ca  clr.w $6e3a ; clr.w $6e38
```

The table at `$9aa2`, four bytes per code, as it reads in the image:

| code | `$6d9e` | `$6d9c` (frames) | what the code gates |
|---|---|---|---|
| 1 | 5 | 0 (no timer) | `$a314 cmpi.w #1` applies the disc's `+$16` damage a second time |
| 2 | 0 | 500 (~10 s) | `$c09c` serves with `dir_kind` = -5 instead of `$6d8e` |
| 3 | 3 | 0 (no timer) | `$a32e`'s second damage path; also read by `$d0a0`/`$d0ca`/`$d158` in the AI |
| 4 | 0 | 1000 (~20 s) | `$c9b4`, `$c9c8` in player 2's hit test |
| 5 | 0 | 1000 (~20 s) | `$cb56`, `$cb78`: the catch reach becomes a flat `$32` = 50 instead of `$6d32` |

Codes 1 and 3 have **no** timer and instead put 5 and 3 into `$6d9e`, so they
are consumable counts rather than durations — which is why four separate sites
(`$a32a`, `$a340`, `$111a6`, `$111bc`) `clr.w $6d9a` after acting on it.

This closes three beads at once and reframes a fourth:

* **bd discr-z8m** — `$6d9a` is not a damage multiplier variable, it is the
  bonus code, and doubling the damage is what code 1 happens to do.
* **bd discr-dc0** — the "second writer that sets and clears bit 7 of a tile's
  HP word" is this. **Bit 7 marks a cell as carrying a bonus**, and `$a29c
  andi.w #$0f` is the clear, on pickup. The `(1,5) -> (1,133)` transition the
  bead was filed against is a bonus being *placed*; the writer that places it
  has not been found.
* **bd discr-b4q** — "a second writer clears the tile type without zeroing hp"
  is the same instruction family: `$a29c` rewrites the HP word without touching
  the type, and `andi.w #$0f` on an HP of 1 with bit 7 set gives 1 back, so the
  frame-114 `(1,1) -> (0,1)` needs the *type* writer, still unidentified.
* **The interview's three claims** — tougher AI, tiles take more hits, more
  discs — do not map onto `$6d9a`. Tiles taking more hits is code 1 and code 3;
  more discs is `$6d8a`/`$6d8c`; a tougher AI would be a different rule table at
  `$6da2`, whose writer has not been found. Recorded as three separate leads,
  not one resolved rank.

`bonus_6d9a` is 0 on all 240 frames of the reference run, so **every row of that
table is [code only]**. A trace in which a disc strikes a bit-7 cell is now the
highest-value fixture this project does not have.

## bd discr-m4x closed: what triggers a serve (Part 10)

`$c06e` has **zero** references — like `$a9a0` before it, it is not an entry
point but a block reached by falling through. It sits inside `FUN_0000abb2`,
**player 2's control routine**, which dispatches on `$6d2e` (p2's state index)
through a table:

```
$abb2  movea.l $6d4a,a2
$abb6  tst.b $6d2e ; bne $afb0
...
$afb0  move.b $6d2e,d0 ; ext.w ; lsl.w #2,d0
$afb8  lea ($1732,pc),a1
$afbc  movea.l (a1,d0.w),a1
$afc0  jmp (a1)                     ; -> $c068 for one of the states
```

and the block itself gates on the animation cursor:

```
$c068  move.b #$0f,$6d29
$c06e  cmpi.l #$4602,$6d5a          ; is p2's animation AT the release frame?
$c076  bne.w $ac40                  ;   no -> just advance the animation
$c07a  ... build the disc record from p2's position and input ...
$c0c0  bsr.w $a972                  ; SERVE
$c0c4  move.b #$11,$6d2e            ; p2 state := 17
```

So a serve is not triggered by a timer or by the disc: **player 2's control
routine enters a throw state, the throw animation plays, and the disc is
released on the single frame where `$6d5a` — the animation-sequence pointer —
equals `$4602`.** `$a972` has 12 call sites, nine of them elsewhere in `$abb2`,
so the same release happens from several throw states.

And in one-player mode the input that puts p2 into that state came from
`$6da1`, which is to say: **the AI presses fire, and five frames of animation
later a disc appears.** bd discr-fnl's "the dwell exit coincides with p2
entering state 17" and bd discr-m4x's "what triggers a serve" were the same
sentence read from two ends.

## The AI's mechanism: rules write continuations, not button presses (Part 10)

`$d2cc`'s loop (above) calls a rule's ACTION and then remembers the rule's
IDENTITY routine in `$6da6`. Reading one action and two identities shows what
those three pointers per table entry are actually for. **[code only]**

The action does not touch `$6da1` at all. It writes a small record into a
buffer, through the cursor `$6dfc` which `$d310` points at `$6dac`:

```
$e214  move.l #$e30a,(a1)+    ; a CONTINUATION routine
$e21a  move.w d1,(a1)+        ; parameter 1  (the test left them in d1/d2)
$e21c  move.w d2,(a1)+        ; parameter 2
$e21e  clr.l (a1)+
$e220  rts
```

and the identity routine, which `$d332` calls every frame while the behaviour is
latched, re-runs that continuation until its precondition fails:

```
$e222  cmpa.l $6e00,a5 ; bne $e232   ; still the same disc record?
$e228  tst.l (a1)      ; beq $e232   ; still a continuation to run?
$e22c  movea.l (a1),a2 ; jsr (a2)    ; run it -- this is what writes $6da1
$e230  rts
$e232  clr.l $6da6                   ; otherwise DROP THE LATCH
$e236  clr.w $6daa
$e23a  move.l #$6dac,$6dfc           ; and reset the plan cursor
```

So the three pointers are **test / plan / keep-going**: a rule that fires
compiles a two-parameter plan into `$6dac`, and its identity routine executes
that plan once per frame and is also the thing that decides the behaviour is
finished. That is why priority is a latch rather than a sort key -- the identity
routine holds `$6daa` up until it releases it.

`$6da6` in `rally_f100.seed` is `$e244`, the identity of table entry 5.

### The two unconditional reflexes

Entries 0 and 1 are the only ones with threshold 255, so they are the reflexes.
Both open with the same four-way guard -- **do nothing at all while player 2 is
in state `$15`, `$16`, `$1d` or `$1e`** (21, 22, 29, 30), which is presumably
mid-animation:

```
$e0d8  cmpi.b #$15,$6d2e ; beq out      (and $16, $1d, $1e)
```

**Entry 0, priority 50: "the floor under me is gone."**

```
$e0f8  move.w $6d30,d1        ; player 2's grid_cell
$e0fc  subi.w #$9,d1 ; bmi out          ; 9 is the floor bank's base
$e102  lsl.w #3,d1
$e104  lea $759e,a2           ; the FAR grid, one cell in
$e108  move.w ($02,a2,d1),d1  ; that cell's hp word
$e10c  andi.w #$7f,d1 ; bne out         ; only fires when hp (bonus bit masked
                                        ; off) is ZERO
$e114  ... $6d30 - 9 indexes byte tables at $1556 and $155e ...
```

It fires only when the cell player 2 is standing on has been reduced to zero,
and then reads a per-cell table at `$1556`/`$155e` -- an escape route. Highest
priority in the table, and unconditional: **not falling through the floor is the
opponent's first concern.**

**Entry 1, priority 30: "a disc is in my window -- play it."** It walks the 8
disc records and applies four range tests to the first live one:

```
$e178  lea $6e3e,a2 ; moveq #7,d2
$e17e  tst.b ($10,a2) ; bpl next         ; only a simulated slot
$e186  d0 = $6d24 + $6d40               ; 99 + p2+$20  -> 80
$e18e  d1 = disc+$02 (world_y)
$e192  if d1 <  d0 -> next              ; too low
$e198  d0 += $6d42                      ; + p2+$22 (17) -> 97
$e19c  if d1 >  d0 -> next              ; too high
$e1a2  d1 = disc+$04 (world_z)
$e1a6  if d1 <= $6d26 -> next           ; not yet at player 2's depth
$e1ae  d1 = $6d22 - 8 + $6d3c           ; an X window around player 2
```

So the reflex is a **box test in three dimensions**: `world_y` inside a band
whose height and depth come from player 2's own record (`+$20`, `+$22`),
`world_z` past player 2's own `world_y`, and `world_x` inside a window around
player 2's `world_x`. Every threshold is a per-player field rather than a
literal, which is exactly the shape a difficulty rank would use -- and remains a
hypothesis, because only one set of values has been observed.

The remaining 18 entries -- 11 distinct tests, 7 actions, the sensor pass
`$cea6`, and the eight priority-10 test/action pairs that read like a coin flip
between two responses to one situation -- are **not decoded**. bd discr-b6x
stays open for them.

## There are TWO 16-cell tile banks, not one 17-cell grid (Part 10)

**Partly retracted (falling-and-floor-loss 1).** There are two banks, but each
has **17** entries of 8 bytes: 0 unused, 1..8 hit points, 9..16 walk copies.
They overlap by one entry. The far bank's 16 is `$7616`, the same words as the
near bank's 0; the near bank's 16 is `$7696`. Both are tile 8's walk copy:

* seed memory, `tests/fixtures/banks.ndjson`: both read `(1,1)`;
* match setup `$9e92`-`$9ec6` copies 16 entries from `$6296` to `$759e` and to
  `$761e`, so it writes `$7616` and `$7696`;
* the floor check `$10f68`/`$c7b6` tests `$761e`/`$759e + 8*(cell-1)` for cells
  up to 16, and the drawing loop at `$122e6` reads 8 entries from `$765e`;
* a destroy claims the struck cell + 8 (`$a3a6 lea $7656`, far `$a15a lea
  $75d6`), which for tile 8 is `$7696` or `$7616`.

The far-wall claim is read from the code; no recording has made it. In
`disc-core` the shared entry is `tiles_far[16]` and `tiles[0]` is unused.

`$9f5e` reading `$7596` where `$a24c` reads `$7616` put a second grid on the
board; entry 0 of the AI table pins down the layout. `$7596 + 16 * 8 = $7616`,
so the two banks are adjacent and identically shaped, and the seed reads them as
two plausible boards rather than one board and some noise.

The indices that address them come out at:

| who | index | where |
|---|---|---|
| a disc at the near wall (`$a24c`, `d5`) | 1..8 | `$7616` |
| a player's `grid_cell` (`$f836`) | 9..16 | `$7616` for player 1 |
| player 2's own cell (`$e104`) | `$6d30 - 9`, so 0..7 | `$759e`, i.e. `$7596` one cell in |

**Retracted, see the head of this section** (kept as the record of the
reasoning): **This makes `disc-core`'s `TILE_CELLS = 17` wrong.** A bank is 16 cells; the
17th (`$7616 + 16*8` = `$7696`) is the first word past the end of the near bank
and has never been part of the grid. It happens to read `(1,1)`, so nothing has
ever noticed. Every tile event ever observed was at index 6, 7, 8 or 14, all
inside the bank, so no result depends on it -- but the differ and the fixture
both carry one word that is not a tile, and the far bank has never been carried
at all. bd discr-ovl.3 and bd discr-ovl.5.

## The player state machine, decoded (Part 10b)

`$f104` is player 1's control routine and its first two instructions are the
whole architecture. **[code+trace]**

```
$f104  movea.l $6cca,a2
$f108  tst.b $6cae ; bne $f5d0     ; state != 0 -> dispatch
       ; state == 0 falls through: THE IDLE PATH IS INLINE
$f110  d0 = $6cba ; clr.w $6cba ; $6ca2 += d0    ; apply the animation's X delta
```

**State 0 is not a table entry.** Entry 0 of `$10e2c` is a null longword; the
idle behaviour is the code after the `bne`. That is why nine phases of tracing
never found a "state 0 handler".

### Every handler ends in the same animation tail, and that tail is the clock

`$f1c4`, reached by a `bra` from the bottom of every state handler:

```
$f1c4  a1 = $6cda              ; the animation SEQUENCE CURSOR
$f1c8  a1 = (a1)               ; -> this cell's frame block
$f1ca  copy 20 bytes of it into $6ce4, $6cd6, $6cb6, $6cba, $6cbc, $6cc0,
                               $6cb4, $6cb5
$f1ea  a1 = $6cda
$f1ee  subq.w #1,$6ce2         ; frames left on this cell
$f1f2  bne $f1fc
$f1f4  addq.l #6,a1            ; expired -> the next cell, six bytes on
$f1f6  $6ce2 = ($04,a1)        ;   and its hold count
$f1fc  tst.l (a1) ; bne $f218  ; a zero longword TERMINATES the sequence
$f202  a1 = $2c78              ; ended: fall back to the idle sequence
$f206  $6ce2 = ($04,a1) ; $6cda = a1
$f210  move.b #$00,$6cae       ;   and the state becomes 0
$f218  $6cda = a1 ; rts
```

So an animation sequence is a list of **six-byte cells -- a four-byte frame
pointer and a two-byte hold count -- ending in a zero longword**, and *running
off the end of a sequence is what changes state*. `$f1c4`'s own ending goes to
state 0; state 20's copy of the tail (`$1099a`) writes `$6caa` instead.

`$6cda` (the cursor) and `$6ce2` (the count) were listed
`excluded:rendering` in `docs/state-schema.md` before this. **They are not
rendering. They are the state machine's clock**, and that entry is now
`waived:discr-75o`.

Two consequences worth stating separately:

* **`$6cba` is a per-frame X delta lifted out of the animation frame block** and
  applied by the idle path at `$f118`. Some movement is authored in the
  animation data rather than in code. The walk states do their own `subq.w #3`
  on top.
* **The whole 32-state machine is one mechanism**, not 32 unrelated handlers.
  What is still missing for the other 28 is only their sequence data and what
  each handler does on the way.

### `$6ca9` is the state whose handler last ran — bd discr-xfw answered

Every handler's *first* instruction stamps its own state number:

```
$f5e2  move.b #$01,$6ca9      (state 1, walk left)
$f7f6  move.b #$02,$6ca9      (state 2, walk right)
$1094a move.b #$14,$6ca9      (state 20, the turn)
$109aa move.b #$15,$6ca9      (state 21)
$f1c0  clr.b  $6ca9           (the idle path, when the joystick reads zero)
```

A handler may then change `$6cae` before the frame is over, so at the sampling
point `$6ca9` holds *the state that ran this frame* and `$6cae` holds *the state
that will run next*. That is the one-frame lag, exactly. It is not a facing flag
and not quite "the previous state" either -- 1 and 2 look like left and right
only because those happen to be the two walk states.

### The turn transient, frame for frame

`golden.ndjson` frames 10-14 read `0, 20, 20, 20, 1` and every step of that is
now accounted for:

```
$f260  btst #2,(a0) ; beq $f2b2        ; LEFT
$f266  tst.b $6ca9  ; bne $f296        ; already mid-something -> skip the turn
$f26c  $6cde = $2a8a                   ; the sequence to run AFTER the turn
$f274  $6caa = 1                       ; the pending state
$f27a  a1 = $2f7e ; $6ce2 = ($04,a1)   ; the turn sequence: ONE cell, hold 4,
$f284  $6cda = a1                      ;   then a zero terminator
$f288  $6cae = $14
$f292  bra $f1c4                       ; and run the tail in the SAME tick
```

`$2f7e` in the image is one cell with a hold of **4** followed by the
terminator. The entering tick runs the tail too, so the count is already 3 when
the frame is sampled; three more handler runs take it to 0, the cursor reaches
the terminator, and `$1099a` writes `$6caa` into `$6cae`. **Three sampled frames
of state 20, then the walk** -- which is what the fixture shows at f11-f13, and
again at f29-f31 when the stick is released (`$f7b8` clears `$6caa` first, so
the pending state is 0).

The `tst.b $6ca9; bne` at `$f266` is why the transient plays from a standing
start and not mid-move: the idle path clears `$6ca9` on every frame the joystick
reads zero.

Leaving a walk is a whole-byte test, not a bit test: `$f654 cmpi.b #$04,(a0);
bne $f7b8`. Anything other than exactly Left ends the walk.

### What this bought

`disc-core` models states 0, 1, 2 and 20 as of Part 10b, which is every state
player 1 reaches in either fixture before its hit test `$10fd8` fires. Both
fixtures now run **51 ticks** with nothing resynced but `players[1].*`, against
10 before. Supplying the discs instead, the player half alone reaches 63 and
stops where `$10fd8` puts player 1 into state 11 and moves its `world_y` --
which is bd discr-ovl.1's other half.

## Player 2's state table is at `$c6ec`, not `$10e2c` (Part 10b)

`$afb8 lea (...,pc),a1` in `$abb2` resolves to **`$c6ec`**, a second 32-entry
table with the same shape as player 1's at `$10e2c` -- entry 0 null, 31 handler
addresses in `$afc2`..`$c69a`. Entry 15 is `$c068`, which is the block that
contains the serve at `$c06e`. So **the serve is player 2's state 15**, and
`$c0c4 move.b #$11,$6d2e` moves it to state 17 on the frame the disc leaves.

## The serve, completed: two throw states and where every field comes from (Part 10c)

Part 10 decoded `$c068`, player 2's state 15. There is a second one, and the
fields it builds are now checked against both fixtures rather than read only.
**[code+trace]**

### `$c0fe` is state 16, the same code with two constants swapped

`$c6ec` entry 16 is `$c0fe`, and it is `$c068` line for line with exactly two
differences:

| | state 15 (`$c068`) | state 16 (`$c0fe`) |
|---|---|---|
| animation-cursor gate | `$c06e cmpi.l #$4602,$6d5a` | `$c104 cmpi.l #$45da,$6d5a` |
| `world_x` | `$c07e subi.w #$09,d0` | `$c114 addq.w #$03,d0` |
| the `$6d29` id it stamps | `$0f` | `$10` |

Everything else -- `world_y` 81, `world_z` = `$6d26 - 1`, the `$6d8e` dir_kind,
the `$6d9a == 2` override, the up-bit `vel_y`, the left/right `vel_x`, and
`move.b #$11,$6d2e` afterwards -- is identical. Six more `bsr $a972` sites exist
inside `$abb2` (`$b462`, `$b47a`, `$b492`, `$b512`, `$b52a`, `$b542`), so there
are further throw states with further parameter builds; these are the two the
fixtures exercise.

Golden frame 76 is the state-16 serve and it fits exactly: player 2 at `x` 49
puts the disc at 49 + 3 = **52**, which is what the trace reads, where the
state-15 offset of -9 would have given 40.

### The rest of the slot fill: `$a9b8`-`$a9cc`

The Part 9 transcription stopped at `$a9b4`. The four instructions after it are
where three long-standing unknowns were hiding:

```
$a9b8  st     ($10,a1)          ; active := $ff
$a9bc  clr.b  ($11,a1)          ; owner  := 0
$a9c8  move.l a2,($12,a1)       ; the steering hook, from $6d4a (player+$2a)
$a9cc  move.w $6d90,($16,a1)    ; damage := the thrower's +$70
```

**`disc+$16` comes from `player+$70`** -- `$6d90` reads 3 for player 2 and
`$6d10` reads 1 for player 1, the same magnitudes as their `+$6e` dir_kinds. So
a player's throw carries one number that is at once its depth speed and its
damage. `docs/state-schema.md` used to say where `$a9a0` got the damage from was
not recovered; it is `$6d90`.

### The animation cursor is the gate, and it is `player+$3a`

`$6d5a` is player 2's `+$3a` -- the same animation sequence cursor as player 1's
`$6cda`, the one the Part 10b state machine runs. So the serve is not gated on a
timer or on the disc: **it fires on the single frame of the throw animation
where the cursor reaches one exact value.** The oracle emits `+$3a` now, and the
fixtures show it plainly:

```
golden  f49 state 15 anim $45fc     f73 state 16 anim $45d4
        f50 state 15 anim $45fc     f74 state 16 anim $45d4
        f51 state 15 anim $4602 <-  f75 state 16 anim $45da <-
        f52 state 17 anim $4602     f76 state 17 anim $45da
```

### `$6da1` is written and consumed inside one VBL

A measurement that matters for any replay. `$6c58` is written by the IKBD
interrupt handler asynchronously, so the byte sampled at the VBL entry of frame
N is the byte frame N's work will consume. **`$6da1` is not**: `$10ec6 bsr
$d2cc` writes it and `$10ece bsr $abb2` consumes it two instructions later, both
inside the same VBL, so the byte a frame's work uses only becomes visible at the
*next* sampling point.

Measured rather than assumed: at `tile_damage.ndjson` frame 51 the sampled
`$6da1` is `$81` (fire + up), and the disc served on frame 52 has `vel_y` 0 --
which the up bit would have made -5. Frame 52's byte is `$80`, which serves 0.
`tracecheck` therefore drives player 2 from the frame it is predicting, and
player 1 from the frame it starts at, and says so.

## The hit test `$10fd8`, and the whole golden fixture (Part 10d)

Player 1's hit test is called from the disc loop at `$a652`, **between the
integration and the write-back**, which is the detail that makes it work: it
receives the three candidate coordinates in `d0`/`d1`/`d2` and can put the disc
back where it struck. **[code+trace]**

```
$10fd8  tst.b $6cac ; bne out            ; already out of energy
$10fe0  d5 = ($04,a5)                    ; the z it is LEAVING
$10fe4  tst.w ($0a,a5) ; bmi $10ffc
        dir_kind >= 0:  out unless d5 <  $6ca6 and d2 >= $6ca6
        dir_kind <  0:  out unless d5 >  $6ca6 and d2 <= $6ca6
                                         ; i.e. it CROSSED the player's depth
$1100c  tst.b ($11,a5)                   ; owner: states $12/$13/$1b branch away
$11030  state 7..10 -> the RACKET path at $11044
$110fc  d0 inside [px - 8 + $6cbc, that + 8 + $6cbe] ?
$11118  d1 inside [$6ca4 + $6cc0, that + $6cc2] ?
$11178  $6d16 -= ($16,a5); below 0: clamped to 0, st $6cac
$111ce  neg.w ($0a,a5) ; d2 += it ; clr.l ($12,a5)
$111da  and then a state, chosen by the one it interrupted
```

Two things about it are worth stating on their own.

**The box comes out of the animation.** `$6cbc`, `$6cbe`, `$6cc0` and `$6cc2`
are four of the words `$f1ca` copies out of the current animation cell's frame
block every frame, so **the hit box changes shape as the sprite does**. Player 1
reads `[-3, 11, -20, 18]` standing and `[-4, 11, -19, 16]` on the first frame of
being knocked down. `$6ca4` -- the constant 99 Part 9 identified -- is the
vertical origin the box is measured from.

**The struck state is chosen by the state it interrupted** (`$111da`):

| interrupted state | what happens |
|---|---|
| 1, 2, 3, 4, `$15`, `$16` | the state is kept; `$11256` forces an outgoing disc to `dir_kind` +1 |
| anything else, disc going away | `$11210`: animation `$2d60`, **state 12** |
| anything else, disc coming back | `$11226`: animation `$2d50`, **state 11**, and `$1123a` writes the disc's `dir_kind` to exactly **+1** |

That last write is why golden frame 64 shows `dir_kind` going -3 to +1 rather
than the +3 the `neg.w` at `$111ce` produced two instructions earlier.

### `player+$76` is energy, and `player+$0c` is "out"

`$11178`-`$111c6` reads `$6d16`, subtracts the striking disc's `+$16`, stores it
back; `$111c4 bpl` skips the rest unless the result went below 0, where it is
clamped to 0 and `$111ca st $6cac` marks the player out. (Retracted: "at 0, the
player is out". A strike leaving exactly 0 does not, `match_hits.ndjson`.) Player 1's
energy across the golden fixture is **5, then 2 after the first strike, then 0
after the second** -- damage 3 each time, from the thrower's `player+$70`.

Two bonus branches sit in that path and neither is modelled, because no trace
carries a bonus code: `$1117c` skips the subtraction entirely when the code is 4
(**a shield**) and `$11188` applies it a second time when the code is 1.

### States 11, 12 and 23, and what actually paces them

State 11 (`$10554`) is four instructions of substance:

```
$10554  move.b #$0b,$6ca9
$10560  d0 = the current animation cell's frame block
$10562  cmp.l $6ce4,d0 ; beq $f1c4      ; unchanged since last frame -> nothing
$1056a  cmpi.w #$02,$6ca6 ; ble         ; floor
$10574  subq.w #1,$6ca6                 ; else sink one row
```

**A knocked-down player sinks one row per animation *cell*, not per frame.**
`$6ce4` holds the block `$f1ca` copied last frame, so the comparison is "has the
sequence advanced". `$2d50` is two cells of four frames each, which is exactly
the 18, 17, 17, 17, 17, 16, 16, 16 the fixture reads across frames 63-70, and
the sequence running out at frame 71 puts the player back in state 0. State 12
(`$1057c`) is the same code with `addq` and a ceiling of `$19`.

`$6ce4` is not written when a sequence is loaded, so a player struck again
while already in the knockdown restarts at cell 0 and finds its block still
there: no row is lost for that cell (`match_whole_st_14_204`, row 359).

A depth handler (states 5 and 6) reached with fire held alone and a disc in
hand goes to `$f306`, which only runs the tail (`$f30a`); the sequence's
terminator there returns the player to idle (`match_whole_st_32`, row 381).

State 23 (`$10a72`) is entered from the idle path when `$6cac` is set --
`$f11c tst.b $6cac; bne $f170`, which loads `$2d70` and writes `$6cae = $17`.
Its handler is a **variant of the animation tail** and the difference is the
whole point: it tests for the terminator *before* copying, and on reaching it
does not change state. It bumps `$6cab` by 3 and `$6c83` by 1 and returns. So
**state 23 is terminal** -- the round is over for that player.

### What this bought

`disc-core` now reproduces **the whole of `tests/fixtures/golden.ndjson`**: 99
ticks, no divergence, with only `players[1].*` resynced. Player 1's walk, both
turn transients, both strikes, the energy 5 -> 2 -> 0, the death sequence, and
the disc's entire flight including two serves, a floor bounce and two returns.

### Still not decoded, in the same routine

**The racket path, `$11030`-`$110a8`.** States 7..10 catch the disc in a second,
wider box built from `$6cc6`/`$6cc8` and add `$6cc4` to its `vel_x`.
bd discr-ovl.1.

**CORRECTED in Part 11: `$113e2` is NOT in the racket path.** It is player 1's
own anticipation cascade -- the exact mirror of player 2's `$cb2c`-`$cc9a`, with
`$6cb2` for the reach, `$e` = 14 for the row threshold and `$7616` for the bank.
The racket path installs nothing. That mattered because it made discr-ovl.1's
"player-1 half" look like an unreachable block when it is in fact the same
cascade already decoded for player 2 with three constants swapped.

## A tile bank is eight tiles held twice, and destruction is delayed (Part 10e)

The frame-119 anomaly in `tests/fixtures/tile_damage.ndjson` -- a cell's type
cleared while its hp stayed 1, which `$a354` cannot do -- had been open since
Part 8 as bd discr-b4q. **[code+trace]**

It was found with a new tool rather than more reading: `--watch LO HI` on the
oracle reports every write into a range with the PC that made it. One run over
the whole of both banks, 215 frames, gives the complete census:

```
$ ./oracle/disc-oracle --seed seeds/diff.seed --frames 215 \
      --trace /dev/null --watch 0x7596 0x7696
watch frame  69  pc $00a34c  write.w $007648 = $0000     cell 6 hp
watch frame  69  pc $00a354  write.w $007646 = $0000     cell 6 type
watch frame 118  pc $014bb8  write.w $007686 = $0000     cell 14 type   <--
watch frame 169  pc $00a34c  write.w $007650 = $0001     cell 7 hp
watch frame 207  pc $00a34c  write.w $007658 = $0001     cell 8 hp
```

Five writes in 215 frames, and exactly one of them is not the damage path.

### `$a3a6` explains the whole layout

The destroy path does not stop at `$a354`. It spawns an effect:

```
$a354  clr.w (a0,d5)             ; hp reached 0 -> clear the type
       ... the destruction sample ...
$a382  bsr $9956
$a388  lea $779e,a2              ; THE effect record -- there is one
$a38c  tst.b (a2) ; bne $a3b2    ; already busy? then no animation at all
$a390  st (a2)                   ; claim it
$a392  lea ($58,pc),a0           ; = $a3ec, a sprite table indexed by d5
$a396  move.l (a0,d5),($08,a2)
$a39c  move.l ($04,a0,d5),($0c,a2)
$a3a2  clr.w ($02,a2)
$a3a6  lea $7656.w,a0            ; $7616 + 8 * 8
$a3aa  adda.w d5,a0              ;   + the struck cell's byte offset
$a3ac  move.l a0,($04,a2)        ; -> the cell the effect will clear
```

`$7656` is **eight cells past `$7616`**. Put that beside the two index formulas
and the layout closes:

```
a disc's cell   ($a250)  = column(world_x + 4) + (4 if world_y > $46)   1..8
a player's cell ($f836)  = 8 + column(world_x) + (4 if world_y > 14)    9..16
```

**Cells 1..8 and 9..16 are the same eight tiles.** 1..8 is the record the disc's
damage path writes; 9..16 is the copy the movement code `tst.w`s for
walkability. That is why a fresh round reads hp 4 or 5 in the eight low cells
and a dummy hp of 1 in all eight high ones -- the high copy only ever needs a
type. Both banks are laid out the same way, `$7596` for player 2 and `$7616` for
player 1.

### The collapse, tick by tick

`--watch 0x779e 0x77b0` over the same run gives the effect's whole life:

```
tick  69  $a390  st $779e             claimed, busy = $ff
          $a3ac  $77a2 = $7686        target: the struck cell + 8
tick  70  $14c7a $77aa advances       the frame cursor, one entry of the
 ..  117                              $5be4 list per tick -- 48 of them
tick 117  $14c76 addq.b #2,(a6)       the list ran out: busy = $01, POSITIVE
tick 118  $14bb2 subq.b #3,(a6)       -> $fe
          $14bb8 clr.w (a0)           THE WALKABILITY COPY IS CLEARED
          $14c76 addq.b #2,(a6)       -> $00, the slot is free again
```

The busy byte is a three-state machine in one byte: `$ff` = animating (negative,
so `$14bac bmi` sends it to the blitter), `$01` = animation done, `$00` = free.
The list at `$5be4` has **48 entries** before its zero terminator, which is
where the 48 comes from; the clear lands on the tick after, so a tile's
walkability survives its own destruction by **49 ticks**.

Two consequences worth stating plainly:

* **There is one collapse slot, not a queue.** `$a38c tst.b (a2); bne $a3b2`
  means a second tile destroyed while one is still collapsing gets no animation
  -- and, since the clear lives in the animation, **its walkability copy is
  never cleared at all**. Nothing in the code queues a second one. That is a
  game quirk, not a simplification of one.
* **The type word is cleared and the hp word is not**, which is exactly the
  `(1,1) -> (0,1)` the fixture reads and the reason the anomaly looked like a
  contradiction: the low copy's hp went to 0, the high copy's hp was never 4 to
  begin with.

## Each player has FOUR throw states, and two of them are running smashes (Part 10e)

`move.w #$51,d0` -- the first instruction of every serve parameter build --
appears exactly **eight** times in the image, four per player. Player 2's are
`$b426`, `$b4d6`, `$c084` and `$c118`, reached from `$c6ec` entries 3, 4, 15 and
16; player 1's are `$fa44`, `$faf4`, `$1078c` and `$10820`, from `$10e2c`'s same
four. **[code+trace]**

They are one routine written four times with three constants swapped:

| state | ST | animation gate | `world_x` | sideways step | wind-up |
|---|---|---|---|---|---|
| 3 | `$b3ee` | `$4754` | `p2.x - $b` | 2 | `subq.w #1,$6d22` per frame, then `-$a` at `$4742`, stamping `$6d29 = 3` |
| 4 | `$b4a0` | `$471a` | `p2.x + 4` | 2 | `addq.w #1,$6d22` per frame, then `+$a` at `$4708`, stamping `$6d29 = 4` |
| 15 | `$c068` | `$4602` | `p2.x - 9` | 1 | none, `$6d29 = $f` |
| 16 | `$c0fe` | `$45da` | `p2.x + 3` | 1 | none, `$6d29 = $10` |

So **3 and 4 are running smashes** -- the player slides one unit a frame toward
the wall during the wind-up, jumps ten at one animation frame, and the disc
leaves with twice the sideways step -- and **15 and 16 are the standing
throws**. Each pair is left and right.

`tile_damage.ndjson` frame 190 is a state-4 smash: player 2 at `x` 85 puts the
disc at 89 with `vel_x` **4**, where a standing throw would have given 2.

### And the column table is 160 bytes, not 152

Recorded because it cost a frame. `$7bfe` is four blocks of forty giving 1, 2,
3, 4 -- **160 bytes** -- and then zeros. An earlier note here said 152, which
was a short dump, and the consequence was precise: a disc at `world_x` 151,
which the `$9b` ceiling allows, reads index 155, and treating the table as 152
long made `disc_cell` give up on exactly the frame `tile_damage.ndjson` destroys
a cell (208). Outside the table the byte is 0, the same "not in the arena" value
the player's own lookup produces.

## `$c826`'s anticipation cascade: what installs the steering hooks (Part 10f)

Player 2's hit test is `$10fd8` mirrored -- same crossing test, same owner
check, same states 7..10 racket path, same body box, with `$6d2c`/`$6d26`/
`$6d2e`/`$6d22`/`$6d46` for player 1's `$6cac`/`$6ca6`/`$6cae`/`$6ca2`/`$6cc6`.
What player 1's does **not** have is the tail. **[code+trace]**

`--watch` over the disc-0 hook word counts the writers across 215 frames:

```
$ ./oracle/disc-oracle --seed seeds/diff.seed --frames 215 \
      --trace /dev/null --watch 0x6e50 0x6e54
     28 $00cb70      install $a7d8 -- start tracking
      1 $00cbae      state 27: reach
      1 $00cc1e      install $a816, state 18: step across
      2 $00a276      cleared by the tile-damage path
      1 $00a5aa      cleared by the world_x clamp
      2 $00a602      cleared by the world_z clamp
      2 $00a9c8      set by the serve, from $6d4a
```

**`$113e2`, player 1's racket install, never fires** -- neither player ever
swings at a disc in either fixture.

The cascade, `$cb2c`-`$cc9a`:

```
$cb2c  tst.b $6d2e ; bne out            ; only from state 0
$cb34  cmpi.b #$7,$6d29 ; beq out
$cb3e  tst.w ($0a,a5) ; bmi/beq out     ; only a disc travelling AWAY
$cb4a  tst.b ($11,a5) ; bne out         ; only one owner value
$cb52  d5 = $6d26 - $6d32               ; own depth minus own reach...
$cb56  ...or minus $32 under bonus code 5
$cb6a  if d2 < d5 -> out                ; not deep enough yet: nothing at all
$cb70  move.l #$a7d8,($12,a5)           ; START TRACKING
$cb78  d5 += reach ; d5 -= $c ; if d2 < d5 -> out
$cb96  d5 += 2      ; if d2 > d5 -> out ; a two-unit deep window
$cb9e  d5 = $6d22 - 3
       a ladder on the disc's X either side of d5, mirrored:
         within $c of it        -> $cbae  REACH
         $f past it             -> $cbae  REACH
         further, but not $22   -> probe the cell $c over
         further still          -> out
$cbae  keep $a7d8, animation $466a, state $1b = 27
$cc1e  install $a816, animation $4612, state $12 = 18
```

Note that **`$cb70` fires whether or not either state is entered** -- 28 times
against one each of `$cbae` and `$cc1e`. Tracking a disc and committing to a
response are separate decisions.

### The choice between reaching and stepping across

`$cc02`-`$cc1c` is a small piece of real judgement:

```
$cbdc  d6 = $6d22 - $c            ; twelve units over
$cbe4  if d6 < 8 -> $cc16         ; off the arena -> reach
$cbea  d6 = colTable[d6] + 8 ; if $6d26 > $3a: d6 += 4
$cc02  cmp.w $6d30,d6 ; beq $cc1a ; already standing there -> step
$cc0a  lea $7596,a0 ; tst.w (a0,d6) ; bne $cc1a  ; walkable -> step
$cc16  d6 = 0  -> reach
$cc1a  d6 = -1 -> step across
```

**Step across only if the cell twelve units over is somewhere you could stand**,
otherwise just reach. The row threshold is `$3a` = 58, not the movement code's
14, because a player's own `world_y` is 54. Both fixtures exercise the decision
once each and in opposite directions: `tile_damage.ndjson` frame 21 steps across
(state 18) and frame 111 reaches (state 27).

### State 18's handler, `$c196`

```
$c196  move.b #$12,$6d29
$c19c  if $6d5a is $4624 or $4634 -> $c1b4, else just advance the animation
$c1b4  btst #7,(a0) ; beq out          ; fire must be HELD
$c1bc  btst #1,(a0) ; bne out          ; down must not be
$c1c4  if $6d8a == $6d8c -> out        ; the two disc counters must differ
$c1d0  subq.w #6,$6d22                 ; step six units left
$c1d4  animation $45f0
$c1e2  move.b #$f,$6d2e                ; and into state 15, the standing throw
```

So the intercept is: play the reach animation, and on the one frame it reaches
`$4624`, if fire is still held, commit -- **six units left in a single step**,
straight into a throw. `golden.ndjson` frame 39 has the cursor at `$4624` and
frame 40 has player 2 at `x` 57 from 63, in state 15.

`disc-core` stops there, because `$6d8a` and `$6d8c` are the possession counters
the disc loop moves at four sites and this crate does not model.
`// UNKNOWN: see bd discr-b6x`.

### Every handler stamps `$6ca9`, so that much is universal

A small thing with a large effect. Every entry in either table opens by writing
its own index to `player+$09` -- `$f5e2` writes 1, `$f7f6` 2, `$10554` `$0b`,
`$1057c` `$0c`, `$1094a` `$14`, `$109aa` `$15`, `$10a72` `$17`, `$10ac4` `$18`,
`$c196` stamps `$6d29` and its own state via the same shape. So `disc-core`
stamps it once for all 32 entries, **including the 25 whose behaviour is not
modelled**, and `players[n].facing` is then correct for every state either
player reaches. Only state 0 differs: its inline path *clears* the byte, and
only when the joystick reads zero (`$f1c0`).

## bd discr-0fm CLOSED: the dwell was a caught disc (Part 10g)

`disc+$10`'s four writers, from `--watch 0x6e4e 0x6e4f` over 215 frames:

```
frame  33  pc $00caae  write.b $006e4e = $03     player 2 catches it (state 18)
frame  33  pc $012588  write.b $006e4e = $02       and the countdown's first step
frame  34  pc $012588  write.b $006e4e = $01
frame  35  pc $012588  write.b $006e4e = $00       free
frame  51  pc $00a9b8  write.b $006e4e = $ff     the serve claims the slot
frame 123  pc $00cb1e  write.b $006e4e = $03     caught again (state 27)
...
```

and on the golden programme one more:

```
frame  97  pc $00a570  write.b $006e4e = $03     the ROUND ENDED
```

So the byte's whole life is:

| PC | what |
|---|---|
| `$a9b8` | `st` -- the serve claims a free slot |
| `$caae` | `addq.b #4` -- player 2 catches it from state 18 |
| `$cb1e` | `addq.b #4` -- ...or from state 27 |
| `$a570` | `addq.b #4` -- the round is over, clear the board |
| `$012588` | `subq.b #1` -- the **render pass** counts a retired slot down |

`$ff + 4` is `$03`, and `$012582`'s countdown runs in the same tick as the
catch, so a caught disc reads 2, 1, 0 over the next three frames and its record
never moves again. **The "dwell at `world_z` 54" was a disc that had been
caught.** Not a `world_z` phase, not an anomaly, and nothing to do with the
`$4f` bound. `disc-core` models all four writers and `discs[n].active` is a
compared row.

**Once per loop iteration, not once per pass** (round-rules 4): `$012582`
runs in the render pass, so an iteration with two passes counts a retired slot
down once. The simulation counted per pass until the pause and escape recording
(`match_keys.ndjson`) showed it; `handover` then went from 222 to 269 agreeing
ticks.

The countdown living in `$012582` -- the render routine, which draws a live disc
and counts down a retired one -- is why nine phases of reading `$a4ea` never
found it.

### The catch, and what missing it costs

`$c826`'s head is `$10fd8`'s, and after the owner check three of player 2's own
states get a catch window before the body box is reached:

```
$c860  state $12 -> $ca96      ; the intercept's catch: x within $6d22 +/- $1a
$c86a  state $13 -> $cad0      ; not modelled -- no fixture reaches state 19
$c874  state $1b -> $cb06      ; the reach's catch: x in [$6d22 - $10, + $20]
```

A catch is two instructions -- `addq.b #4,($10,a5)` and `subq.w #1,$6d8a` -- and
**missing it falls through to the strike** (`$cab8`/`$cb28` branch on to
`$c934`, the mirror of `$110fc`). Reach for a disc, miss, and it hits you. State
18's miss also sets state 17 first (`$cac6`).

### `player+$0d` ends a round

`$a564 tst.b $6d2d; bne $a570` -- the disc loop retires every disc in play when
the *other* player's `+$0d` is set, and `$f1b4 st $6d2d` sets it three
instructions after player 1 enters the death state. So a round ends by clearing
the board, and `golden.ndjson` frame 97 is exactly that: player 1 hit state 23
at frame 97 and disc 0 was retired on the same tick, by `$a570` rather than by a
catch.

## Player 2's state 18 handler, and the one stub in 64 states (Part 10g)

`$c196`, the commit half of the intercept:

```
$c196  move.b #$12,$6d29
$c19c  if $6d5a is $4624 or $4634 -> commit; otherwise just run the animation
$c1b4  btst #$7,(a0) ; beq out           ; fire must still be HELD, not an edge
$c1bc  btst #$1,(a0) ; bne out           ; and down must not be
$c1c4  if $6d8a == $6d8c -> out          ; already at the disc cap
$c1d0  subq.w #6,$6d22                   ; six units left, in a single step
$c1d4  animation $45f0
$c1e2  move.b #$f,$6d2e                  ; and straight into state 15
```

`$6d8c` is the cap on `$6d8a`, never written anywhere in the image: **4 for
player 2 and 0 for player 1**, whose count is also 0 -- so player 1 can never
throw from this state, which is consistent with it never throwing in either
fixture.

`btst #$7,(a0)` wants the fire bit as a **level**, not the edge the walk
handlers see (`$f606`/`$f81a` consume it with `bclr`), which is why
[`crate::Input`] carries both.

### State 17 is the only handler in either table with no body

Comparing each of the 64 table entries with the next handler in address order
finds exactly one four-byte stub per player, and it is **state 17** in both:
`$1089a bra $f1c4` and `$c192 bra $ac40`. It stamps nothing, so it is the one
exception to "every handler writes its own index into `player+$09`" -- and the
fixtures show it plainly: player 2's `+$09` holds 15 for all seven frames it
spends in state 17 after a throw.

Leaving state 17 is the shared animation tail running out, which needs the
sequence the entering state loaded -- `$45f0` after an intercept, `$462e` after
a missed catch. `disc-core` carries hold counts for the four sequences it has
transcribed and no more, so that is where the fully-compared run now stops.
`// UNKNOWN: see bd discr-75o`.

## The animation tables, and how a handler names a sequence (Part 10h)

The state machine's clock needed the tables themselves, and recovering them
turned up one thing worth knowing: **a handler does not always load the start of
a table.** `$c1d4 lea $45f0,a1` picks a cell partway into the block that begins
at `$45ea`, and the sequence then runs forward from there to the same zero
terminator. So a sequence is identified by *the cursor a handler loads*, not by
a table base.

Recovering them from the image is mechanical once you know that a real cell is
`(a plausible frame pointer, a small hold)` -- the packed tables sit adjacent, so
walking backwards from a known cell stops on the previous table's terminator,
and the hold field is what tells them apart: a real hold is 4, 6, 48 or 80,
whereas a frame pointer read as a hold is five figures.

The eleven sequences either fixture touches, all cross-checked against the `lea`
that loads them:

| ST | cells | holds | loaded by |
|---|---|---|---|
| `$2c78` | 16 | 6,6,6,6,**48**,6,6,6,**48**,6,6,6,**48**,6,6,6 | `$f202` -- player 1 standing |
| `$2a8a` | 6 | 4 x 6 | `$f296` -- player 1 walking left |
| `$2b0e` | 6 | 4 x 6 | `$f22a` -- player 1's state 5 |
| `$2d50` | 2 | 4, 4 | `$11226` -- knocked down |
| `$2d60` | 2 | 4, 4 | `$11210` -- knocked upward |
| `$2d70` | 16 | 4 x 16 | `$f1a0` -- out of energy |
| `$2f7e` | 1 | 4 | `$f27a` and three others -- the turn transient |
| `$468c` | 16 | the same shape as `$2c78` | player 2 standing |
| `$4612` | 4 | 6 x 4 | `$cc26` -- player 2 stepping across |
| `$466a` | 5 | 6, 6, 4, 4, 4 | `$cbb6` -- player 2 reaching |
| `$45f0` | 5 | 4 x 5 | `$c1d4` -- when the intercept commits |
| `$462e` | 2 | 6, 6 | `$cab8` -- a missed catch |

The three 48-frame holds in the idle sequence are the standing animation's
pauses, and they are why an idle player's `+$09` sits still for so long.

### `$45f0` is why state 17 ends when it does

Twenty frames of animation -- five cells of four -- shared between state 15 and
the state 17 that follows the serve. `golden.ndjson` spends twelve frames in
state 15 and seven in state 17, and the sequence runs out on the twentieth tick,
which is where `$ac8c` writes state 0. **A serve does not load a new sequence**:
`$c068`'s release path is `bsr $a972; move.b #$11,$6d2e; bra $ac40`, so state 17
inherits whatever state 15 was running, and the throw animation finishing is what
ends the follow-through.

That is the general shape of the whole machine, now that all the pieces are in
one place: a state loads a sequence, its handler runs each frame, the sequence's
holds pace whatever the handler does, and the sequence running out is the
transition. Nothing in it is a timer.

## Player 2's remaining handlers: the shape, and where the grind starts (Part 10i)

`--watch` over `$6d22` gives every writer of player 2's `world_x` across the
golden programme, which is the whole of what is left to transcribe on that field:

```
frame  0..5   pc $00b038   -3 per frame      state 1, walk left        modelled
frame 10..20  pc $00abc6   +0               the IDLE PATH's X delta    NOT modelled
frame 39      pc $00c1d0   -6               state 18's commit          modelled
frame 59      pc $00abc6   -4               the idle path again
frame 59      pc $00ae84   -4               state 16's ENTRY           NOT modelled
frame 83      pc $00abc6   -4               the idle path
frame 84      pc $00b24e   +3               state 2, walk right        modelled
frame 89      pc $00ae84   -4               state 16's entry again
```

Two things are missing, and both are now located to the instruction.

### `player+$1a` is a per-frame X delta the idle path consumes

```
$abbe  move.w $6d3a,d0        ; p1: $f110 move.w $6cba,d0
$abc2  clr.w  $6d3a           ;     $f114 clr.w  $6cba
$abc6  add.w  d0,$6d22        ;     $f118 add.w  d0,$6ca2
```

`player+$1a` is one of the words `$f1ca` copies out of the current animation
cell, so **some movement is authored in the animation data**, applied by the
idle path and cleared as it is used. Part 10b noted this and it is still not
modelled; it is the only reason player 2's `world_x` moves while it is standing
still. It needs one more fed column (`player+$1a`), in the same category as the
hit box.

### Every throw entry probes a cell and picks between two throws

The pattern repeats verbatim in at least three places -- `$cc02` (the
anticipation cascade), `$adf0` and `$ae54` -- and it is worth stating once
because everything left to transcribe is a variation on it:

```
d0 = own world_x +/- <offset>          ; $adce is +$d, $ae94 is -$26
if d0 outside 8..$98      -> not standable
d0 = colTable[d0] + 8 ; if own world_y > $3a: d0 += 4
if d0 == own grid_cell    -> standable
if own bank[d0] type != 0 -> standable
```

**CORRECTED in Part 10j.** The two probes are two arms of one rule, not two
rules with opposite polarity: `$adb2`-`$adc6` picks which side to probe from the
joystick (or from `player+$08`, the side of the last throw), and both arms then
ask *should I go left?* -- probing right and finding nowhere to go means yes
(`$ae0a beq $ae70`), and probing left and finding somewhere to go also means yes
(`$ae6e beq $ae0e` falls through to `$ae70`). State 16 steps left and throws;
`$ae0e` is state 15, which steps right and throws.

State 16's entry itself is four instructions:

```
$ae70  lea $45c2,a1 ; $6d62 = ($4,a1) ; $6d5a = a1
$ae7e  move.b #$10,$6d2e         ; state 16
$ae84  subq.w #4,$6d22           ; and step four units left
$ae88  st $6d28
```

So the remaining work on player 2 is **transcription, not discovery**: for each
of the states the fixtures reach, `--watch` the field it moves, `--disasm` the
writer, transcribe the probe and the offset, measure. The fully-compared run
moves a handful of ticks per handler. What is *not* yet located is what states 3
and 4 do during their wind-up, and player 2's strike and racket halves -- which
mirror `$10fd8`'s and are already modelled for player 1.

## Player 2's throw decision, and golden reproduced with nothing waived (Part 10j)

Three small reads finished the golden fixture off completely.

### `$ad82`-`$ae2a`: how player 2 decides to throw

```
$ad82  cmpi.b #$80,(a0) ; beq out      ; fire ALONE does nothing
$ad8a  btst #$1,(a0) ; bne $af50       ; fire+down goes elsewhere
$ad92  if $6d8a >= $6d8c -> out        ; already at the disc cap
$ad9e  if $6d29 == 1 -> $ae90          ; walking left  -> the smash chooser
$ada8  if $6d29 == 2 -> $aef0          ; walking right -> the other one
$adb2  btst #$2,(a0) ; bne $adca       ; LEFT held  -> probe RIGHT
$adba  btst #$3,(a0) ; bne $ae2e       ; RIGHT held -> probe LEFT
$adc2  tst.b $6d28 ; bne $ae2e         ; neither: the last throw's side picks
$ae70  state 16: sequence $45c2, x -= 4, st  $6d28     ; step LEFT and throw
$ae0e  state 15: sequence $45ea, x += 4, clr $6d28     ; step RIGHT and throw
```

**Retracted in part** (bd discr-1e1.1.1.9): `player+$08` is not only "the last
throw's side". Every walk entry writes it too, turn or not: `clr.b` going left
(`$ad0a`/`$ad26`, player 1 `$f28e`/`$f2aa`), `st` going right
(`$ad5e`/`$ad7a`, `$f2e2`/`$f2fe`). The shields (`$af6c`, `$af90`) and the hit
test (`$cc3a`, `$ccb4`) write it as well. Missing the walk writes sent
`match_score`'s player 2 right where the ST throws left (row 105).

So **states 15 and 16 are the same throw stepping opposite ways**, which is also
why their serves offset differently -- `p2.x - 9` for 15 and `p2.x + 3` for 16,
measured after the sidestep. `player+$08` records which way the last one went,
and it is what breaks the tie when the stick is not pushed either way.

The probe is [`can_stand`]'s, the same one the anticipation cascade uses, and its
row threshold matters: **`$3a` = 58 while a player's own `world_y` is 54**, so
the probe lands in the near row where `grid_cell` puts the player in the far one.
The cells therefore differ, the bank lookup decides, and reading that threshold
as the movement code's 14 makes the whole decision come out backwards.

`$6d29` -- which is `player+$09`, the same byte as the state stamp -- routes a
*walking* player somewhere else entirely: `$b1e0`-`$b1f8` in the walk handlers
send a fire press to `$ad82`, which sees the walk's own stamp (1 or 2) and goes
to `$ae90` or `$aef0`, the **running smash** choosers for states 3 and 4.
`tile_damage.ndjson` frame 162 is one: player 2 walking right with fire enters
state 4 and starts sliding a unit a frame. Not modelled.

### `tst.b (a0)` is a whole-byte test, and `$80` is not empty

`$f1ba tst.b (a0); beq $f1c0` is what clears `player+$09` in the idle path, and
it tests the **whole** input byte. A byte of `$80` -- fire held with no direction
-- is non-zero, so it does *not* reach the clear, and the stamp from whatever the
player was doing stays put. `tile_damage.ndjson` frame 60 is exactly that: the
AI holds `$80`, the byte keeps the 15 the throw left there, and a model that
treats "no direction bits" as "no input" drops it to 0 on a frame the ST leaves
alone.

### `player+$1a` is an X delta the idle path consumes

```
$abbe  move.w $6d3a,d0      ; p1: $f110 move.w $6cba,d0
$abc2  clr.w  $6d3a         ;     $f114 clr.w  $6cba
$abc6  add.w  d0,$6d22      ;     $f118 add.w  d0,$6ca2
```

One of the words `$f1ca` copies out of the animation cell, read and cleared once
per frame. It is the only reason a standing player's `world_x` moves, and nothing
recomputes `grid_cell` after it -- so a probe on the same frame compares against
the cell from the frame before.

### What that adds up to

`tests/fixtures/golden.ndjson` reproduces **99 of 99 ticks with nothing waived
and nothing resynced** -- every compared row of *both* players, including all
five of player 2's. The idle fixture reaches 161 of 214 on the same terms and
stops at the running smash.

## The running smash, and which handlers stamp `player+$09` (Part 10k)

### 28 of 31 handlers stamp, and the three that do not are 3, 4 and 17

Reading the **first instruction of all 64 handlers** -- 32 per player -- settles a
question this file got wrong twice, and both tables give the same answer:

| | |
|---|---|
| 28 states | open with `move.b #<their own index>,player+$09` |
| state 3 | `$fa0c` / `$b3ee` open with `cmpi.b #$3,player+$09` -- they **read** it |
| state 4 | `$fabe` / `$b4a0`, the same, mirrored |
| state 17 | `$1089a` / `$c192` open with `bra` -- the stub has no body |

State 0 is not in either table; its inline path *clears* the byte, and only when
the whole input byte is zero.

So `player+$09` does double duty: a stamp for 28 states, and for the two smashes
**a latch** -- "have I already lunged?". Part 10f called the stamp universal and
Part 10g called it universal-except-17; both were right about most states and
wrong about ones the fixtures spend time in. Deriving it from 64 first
instructions costs one script and cannot be wrong the same way.

### The smash: run, lunge, latch, release

```
$b4a0  cmpi.b #$4,$6d29 ; beq $b4c2      ; latched -> skip the slide
$b4a8  addq.w #1,$6d22                   ; else slide one unit a frame
$b4ac  cmpi.l #$4708,$6d5a ; bne $b4c2
$b4b6  addi.w #$a,$6d22                  ; at that frame, lunge ten more
$b4bc  move.b #$4,$6d29                  ; and latch, which stops the slide
$b4c2  cmpi.l #$471a,$6d5a               ; the release frame
```

State 3 mirrors it exactly: `subq.w #1`, `-$a`, lunge at `$4742`, release at
`$4754`. `tile_damage.ndjson` frames 162-165 are the slide -- `world_x` 59, 60,
61, 62 -- and frame 190 is the release, which was already modelled and is why
that serve carries `vel_x` 4.

### Getting into one: `$ae90` and `$aef0`

A fire press inside a walk (`$b1e0`-`$b1f8`) goes to the throw decision at
`$ad82`, which reads the walk's own stamp in `player+$09` -- 1 or 2 -- and routes
to the chooser for that direction. Each chooser is one probe:

```
$aef0  d0 = $6d22 + $26 ; ... can_stand? ; yes -> state 4, sequence $46f0
$ae90  d0 = $6d22 - $26 ; ... can_stand? ; yes -> state 3, sequence $472a
```

`$26` is **38 units** -- far enough that the question is "is there room for the
whole run", not "is the next step safe". No room falls back to the standing
throw's own 13-unit probe.

Three probes in the game now, all the same predicate and all differing only in
reach: **13** units for a standing throw (`$adce`/`$ae32`), **38** for a running
smash (`$aef4`/`$ae94`), and **12** for the intercept's step-across (`$cbe0`).

### Both fixtures now reproduce completely

`tests/fixtures/golden.ndjson` 99 of 99 and `tests/fixtures/tile_damage.ndjson`
214 of 214, **with nothing waived and nothing resynced** -- every compared row of
both players, every tick. `mise run core-check`'s four runs are four clean runs.

## There are FOUR steering hooks, not three (Part 11)

A fixture minted to look for a swing found something else: `$a78e`, a fourth
routine in `disc+$12`, which no earlier trace had ever installed.

```
$a78e  move.w $6ca2,d5 ; subq.w #4,d5    ; player 1's SHALLOW aim
$a794  cmp.w d0,d5 ; bgt/blt ...          ; the same three-case rule
```

With it the set is symmetric, two per player, and the pairing is exact:

| hook | aim | axes | installed by |
|---|---|---|---|
| `$a71a` | `$6ca2 - $13` | X, then `$a758`'s Y | `$113e2` |
| `$a78e` | `$6ca2 - $04` | **X only** | `$11334`, `$11372` |
| `$a7d8` | `$6d22 - $04` | **X only** | `$cb70`, `$cbae` |
| `$a816` | `$6d22 - $13` | X, then `$a854`'s Y | `$cc1e` |

So each player's cascade installs its shallow hook when it starts tracking a
disc (`$11334` / `$cb70`) and again if it only reaches (`$11372` / `$cbae`), and
its deep hook when it commits to stepping across (`$113e2` / `$cc1e`). One
routine, mirrored.

`disc_core::SteerHook` had three variants and `tracecheck`'s pointer mapping
**panics** on an unrecognised one rather than silently steering at nothing. That
choice is what turned a missing variant into a loud failure the first time a
trace installed `$a78e`, instead of a quiet mis-steer nobody would have noticed.

### And player 1's cascade is the same code with three constants swapped

```
                      player 1            player 2
reach                 $6cb2 (12)          $6d32 (26)
row threshold         $e  = 14            $3a = 58
own bank              $7616               $7596
shallow / deep hook   $a78e / $a71a       $a7d8 / $a816
```

The row threshold differs because each player probes at its own depth: player 1's
`world_y` is 18 and player 2's is 54. Everything else about the cascade --
`$11340`-`$113ee` against `$cb2c`-`$cc3e` -- is instruction for instruction the
same.

## Player 2's strike, and two asymmetries in otherwise-mirrored records (Part 11b)

`$c934`-`$ca10` is `$110fc`'s mirror: the same four comparisons against the same
animation-derived hit box, the same energy dock, the same bounce. Two things
about it are **not** mirrored, and both are traps.

### The owner gate is inverted

```
$1116e  tst.b ($11,a5) ; bne $111ce     ; player 1: non-zero SKIPS the dock
$c9a6   tst.b ($11,a5) ; beq $ca06      ; player 2: zero SKIPS it
```

Read together they say one thing: **the disc's owner byte says whose energy is at
risk.** 0 docks player 1, anything else docks player 2. Neither routine is
"the strike"; each is one half of it.

### The two energies are at different offsets

```
$11178  move.w $6d16,d5      ; player 1's energy -- player+$76
$c9b0   move.w $6d94,d5      ; player 2's energy -- player+$74
```

The records are mirrored in every other field this project has found, so this is
exactly the kind of thing a mirror assumption gets wrong -- and did: the oracle
emitted `+$76` for both players for four parts, which reported player 2's energy
as a **constant 0** while its real value sat at 15 two bytes away. Nothing caught
it because player 2 is never struck in any fixture, so a constant was
indistinguishable from a constant.

The bonus words are crossed in the same way and at different offsets again:
player 1's is `$6d1c` (`+$7c`) and player 2's is `$6d9a` (`+$7a`), and **each
player's strike reads the OTHER's** -- `$11188` reads `$6d9a` and `$c9c0` reads
`$6d1c`. That is the right way round for a bonus that belongs to the thrower and
modifies the damage they deal.

### A missed strike is where tracking begins

`$c940` and the three comparisons after it all branch to `$cb2c`, the
anticipation cascade. So a disc that crosses player 2's depth and neither is
caught nor connects is a disc player 2 **starts tracking** -- the miss and the
anticipation are one code path, not two.

## The tile collapse runs in the render pass, after the players (Part 11c)

**Retracted** (discr-1e1.2.1.14, commit `ccdda77`): the collapse does not run
after the players. It steps at `$96ae` (far bank, `$a1d4`) and `$96b6` (near
bank, `$a4bc`), once per outer iteration and above the pass loop's repeat
target, so the passes already see a floor it clears
(`tests/fixtures/match_walk.ndjson`, row 201). It takes 49 steps; `disc-core`
now runs it in that order, with four slots a bank, and every gate passes. What
follows is the account that was retracted; the three states of the busy byte
`$779e` still hold.

Part 10e put `collapse_step` **first** in the tick because that made the 49-frame
delay come out right. It is wrong, and `p1_walk` frame 143 is what catches it:
player 2 walks off cell 15 on the very frame the collapse clears that cell's
type, and the ST lets it. Clearing before the player update blocks the step.

Both constraints hold once the **busy byte is modelled instead of a frame
count**. `$779e` is a three-state byte and `$14bac tst.b (a6); bmi` sends a
*negative* one to the blitter, so the claiming tick's own pass advances the
sprite cursor and counts nothing else down:

```
claim tick   $a390 st (a2)                busy = $ff, cursor = 48 cells
             ... the pass runs, advances the cursor, does not free anything
+48 ticks    the $5be4 list runs out
             $14c76 addq.b #2,(a6)        busy = $01, positive
next tick    $14bb2 subq.b #3,(a6)        busy = $fe
             $14bb8 clr.w (a0)            THE TYPE IS CLEARED
             $14c76 addq.b #2,(a6)        busy = $00, the slot frees
```

With the effect pass **last** in the tick and the byte modelled, the delay is
still 49 and the walk is no longer blocked. Modelling the byte rather than a
counter is what removed the fudge: an "extra one for the claiming tick" would
have produced the same number and hidden the reason.

## Player 2's walk probe is not the obvious expression (Part 11c)

*Superseded:* each player's probe reads that player's own bank. The failed
attempt below changed the bank without the own-cell shortcut (`$f630` /
`$b010`); see the end of Part 11d. Test:
`walk_probe_reads_each_player_own_bank_and_threshold` (`player.rs`).

Player 1's walk probes 24 units ahead and reads `$7616` --
`$f60e sub.w #$0018,d0` then `$f63e tst.w ($00,a1,d0.w)` with `a1 = $7616`. It is
verified over three fixtures.

Player 2's is **not** the mirror of that, and this is measured rather than
argued. Its walk handler reads `$7596` at several sites inside `$abb2`, so
`own_bank[grid_cell(x - 24, y)]` looks obviously right. Trying it:

```
                        near bank ($7616)   own bank ($7596)
p1_walk                 143 ticks           99 ticks
tile_damage, no flags   clean (214)         201 ticks
```

Both regressions are player 2 taking a step the ST does not, so with its own
bank the probe reads *walkable* where the ST reads *blocked*. Either the probe
distance differs from 24 or the index is not `grid_cell`'s. The near bank is
closer and its one wrong frame is `p1_walk` 144, where a cell of player 1's floor
collapses under the same index -- which is the sort of coincidence that makes a
wrong rule look right for 143 frames. `// UNKNOWN: see bd discr-b6x`.

Recorded because "it reads its own bank, obviously" was tried and is false.

## The walk probe is not a gate (Part 11d)

Both walk handlers probe 24 units ahead and look the cell up, and `disc-core`
treated that as "may I step there". It is not. `$f60a`-`$f64a` in full:

```
$f60a  d0 = $6ca2 - $18            ; 24 ahead
$f612  cmp.w #$8,d0 ; blt $f644    ; off the arena -> d0 = 0
$f618  d0 = colTable[d0] + 8
$f624  cmpi.w #$e,$6ca6 ; ble      ; +4 for the far row
$f630  cmp.w $6cb0,d0 ; beq $f648  ; the cell you are ON is always fine
$f638  lea $7616,a1 ; tst.w (a1,d0)
$f64a  bne $f650
$f64e  st d2                       ; <- the answer goes into a FLAG
$f650  cmpi.b #$04,(a0) ; bne      ; and THIS is what gates the move
$f658  subq.w #3,$6ca2             ; unconditional once the direction matches
$f65c  ... a SECOND lookup, on the new x
```

So the probe sets `d2` and the step happens anyway.

**What consumes `d2`: the cursor store** (`$f78e` and `$f9a4` for player 1,
`$b170` and `$b386` for player 2). With `d2` set the handler returns without
storing the advanced animation cursor, after the hold was reloaded, so the walk
keeps showing its current cell. It is not a gate on the step, and the second
lookup at `$f65c`, on the new position, is the gap jump / stumble test (see
"Gap jumps and stumbles"). Measured: `p1_walk.ndjson` frames 131-135 (x 122 to
134, cursor stays `$4350`) and `bonus.ndjson` frames 141-145, both once
x + 24 > 152; the whole cause of player 2's recorded drift
(`live-opponent-animation` design, findings of group 1). **ST bug**, kept: a
hold that expires on a walk's last cell reloads the count from past the
terminator (0), which wraps to `$ffff`.

**Both committed fixtures agreed with the wrong model for eleven parts**, because
in neither does a walking player ever probe a destroyed cell. `p1_walk` frame 100
is the frame that tells them apart, and it says the player moves. Removing the
gate took that fixture from 143 ticks to 191.

### The probe's own three constants, since it is decoded even if unused

| | player 1 (`$f60a`) | player 2 (`$afea`) |
|---|---|---|
| distance | `-$18` = 24 | the same |
| off-arena | `cmp.w #$8; blt` -> blocked | the same |
| far row | `+4` when `$6ca6` **>** `$e` (14) | `+4` when `$6d26` **<=** `$3a` (58) |
| own-cell shortcut | `cmp.w $6cb0; beq` | `cmp.w $6d30` |
| bank | `$7616` | `$7596` |

The far-row test's **polarity is inverted** between the two, and both add 4 at
the depths the fixtures use -- 18 and 54 -- so the difference is invisible in the
data and would only bite a player at an unusual depth. `crate::player::walk_probe`
is that function; the walk calls it for the cursor store above. (This used to
say nothing calls it.) Cell 16 is a real entry (see "The far bank collapses in
its own pool").

Two things that went wrong on the way here, both worth keeping:

* switching the bank alone made two fixtures **worse**, because without the
  own-cell shortcut a player standing on a collapsed tile could not leave it.
  Half a transcription is not a partial improvement;
* three rounds of arithmetic on which bank and which threshold produced three
  wrong answers. Reading `$afc2` end to end took one command.

## The disc loop runs twice per frame in one fixture, and only past frame 191 (Part 11e)

Counting `$a65e`'s writes to `disc+$00` per frame, across all three fixtures:

```
golden       100 frames   exactly one write per frame, always
tile_damage  215 frames   exactly one write per frame, always
p1_walk      275 frames   one per frame for 191 frames, then TWO on alternate
                          frames from 192 -- 37 such frames
```

`$6ab4` still advances by exactly 1 on every frame of all three, so this is **two
iterations inside one VBL**, not a dropped or doubled frame. And the boundary is
exact: `p1_walk` run for only its first 191 frames shows the pattern not at all.

That reframes the `p1_walk` gate. Its wall at frame 192 -- `discs[0].world_x` 27
against 29 -- is not a missing disc rule. It is the first frame on which the ST
steps the disc twice and `disc-core`, which steps once per tick by construction,
steps once. **191 is the last frame that behaves like the two validated
fixtures**, which is a better reason to stop there than a missing rule.

Two readings, with opposite consequences:

* **the game double-steps** -- a catch-up or rate mechanism -- in which case
  `disc-core` must model it and the trace is faithful;
* **the oracle has drifted** from the real machine, in which case `p1_walk` past
  191 is not evidence about the game at all.

The experiment that separates them is a Hatari reference for this input
programme run through `scripts/oracle_diff.py`. None exists: the 275-frame tier-1
figure this fixture's provenance claimed was measured for the **idle** programme
and does not transfer to a different input. That claim has been corrected.

`$a4ea` has **zero** absolute references and `$a4e8` is an `rts`, so the disc loop
is its own routine entered through a pointer. Finding the indirect caller would
also answer this. bd discr-ovl.7.

### The watch cap now says when it truncates

`--watch` stopped reporting silently at 4000 lines, which cost a confusing empty
result mid-investigation. It says so now. A measurement tool that stops measuring
without telling you is worse than one that refuses.

## The game update is in the MAIN LOOP, not the VBL (Part 11f)

This is the correction that resolves bd discr-ovl.7, and it is about the shape of
a frame rather than any single rule.

`--callers 0xa4ea` -- a new oracle flag that reports the return address every
time execution reaches an address -- named the call site in one command, after a
static search for pointers to `$a4ea` found none. (That search was also the wrong
question: "`$a4ea` has zero references" only means zero references *in the code
Ghidra disassembled*, and a caller it never reached looks identical to a caller
that does not exist.)

The caller is `$96be`, and its surroundings are the whole answer:

```
$96b6  bsr $a4bc
$96ba  move.w $6ab8,-(a7)     ; push a repeat count
$96be  bsr $a4ea              ; the disc loop
$96c2  bsr $10eac             ; the player control dispatcher
$96c6  bsr $9c52
$96ca  subq.w #1,(a7)
$96cc  bpl $96be              ; and again while it is still >= 0
$96ce  addq.l #2,a7
$96d0  bsr $10f16
```

Two things follow, and the second is the one that matters:

* one pass of that loop is **`$6ab8 + 1` updates**;
* **`$96ba` is in the main loop, not in the VBL handler** -- and the sampling
  point is the VBL (`PC == $8198`). So between two samples the main loop
  completes however many passes it got round to.

Measured, by counting entries to `$a4ea` between samples:

```
golden       1 pass on every one of its 99 ticks
tile_damage  1 pass on every one of its 214
p1_walk      1 on 200 ticks, 2 on 37, and 0 on 37
```

So **"one tick is one update" was a model of the sampling, not of the game**, and
it survived eleven parts because both clean fixtures happen to run exactly one
pass per frame. The oracle was faithful the whole time; `disc-core` was the wrong
shape.

The oracle emits the count as an `updates` column and `GameState::tick` runs
`update()` that many times, which took `p1_walk` from 191 ticks to 223 with both
clean fixtures unchanged. What paces the main loop is not modelled, so `updates`
is a fed input like the rest.

**Superseded (discr-1e1.1.2.2):** the pass count is no longer fed. It is the
previous iteration's span in frames (`reports/main-loop-pacing.md`), and
`GameState::tick_timed` derives it from which frames start an iteration
(`outer`); `tracecheck` checks the result against `updates`. What makes an
iteration slow is still not modelled, so `outer` stays declared timing.

`$6ab8` is emitted too, as `repeat_6ab8`, but it is explanatory: it accounts for
the 2s and not for the 0s (the 0s are the frames an iteration runs on into).

## Each update pass consumes its own joystick bytes (Part 11g)

Part 11f established that a sampled frame holds 0, 1 or 2 update passes. The
inputs are per **pass**, not per frame, and the reason is inside the loop:

```
$96be  bsr $a4ea      ; the disc loop
$96c2  bsr $10eac     ; -> $10ec6 bsr $d2cc   REWRITES $6da1
                      ;    $10ece bsr $abb2   consumes it
$96cc  bpl $96be      ; and round again
```

So with two passes there are **two different AI bytes**, and a trace that samples
once per frame only records the last. `p1_walk` frame 224, measured by recording
both bytes at `$96c6` on every pass:

```
frame 224   updates 2   pass_ai [$08, $00]   sampled ai_6da1 $00
```

Driving both passes from `$00` loses the walk step the first one made, which is
exactly the frame-224 wall. The oracle emits `pass_joy` and `pass_ai` now,
`GameState::tick_passes` takes one input pair per pass, and `tick` is the
one-pass case. That took `p1_walk` from 223 ticks to 237.

Two details worth keeping:

* **the fire edge runs across the flattened pass sequence**, not per frame,
  because that is the sequence the ST saw. Two passes of `$80` are one edge and
  one held frame, not two edges;
* **an empty `pass_ai` means two different things** -- "zero passes this frame"
  on a Part-11g trace, and "no such column" on an older one. Only `updates`
  tells them apart, so it is the authority on the count and the arrays supply
  only the bytes. Getting that wrong put the fixture back to 191 for one
  measurement.

## A frame is not one outer iteration either (Part 11h)

Part 11f split a frame into passes. There is a **second** count, and it is not
the same one:

```
$96b6  bsr $a4bc      ; the collapse advance -- ABOVE the repeat target
$96be  bsr $a4ea      ; the disc loop          <-- $96cc branches HERE
$96c2  bsr $10eac     ; the player dispatcher
$96cc  bpl $96be
```

`$96cc bpl` goes back to `$96be`, not to `$96b6`. So the collapse advance runs
once per **outer** iteration while the disc loop and the dispatcher inside it run
once per pass -- and an outer iteration is not once per sampled frame either.
Measured over `walkleft`: **237 outer iterations across 275 sampled frames**,
absent on exactly the frames that carry two passes.

```
frame  191:1/1  192:0/0  193:1/2  194:0/0  195:1/2  ...   (outer/updates)
```

The size of the error, measured with `--watch 0x779e 0x77b0`:

```
frame 188  $a390  st $779e            cell 6 destroyed, slot claimed
frame 189  $14c7a                     47 more advances, but only on
 ..  271                              frames that ran an outer iteration
frame 273  $14c76 addq.b #2,(a6)      the list ran out
frame 275  $14bb2/$14bb8              cell 14's type is cleared
```

**85 frames, not 48.** One collapse step per frame cleared cell 14 at 238, and
`p1_walk`'s wall was exactly there. With `outer` emitted and
`GameState::tick_frame(passes, outer)` stepping the collapse that many times:
**237 -> 255 ticks**. The earlier collapse in the same fixture (claim 93, clear
143) is 50 frames because that stretch runs one outer iteration per frame, which
is why the single-slot timing looked right for two parts.

Two things fell out of reading `$a4bc`:

* **the collapse takes 50 steps, not 49** -- 48 list entries, one step for
  `$14c72`'s terminator, one for the clear. The 49 in the Part 10e note counted
  from the wrong end;
* **RETRACTION: there are four collapse slots, not one.** `$a4bc` is
  `moveq #3,D6 ... lea ($10,A6),A6; dbra D6` over `$779e`, `$77ae`, `$77be`,
  `$77ce`. `disc-core` still models one, which is correct only while no trace
  destroys two tiles inside 50 steps -- none of the three fixtures does.
  `discr-pu8`.

The new wall is frame 256, `players[1].world_y` -- player 2's own state handler,
already waived under `discr-b6x`. Every non-waived row matches on that frame.

## Player 2's knock-down, and its mirror (Part 11i)

`p1_walk`'s frame-256 wall was player 2 being struck. Three pieces were missing,
and all three are mirrors of code already modelled for player 1.

**The cascade, `$ca12`-`$ca78`** — the tail of player 2's strike, reached from
`$ca0e` and called from the disc loop at `$a656`:

```
$ca12  cmpi.b #$1,$6d2e ; beq $ca7a     ; a walk/turn/throw is not knocked over
 ..    #$2, #$15, #$16, #$3, #$4        ; six pending states, then
$ca42  tst.w ($a,A5) ; bmi $ca5e        ; the ALREADY-NEGATED dir_kind
$ca48  lea $4774.w,A0 ... $6d2e = #$c   ; positive -> state 12
$ca5e  lea $4764.w,A0 ... $6d2e = #$b   ; negative -> state 11,
$ca72  move.w #$ffff,($a,A5)            ;   and the disc leaves at exactly -1
$ca7a  $6d4e = #$141f6 ; $6d52 = #$4    ; the interrupt arm, two fields we do
$ca88  tst.w ($a,A5) ; bpl              ;   not model, and $11256's mirror:
$ca8e  move.w #$ffff,($a,A5)            ;   force an outgoing disc to -1
```

Set against `$111da`, this is `$11226`/`$11210` with **the polarity flipped**:
a negative `dir_kind` sends player 1 to state 12 and player 2 to state 11. Each
player is knocked the way the disc was already going, so the sign that means
"away" for one means "toward" for the other.

**States 11 and 12** were shared between the tables and are not:

| | player 1 | player 2 |
|---|---|---|
| state 11 | `$1056a cmpi.w #$02,$6ca6; ble` then `subq.w #1` | `$be6a cmpi.w #$45,$6d26; bge` then `addq.w #1` |
| state 12 | `$10592 cmpi.w #$19; bge` then `addq.w #1` (both arms) | `$be90 cmpi.w #$32; ble` then `subq.w #1` (both arms) |

Both gate the step on the animation cell changing (`cmp.l $6ce4` / `cmp.l
$6d64`), so a player travels one row per cell, not per frame.

**The two sequences**, read out of the image at `--window 0x4760 0x4790` rather
than guessed. A cell is six bytes -- a four-byte frame-block pointer and a
two-byte hold -- and a zero pointer terminates:

```
$4764  ptr $3a40 hold 4 | ptr $3a56 hold 4 | $4770 ptr 0     state 11
$4774  ptr $3a6c hold 4 | ptr $3a82 hold 4 | $4780 ptr 0     state 12
```

`[4, 4]` each, the same shape as player 1's `$2d50`/`$2d60`. The trace confirms
it independently: player 2's `anim` column reads 18276 = `$4764` on the frame it
enters state 11.

**`p1_walk` 255 -> 271.** The new wall is frame 272 and it is a different
animal: `players[0].facing` = `$12`, because `$113e2`-`$113fe` -- **player 1's
anticipation cascade**, the mirror of `$cb2c` -- installs steering hook `$a71a`,
enters `$2bfe` and sets state 18. That is `discr-ovl.1` exactly, now located to
the instruction, and three ticks from the end of this fixture.

## Player 1's anticipation cascade, and the owner byte (Part 11j)

`$112f4`-`$1147a` is player 1's anticipation cascade, the tail of `$10fd8` and
the exact counterpart of player 2's `$cb2c`. Every non-crossing and every
body-box miss branches into it -- `$10fee`, `$10ff6`, `$11000`, `$11008`,
`$11108`, `$11114`, `$11122` -- so a disc that fails to hit a player is a disc
that player starts tracking. That answers `discr-ovl.1` from the player-1 side:
`$11334` and `$11372` install `$a78e`, `$113e2` installs `$a71a`.

Set side by side with `$cb2c`, **the depth axis mirrors and the X axis does
not**:

| | player 2 (`$cb2c`) | player 1 (`$112f4`) |
|---|---|---|
| idle + `facing != 7` | `$cb2c`, `$cb34` | `$112f4`, `$112fc` -- the same |
| disc travelling away | `dir_kind > 0` (`bmi`/`beq`) | `dir_kind < 0` (`bpl`) |
| owner byte | `== 0` (`bne` exits) | `!= 0` (`beq` exits) |
| near edge | `depth - reach` (`$cb52`) | `depth + reach` (`$11316`) |
| bonus-5 arm | `$6d9a`, `- $32` | **`$6d1c`**, `+ $32` |
| exit when | shallower (`$cb6a`) | deeper (`$11330`) |
| wide hook | `$a7d8` | `$a78e` |
| narrow window | `[depth-$c, depth-$a]` | `[depth+$a, depth+$c]` |
| the X ladder | `$c`/`$18` right, `$f`/`$22` left, `$c` probe | **identical** |
| reach | `$466a`, state `$1b` | `$2c56`, state `$1b` |
| intercept | `$4612`, state `$12`, hook `$a816` | `$2bfe`, state `$12`, hook `$a71a` |

Three sign flips, one different bonus word, four different addresses -- and
seven identical constants in the X ladder, because X is the same direction for
both players and depth is not. `$2bfe` is `[6, 6, 6, 6]` and `$2c56` is
`[6, 6, 4, 4, 4]`, matching `$4612` and `$466a` cell for cell.

`can_stand` also has a per-player threshold that was hardcoded: `$113ba` and
`$11432` test `$6ca6` against `$e`, where `$cbf6`/`$cc6e` test `$6d26` against
`$3a`. Both are "greater than", so the polarity is *not* inverted the way the
movement code's is.

### The owner byte moves, and that was the real blocker

Transcribing all of the above changed nothing at first: the cascade still never
fired. The reason is not in the cascade at all. Its third gate is `$1130e tst.b
($11,a5); beq` -- the disc's **owner byte** -- and `disc-core` has no writer for
that field. `types.rs` said "every trace we have reads 0 on every live slot", and
that stopped being true: in `p1_walk`, disc 0 reads `$ff` from frame 268 on. With
the field frozen at its frame-0 seed, `aim` was `One` for the whole replay and
the gate rejected every disc.

So `disc+$11` joins the fed inputs -- **the first disc-side field this replay has
ever had to feed**, and the banner `tracecheck` prints says so. What writes it is
still open (`discr-ovl.2`), and so is which value names which player; feeding it
is what lets the rest be measured rather than guessed.

**`p1_walk` is now clean: 274 of 274 ticks, nothing waived.** All three fixtures
are clean for the first time in the project.

## Part 12 (tiles) — a re-measurement, four collapse slots confirmed, $6d9a still open

### discr-qsf, closed: the frame-238 divergence was already fixed

Re-measuring the bead's own reproduce line (`cargo run -q -p disc-tools --bin
tracecheck -- tests/fixtures/p1_walk.ndjson`, with and without
`--skip-waived`) now returns 274/274 clean both ways. The bead was filed at
`400606e` before Parts 11h/11i/11j landed; `b66be7a` (Part 11h, "the collapse
advances per outer iteration, not per frame -- 237 -> 255") names the exact
bug in its own commit message and fixes it: the collapse was advancing once
per sampled frame instead of once per `$96b6` outer-loop iteration, so
`disc-core` raced ahead of the ST and destroyed `tiles[14]` 47 frames early
(frame 238 instead of the ST's real timing). `7dba893` (Part 11i) and
`19ac647` (Part 11j) carried the fixture the rest of the way to 274. See
`reports/part12-tiles.md` for the full citation.

### discr-pu8, closed: four collapse slots, and $a38c's scan confirmed

Ghidra (`tmp/ghidra_proj`) confirms the claim loop byte-for-byte:

```
$a386  moveq  #3,D6
$a388  lea    $779e.w,A2
$a38c  tst.b  (A2)          ; loop top
$a38e  bne.b  $a3b2         ; busy -- try the next slot
$a390  st     (A2)          ; free -- claim it, then init the slot
$a3b2  lea    ($10,A2),A2   ; next slot, 16 bytes on
$a3b6  dbf    D6w,$a38c
```

One function, `sub_a354` (152 bytes, `$a354`-`$a3ec`), four `dbf` iterations
over `$779e`/`$77ae`/`$77be`/`$77ce`. **`$a38c` scans all four for the first
free slot and claims that one; it does not queue behind a busy slot and does
not merely test `$779e`.** If all four read busy, the `dbf` exhausts and falls
through unclaimed -- the destroy's collapse animation is silently dropped,
which `tile::damage` now models by finding no free slot and doing nothing
further.

Caveat, not a retraction: the pre-existing `$a4bc` citation for the *advance*
loop (walks all four slots per outer iteration, `jsr $14ba4` per busy one,
called from `$96b6`) could not be re-confirmed in this Ghidra snapshot --
`$a4bc` sits in a span with no defined function and zero xrefs to `$14ba4`.
`disc-core`'s `tile.rs`/`lib.rs`/`disc.rs` now model all four slots
(`COLLAPSE_SLOTS = 4`); every gate is green with the same numbers as the
single-slot model (behavior-preserving on all three fixtures, as the modelling
was only ever correct while no trace destroyed two tiles within 50 collapse
steps).

A two-collapse fixture (to actually exercise slots 1-3) was attempted and
found not cheap with the tools available in the time budgeted -- idle,
fire-held and right+fire-held oracle runs over `seeds/match_challenge.seed`
all produced the identical single destroy at the identical frame, meaning a
short scripted hold doesn't perturb which tile the opponent's own play
destroys. The recipe for a deliberate one is in `reports/part12-tiles.md`.

### discr-z8m, still open: a null result from a live rally watch

A Hatari change-watch on `$6d9a` (`scenarios/watch_6d9a_rally.yaml`, `mode:
training` -- no bonus board, so the bead's named suspect `$9aa2` cannot be
the explanation here regardless) over ~389 frames of a confirmed-live round
(round clock visibly decrementing across three screenshots) found **zero
writes**. `$9aa2` is ruled out as the source of *this* null by mode alone;
`$6d9a`'s actual writer is still unlocated. See `reports/part12-tiles.md` for
the caveat on what "confirmed live" does and doesn't establish here.

## The ten tier-1 states, decoded (Part 12)

`bd discr-75o` named ten states whose handler addresses were tier-1 known but
whose behaviour was not: 5, 11, 14, 19, 20, 21, 23, 24, 27, 31. By the time
this part started, four had already been modelled by other work -- 11 and 23
in Part 10b/10d (`struck_down`/`dead`), 20 in Part 10b (`turn`), 27 in Part
10i (`run_out`, via `STATE_REACH`) -- so what follows covers the remaining
six: 5, 14, 19, 21, 24, 31. All six were pulled from Ghidra 12.1.3 over
`seeds/rally_f100.seed`; two of the six (19, 21) turn out to be fully
determined by fields this crate already carries and are implemented in
`player.rs`; the other four end in mechanisms (an undecoded throw commit, an
undecoded parabola calculation, an opaque installed hook, and -- state 31 --
an unconditional round reset) this crate has no representation for, and are
documented rather than guessed at.

### State 19, player 1's third catch state: decoded and implemented

`$108f4` sits in the `$10e2c` table (confirmed by reading the table's raw 32
longwords directly: entry 19 is `$108f4`, matching Part 8's tier-1 list
exactly). It is gate-for-gate the same shape as state 18's commit:

```
$108f4  move.b #$13,$6ca9
$108fa  if $6cda is $2c3c or $2c4c -> commit, else just run the animation
$10912  btst #$7,(a0) ; beq out        ; fire must be HELD
$1091a  btst #$1,(a0) ; bne out        ; down must not be
$10922  if $6d0a == $6d0c -> out       ; a disc must be available
$1092e  addq.w #6,$6ca2                ; six units RIGHT, in one step
$10932  animation $2bb4 (5 cells of 4, read out of the image)
$10940  move.b #$10,$6cae              ; and straight into state 16
```

Two differences from `intercept()` (state 18) are real, not noise: the step
is `addq` (RIGHT), where state 18's is `subq` (LEFT); and the committed state
is 16 (`STATE_THROW_LEFT`), where state 18 commits to 15
(`STATE_THROW_STANDING`). Both are exactly what the disassembly shows, so
`catch19()` in `player.rs` mirrors `intercept()` with those two constants
flipped -- `CATCH19_STEP`, `STATE_THROW_LEFT` -- and the release checkpoints
(`CATCH19_RELEASE_A`/`B`) are their own pair, not a reuse of state 18's.

What is **not** decoded is what enters state 19 in the first place:
`anticipate()`'s X ladder only ever picks `STATE_INTERCEPT` or `STATE_REACH`,
so a third branch this crate has not found yet must select state 19 --
exactly matching `p2_hit_test`'s own honest note ("`$cad0` is state 19's; no
fixture reaches state 19"). No fixture and no Hatari probe in this part
reached it either. Fully implemented, fully gated on fields `disc-core`
already carries (`anim_cursor`, `discs_out`, `disc_cap`, `world_x`), tested in
`player.rs` (`state19_commits_on_its_release_frame_with_fire_and_a_disc`,
`state19_is_a_pass_through_off_its_release_frame`) -- but **not
cross-validated against a live trace**, because nothing yet drives player 1
into it.

### `intercept()` had player 2's gate values hardcoded for both players -- `retract`

Decoding state 19 meant reading state 18's real player-1 address for
comparison, and that turned up a bug in code this crate already ships.
`intercept()` (state 18, `STATE_INTERCEPT`) is called for whichever player
reaches state 18, but its release-checkpoint constants,
`INTERCEPT_RELEASE_A`/`B` (`$4624`/`$4634`), are **player 2's** -- read off
`$c19c`/`$c1a8`. Player 1's own copy of the handler is at `$1089e` (four bytes
past the state-17 stub, `$1089a`, which is why nothing had gone looking for
it), and it gates on `$2c10`/`$2c20` instead:

```
$1089e  move.b #$12,$6ca9
$108a4  if $6cda is $2c10 or $2c20 -> commit, else just run the animation
$108bc  btst #$7,(a0) ; beq out
$108c4  btst #$1,(a0) ; bne out
$108cc  if $6d0a == $6d0c -> out
$108d8  subq.w #6,$6ca2                ; the same LEFT step as $c1d0
$108dc  animation $2bdc (5 cells of 4)
$108ea  move.b #$f,$6cae               ; the same target state, 15
```

The step magnitude and sign and the committed state are identical to player
2's -- only the two gate checkpoints differ, because each player's animation
data lives at its own addresses (`$2c10` is exactly `ANIM_P1_INTERCEPT`'s
fourth cell, `$2bfe + 3*6`, matching how `$4624` is `ANIM_INTERCEPT`'s fourth
cell, `$4612 + 3*6`). Before this part, a player 1 that reached state 18 and
its real release frame would stamp `$6ca9`, hold the pose, and **never
commit**, because its `anim_cursor` would never equal player 2's addresses.

This is a real divergence from the ST, but it is currently inert: the only
fixture that puts player 1 in state 18 is `p1_walk.ndjson`, and its window
ends three frames after entry (272-274) with `discs_out == disc_cap` (`2 ==
2`) throughout -- the disc-availability gate alone would have blocked the
commit regardless of which checkpoint constants were used, and the recorded
`anim_cursor` (`$2bfe`, i.e. `11262`) never reaches either checkpoint within
the window either. So all five gates in this bead's list still pass at their
required counts with the fix applied. `intercept()` now takes `who` and reads
the correct pair via `intercept_release()`; `INTERCEPT_RELEASE_A`/`B` keep
their names and player 2's values, documented as such.

### State 21: decoded and implemented, an unconditional slide

`$109aa`, immediately after state 20's turn transient in the table (entry
21), is a plain three-unit slide left with **no gate at all**:

```
$109aa  move.b #$15,$6ca9
$109b0  subq.w #3,$6ca2          ; world_x -= 3, EVERY call, unconditionally
$109b4  [the 20-byte tail copy, inlined -- the same shape state 20 duplicates]
$109ec  tst.l (a1) ; bne out     ; sequence not done -> just save the cursor
$109f2  lea $2c78,a1 ; ... ; $6cae = 0   ; ended -> straight to idle
```

No held-input test, and -- checked directly against the disassembly, not
inferred -- no clamp at `WALK_X_MIN`/`WALK_X_MAX` either, unlike `walk()`.
And the sequence running out lands on state 0 directly, not through
`player.pending_state` the way state 20's does. Entry 22 (`$10a0e`) is the
mirror, `addq.w #3` instead of `subq.w #3`, otherwise byte-identical; it is
left opaque, since inferring its body from 21's would be exactly the kind of
guess the house rules forbid, and neither state was reached by any fixture or
by the Hatari probe below.

Implemented as `slide_left()`, which is `world_x -= SLIDE_STEP` followed by
`run_out()` -- `run_out` already is exactly this handler's ending, so no new
machinery was needed. Tested in `player.rs`
(`state21_slides_unconditionally_and_ends_at_idle`); not cross-validated live,
since nothing in this part's probing reached it.

### States 5, 14, 24 and 31: decoded, not implemented, and one live cross-validation

These four were pulled from the same Ghidra pass but are **not** wired into
`step()`, because each one's real behaviour depends on a mechanism this crate
does not carry, and guessing at any of the four would be the speculative
implementation the house rules forbid.

**State 5** (`$fb6e`), player 1's rise, entered from idle under Up
(`$f222`-`$f238`):

```
$fb6e  move.b #$5,$6ca9
$fb74  btst #$7,(a0) ; beq $fb94        ; fire not held -> just check Up
$fb7c  btst #$1,(a0) ; bne $f306        ; fire+Down -> an aerial-throw commit,
$fb84  d0 = $6d0a (discs_out)           ;   undecoded (see idle()'s own $f21e
$fb88  cmp.w $6d0c,d0 (disc_cap)        ;   bmi to the same $f306, bd discr-b6x)
$fb8c  bne $f306                       ; fire+!Down+a disc available -> the same
$fb90  bclr #$7,(a0)                    ; otherwise: consume fire, keep rising
$fb94  btst #$0,(a0) ; beq $fb9c        ; Up not held -> straight to idle ($2c78)
$fbb2  addq.w #1,$6ca6                  ; world_y += 1, EVERY frame Up is held
$fbb6  cmpi.w #$19,$6ca6 ; ble $fbde    ; below the clamp -> continue rising
$fbc0  move.w #$19,$6ca6                ; at the clamp: pin world_y at 25
$fbc6  animation $2a22 (8 cells of 4)
$fbd4  move.b #$18,$6cae                ; -> state 24
$fbde  btst #$3,(a0) ...                ; Right/Left while rising: a large
                                        ;   undecoded column/parabola lookup
                                        ;   and bsr $aae8 -- an aerial attack
                                        ;   calculation, a NEW undecoded wall
```

**State 14** (`$106b2`), Right+Fire from idle -- already tier-1 known as an
entry condition, newly decoded as a body:

```
$106b2  move.b #$e,$6ca9
        [the same inlined 20-byte tail copy]
$106f6  btst #$3,(a0) ; beq $10754      ; Right no longer held -> idle
$106fc  cmpi.w #$98,$6ca2 ; beq $10754  ; already at WALK_X_MAX -> idle
$10704  addq.w #2,$6ca2                 ; else: two units right
$10708  [primes a sound cue: $6c5c, Timer A via $63312, $fa1f/$fa19]
$10732  animation $300a (6 cells of 4)
$10740  move.b #$1f,$6cae               ; -> state 31
$10746  move.l #$1334a,$6cce            ; installs a function-pointer hook
$1074e  clr.w $6cd2
```

**State 24** (`$10ac4`), the hover atop a state-5 rise, is the same shape as
14 with the direction bit swapped for Up and a second, **unclamped**
`world_y += 1` on the frame it hands off to 31:

```
$10ac4  move.b #$18,$6ca9
        [the same inlined tail copy]
$10b08  btst #$0,(a0) ; beq $10b5e      ; Up no longer held -> idle
$10b0e  addq.w #1,$6ca6                 ; world_y += 1 again, no clamp this time
$10b12  [the same sound-cue priming as state 14]
$10b3c  animation $2f92 (6 cells of 4)
$10b4a  move.b #$1f,$6cae               ; -> state 31
$10b50  move.l #$1334a,$6cce            ; the SAME hook address as state 14's
$10b58  clr.w $6cd2
```

**State 31** (`$10dda`) is where both paths land, and it is not a normal
transient at all:

```
$10dda  move.b #$1f,$6ca9
$10de0  st.b $6d2d      ; SET, unconditionally, EVERY call -- player 2's own
                        ;   +$0d, the exact field $a564 polls to retire every
                        ;   disc and end the round, and the exact field $f1b4
                        ;   sets three instructions after player 1 enters
                        ;   state 23 (death)
$10de4  st.b $6cac      ; SET, unconditionally -- player 1's own "down" flag,
                        ;   the same field idle() tests to enter the death path
$10de8  if $6cda's sequence pointer is null -> $10aba, STATE 23's OWN
                        ;   terminal return (bumps $6cab by 3, $6c83 by 1) --
                        ;   otherwise the usual inlined tail copy, and rts
                        ;   (no bra to $f1c4: no further state change here)
```

So reaching state 31 sets the *same two* fields the disc-damage death path
sets -- via a completely different trigger, a sustained rise rather than
being hit -- and shares state 23's own terminal code once its sequence runs
dry. Nothing in `Player`/`GameState` models "end the round"; inventing a
field or event for it here would be exactly the guess this bead exists to
prevent, so states 24 and 31 stay opaque pass-throughs in `step()`, same as 5
and 14.

#### Live cross-validation: `dumps/state5_hunt`

A scenario (`mode: training`, watching `$6cae` while holding Up for 90
frames) drove player 1 through this entire chain in one run and recorded
**exactly** the three write sites this decode predicts, in order:

```
[watch] $6cae: 3 hit(s) from PC $f23e, $fbda, $10b50
```

`$f23e` is the `bra $f1c4` immediately after `$f238`'s `move.b #$5,$6cae` --
idle entering state 5 on Up. `$fbda` is the `bra $f1c4` immediately after
`$fbd4`'s `move.b #$18,$6cae` -- state 5's rise clamp handing off to state 24.
`$10b50` is the hook-install instruction immediately after `$10b4a`'s
`move.b #$1f,$6cae` -- state 24 handing off to state 31. (Hatari's
change-watch reports the PC reached *after* the write completes, one
instruction past each `move.b`, consistently across all three hits.)

A dump taken 10 frames later (`dumps/state5_hunt/b.bin`, VBL 17922 against
the baseline's 16684) shows player 1 fully reset: `$6cae` = 0, `$6ca6` = 18
(the starting `world_y`, not the clamped 25), `$6cac` = 0, and player 2's
`$6d2d` = 0 -- all back to their pre-jump values. **Entering state 31 forces
an immediate round reset** (retracted: see "Falling and the end sequences"), confirmed live and not just from the disassembly:
sustaining an upward jump is a way to end the current round outright, not (as
first guessed, before this run) some kind of aerial power move that leaves
the jumping player briefly vulnerable.

### Status table

| state | address | semantics | status |
|---|---|---|---|
| 5 | `$fb6e` | rise on Up; `world_y += 1`/frame, clamp 25 -> state 24; fire (+availability) or fire+Down bail to the undecoded `$f306`; at X 8 or 152 -> state 13 / 14 | implemented up to the limits (player-one-offense 1) |
| 11 | `$10554` | knocked down, sinks one row per animation cell, floor at `world_y` 2 | decoded + implemented (Part 10b/11i) |
| 13 / 14 | `$105f4` / `$106b2` | stumble at an edge or a side limit; see "Gap jumps and stumbles" (retracted: "Right+Fire windup") | decoded + implemented (falling-and-floor-loss 4) |
| 19 | `$108f4` | player 1's third catch/commit state; gate on `anim_cursor` + fire + !Down + a disc available; commits `world_x += 6` -> state 16 | decoded + implemented (this part) |
| 20 | `$1094a` | the turn transient, redirects through `pending_state` | decoded + implemented (Part 10b) |
| 21 / 22 | `$109aa` / `$10a0e` | gap jump, `world_x` -/+ 3 a run, no gate, no clamp; sequence end -> idle | decoded + implemented (falling-and-floor-loss 4) |
| 23 | `$10a72` | out of energy; terminal, tests the terminator before copying | decoded + implemented (Part 10b/10d) |
| 24 | `$10ac4` | the hover atop state 5's rise; on completion, Up still held -> unclamped `world_y += 1`, sound cue, -> state 31 with the same `$1334a` hook; else -> idle | decoded, not implemented |
| 27 | `$10c8a` | reaching for a disc without moving, runs its sequence out via `run_out` | decoded + implemented (Part 10i) |
| 31 | `$10dda` | falling; see "Falling and the end sequences" below (retracted: "an immediate round reset") | decoded + implemented (falling-and-floor-loss 3) |

Plus one correction to code that shipped before this part: `intercept()`
(state 18) was using player 2's release checkpoints for both players; it now
takes `who` and reads the right pair (`intercept_release()`), currently inert
against both committed fixtures (see above).

Two new walls this part surfaced and did not chase, both worth a follow-up
bead of their own rather than folding into `discr-75o`: `$f306` (state 5's
and idle's shared fire+Down / fire+available-disc branch -- an aerial throw
commit) and `$aae8` (the column/parabola calculation state 5's Left/Right
branch runs while rising, and the `$1334a` hook both 14 and 24 install before
handing off to state 31).

## Player 2's AI policy: the table is fully decoded, two of twenty rows are implemented (Part 12, discr-b6x)

Full detail and every command in `reports/part12-ai.md`. Summary, in the
same voice:

`$d2cc` (the writer of `$6da1`, Part 10) walks a 20-entry priority table at
`$efa8` once a frame: `priority:u8, threshold:u8, test:fn, action:fn,
identity:fn`, 14 bytes each, terminated by an all-zero 21st row at `$f0c0`.
Ghidra's `dis`/`dec` cannot read this table at all -- it is data, and
`getInstructionAt` failing silently falls back to `getInstructionAfter`,
which is how the first attempt printed a confident wrong answer starting at
`$f104`. The fix was a raw byte read of `discram.bin` (file offset == ST
address, checked against `$d2cc`'s own opcode bytes) -- every table row and
raw table (`$1556`/`$155e`/`$15fe`) below came from that, not from the
disassembler.

**The dispatch mechanism is fully decoded.** A row's reaction roll (`$d2f8`-
`$d308`: `$6c5d += $6ab5`, fail if the running total exceeds the row's
threshold) runs *before* its test, for every row whose priority exceeds the
currently latched one -- so `$6c5d`'s own evolution depends on which rows
were eligible, which depends on the latch, which is the outcome of earlier
rolls. A `u8` roll can never exceed a threshold of 255, and exactly two of
the twenty rows carry threshold 255 (priority 50, the escape at `$e0d8`; and
priority 30, the avoid at `$e158`) -- those two, and only those two, do not
depend on `$6c5d` at all. They share an identity pointer (`$e290`), so the
ST treats them as one latch: once either fires the other cannot preempt it
until the maneuver ends on its own. The "plan" mini-VM their shared action
(`$e214`) and step executor (`$e30a`) compile into is fully decoded too: a
buffer at `$6dac` holds a step (a function pointer plus its parameters), run
once a frame by the identity, that walks player 2 toward a target
`(world_x, world_y)` and ends the maneuver when player 2's own state enters
one of four values or the target is reached within a small tolerance box.

**Those two rows are implemented**, in `crates/disc-core/src/ai.rs`
(`Ai::p2_policy`) -- entry 0's escape (floor cell destroyed under player 2,
looked up via three raw tables at `$1556`/`$155e`/`$15fe`) and entry 1's
avoid (an active disc in a box built from player 2's own hit box, side-
stepped via the same floor-cell check `$d062`/`$e2d0` use independently at
two addresses, falling back to entry 0's escape table exactly as the ST
falls through from `$e1e4`/`$e202` into `$e112`).

**Why not all twenty**: the other eighteen rows all carry threshold < 255,
so whether they fire depends on `$6c5d` -- a byte no fixture feeds, shared
with at least three call sites outside `$d2cc` entirely, and (argued in the
report) not reconstructable after the fact even from a fixture with a known
starting value, because its own increments are coupled to the AI's latch
history all the way back to a reset this project has never observed. That is
the actual wall, address-cited, not a shortage of transcription time.

**Measured, not assumed**: `cargo test -p disc-core --lib ai::agreement --
nocapture` compares `Ai::p2_policy` against `ai_6da1`/`pass_ai` directly from
the three committed fixtures (only on single-pass ticks -- Part 11f/11g's
own granularity wall applies here too). Golden 18/99, tile_damage 61/214,
p1_walk 22/200 -- both simpler fixtures never trigger rows 0/1 at all, so
their number is exactly the fraction of ticks whose own byte is already 0
(everything else in these traces comes from the eighteen undecoded rows).
`p1_walk` does trigger row 1 once, correctly, for most of its run; the
exception is four ticks right where player 2 enters state 11 (knocked down,
`$ca12`) -- this module keeps steering (nothing in `$e158`'s or `$e30a`'s own
exclusion lists names state 11), but the ST's own byte there (`$06`) is not
what a fresh steer computes either (`$04`), and is not silence. Left open
rather than papered over with a guessed fifth exclusion state.

**Also corrected in the same phase**: this section originally would have
cited `discr-ovl.2` ("every trace reads owner 0") as the reason rows 2-4
can never fire -- that closed mid-phase (`reports/part12-owner.md`,
`tests/fixtures/handover.ndjson`), and `p1_walk.ndjson` itself already has
`disc[0].own` flip nonzero at frame 220. The narrower, still-true claim: in
every case on hand, ownership turns nonzero at the same far-wall bounce that
flips `dir_kind` negative, and a negative `dir_kind` is exactly what
`$cea6`'s own candidate scan excludes -- so rows 2-4 still don't fire here,
but not for the reason first drafted.

The waiver (discr-b6x) stays open. `Ai` is not wired into `GameState::tick`;
feeding `$6da1` from it today would fail `core-check` in exactly the frames
above.

## bd discr-ovl.1 CLOSED: the hook install, measured at its first consumer (Part 12)

Parts 10f, 11 and 11j (above) transcribed both anticipation cascades and
implemented them in `crate::player::anticipate`, called from both hit tests
and wired into `disc::step` at `$a652`/`$a656` — `disc-core` has installed all
four `disc+$12` hooks itself since commits `066e997` and `19ac647`. What this
part adds is the measurement tying that code to the bead's own acceptance
test, and a doc pass fixing several `UNKNOWN: discr-ovl.1` comments left
stale by that earlier work (full detail in `reports/part12-hook.md`):

```
$ cargo run -q -p disc-tools --bin tracecheck -- tests/fixtures/p1_walk.ndjson \
      --dump discs[0].hook --from 269
  tick 271 in  discs[0].hook=0/0
  tick 272 in  discs[0].hook=42778/42778      # 0xa71a -- expected == got
```

`players[0].state_index` and `.facing` both move to 18 on the same tick,
matching `$113e2`'s `move.b #$12,$6cae`. This is `p1_walk` frame 272, the
fixture's first and only exercise of player 1's deep hook, and the bead's
originally cited "first consumer" (Part 11i) — now confirmed live rather than
inferred from the disassembly alone.

`tracecheck`'s `WAIVED` list has never carried `discs[n].hook`
(`crates/disc-tools/src/main.rs`), and `feed_disc_inputs` does not touch it —
the field is unconditionally compared, every tick, in every fixture. The one
doc-comment correction worth flagging on its own: `player.rs`'s `hit_test`
had attributed the `$a71a` install to the still-unmodelled racket path
(states 7..10); the evidence ties it to the anticipation-cascade tail
instead, and nothing found ties a hook install to the racket path at all.
That gap is real but belongs to `discr-b6x`, not this bead.

Left open, on separate beads: the racket path itself (`discr-b6x`), disc
retirement (`discr-0fm`), and the coordinated `PlayerId`/`disc+$11` polarity
rename `discr-ovl.2` flagged but deliberately did not land unilaterally
(`discr-ovl.8`).

**Correction (Part 12b, `reports/part12-rng.md`)**: the line above about
`$6c5d` — "not reconstructable... a reset this project has never observed"
— was wrong on the "never observed" part. A raw byte-pattern scan of
`discram.bin` (independent of Ghidra's `xref`, which only sees code its own
analysis already disassembled) found an eleventh-hour reset: `$968a`,
`move.b $6ab5,$6c5d`, unconditional, inside an undissasembled init block
(clears `$6c83`/`$6c9c`/`$6ab8`/`$6c5a`/`$6ab6` too, then chains ~9 `bsr`s to
other subsystem setup). What still holds, now measured live rather than
argued: two independent cold boots of the identical scripted scenario
(`scenarios/watch_6c5d_rng.yaml`, `--fresh --state ''` both times) reach
"match live" 121 VBLs apart on the game's own frame counter despite running
the exact same input script, so `$968a`'s reseed copies a different `$6ab5`
each time — the wall is narrower and sharper now (an anchor exists; its own
input isn't reproducible even under this project's own harness), not gone.

## bd discr-qqt: the `$6d8e`/`$6d10`/`$6d90` writer -- a per-character table, not a constant

Ghidra's static image never showed a writer for `$6d8e` (served disc's
`dir_kind`) or its per-player damage companions at `player+$70` (`$6d10`
p1, `$6d90` p2) for a concrete reason: the writer lives entirely outside
whatever code Ghidra's own CFG walk ever reached from its entry points --
`xref`/`scan` on `$6d96`, `$6d18`, `$cd7c`, `$11512` all come back with zero
references, even though this code visibly executes on every live match.
Only a live Hatari change-watch armed *before* `navigate_to_match()` even
taps SPACE (a custom driver, not a `collect.py` scenario -- `run_scenario`'s
own `watch` step starts too late, after `enter_match()` already has a live
match) could see it: three full boots, one per mode, with `$6d8e`/`$6d10`/
`$6d90` watched from cold boot through character select and mode select.

**When**: boot noise only (a TOS memory scan at `$11f0`, an unrelated
`movem.l` register save at `$1028`) until VBL ~16300-18070, well after the
match is already live and well before any disc is served -- an
unconditional per-round setup step, not a serve-triggered one. Identical in
training (which never serves a disc at all) and in challenge/tournament.

**Who, and its source data**: two parallel player-slot blocks, one per
player struct base (`$6ca0` p1, `$6d20` p2 -- matching `docs/state-schema.md`
row 132's own `player+$6e`/`+$70` labelling exactly). Both scan the *same*
8-row table at `$11542` (`threshold, valA, valB, mag_raw, mag`, 5 words/row),
picking the first row whose threshold is `<=` a stat word read from the
*currently selected character's own roster record* (`record+$8`; the
pointer to that record lives at `$6d96` p2 / `$6d18` p1, 32-byte records,
name first -- measured: EAGLE, stat `$4000` -> row 0, mag 3; MACDO, stat
`$0` -> row 7, mag 1). The row's magnitude is written **twice**: negated
into the dir_kind field (`$6d8e` at PC `$cda6`, p1's `$6d0e` at `$11538`,
not negated), and as-is into the damage field (`$6d90` at PC `$cdaa`,
`$6d10` at `$1153c`) -- this is the concrete mechanism behind the
already-established fact "one per-player number is both throw depth-speed
and damage": it is the *same table column*, read once, stored twice.

Player 2's slot has a second, gated path: `$6c60 >= 16` (set to `$10` only
when the mode byte `$6ca0` selects training, at `$116c4`) skips the
character table entirely and hardcodes `$6d8e=-1`/`$6d90=1` at PC
`$ce70`/`$ce76` instead. Player 1's slot has no such gate -- confirmed with
an *unconditional* PC breakpoint (not a value-change watch, which
structurally cannot see a write that happens to preserve the existing
value -- `$6d10` was already `1` from the unrelated `$1028` boot `movem.l`,
so MACDO's own row-7 write to the same value never showed up as a change):
`$1153c` fires once in every mode tested; `$cda6`/`$cdaa` fire only outside
training; `$ce70`/`$ce76` fire only in training.

**Answers the bead's own question ("per-rank or per-disc-kind?"): it's
per-character.** A stat at a fixed offset in the selected character's own
roster record selects a row in a fixed, shared table; nothing here is
disc-kind- or rank-keyed. Full instruction listing, the whole 8-row table,
and a `docs/state-schema.md` diff are in `reports/part12-dirkind.md`. The
schema row stays `waived:discr-qqt` -- the writer is now named, but
modelling it needs a character-roster table `disc-core` does not have.

## Part 12 (bonus) — the placer named, a bonus finally picked up on trace

`bd discr-ovl.4` asked what sets bit 7 of a tile's hp word and what writes
`$6e3a`; Part 10 had decoded the pickup side only. Static analysis
(`tmp/ghidra_proj`) had nothing left to give: every literal reference to
`$7616`/`$7596` anywhere in the 1MB image (38 total, checked against the raw
binary bytes, not just Ghidra's own instruction model) is a known read or the
already-decoded `$a292`-`$a2ca` pickup -- the placer's code sits in a span
Ghidra's batch analysis never reached from a known entry point, so it does
not exist in this snapshot's function list at all. A live change-watch on
`$6e3a` (Hatari's own change-tracking breakpoint) in CHALLENGE mode found it
inside one idle run.

**The trigger and the code roll**, `$9d0c`-`$9d88`:

```
$9d0c  cmp.b  #1,$6ca0        ; training: go to $9d8a, the target mark (see
                              ; "Training" at the end of this file)
$9d16  subq.w #1,$6e3c        ; $6e3c: reloaded to $14=20 every time it fires --
$9d1e  move.w #$14,$6e3c      ; a bonus is only ever ROLLED once every 20 ticks
$9d24  move.b $6c5d,D0 / add.b $6ab5,D0 / move.b D0,$6c5d   ; PRNG advance
$9d30  and.b  #$7f,D0         ; D0 &= 0x7f
$9d34  blt.w  $9ab6           ; D0<4    (4/128)  -> the BARRIER (see note)
$9d42  move.w #2,$6e3a        ; 4<=D0<8 (4/128)  -> code 2
$9d52  move.w #1,$6e3a        ; 8<=D0<$a(2/128)  -> code 1
$9d62  move.w #4,$6e3a        ; $a<=D0<$c(2/128) -> code 4 (shield)
$9d72  move.w #5,$6e3a        ; $c<=D0<$e(2/128) -> code 5
$9d7e  move.w #3,$6e3a        ; D0==$e  (1/128)  -> code 3
$9d88  rts                    ; D0 15..127 (113/128) -> no bonus
```

**Retraction.** `D0 < 4` was first read as "no bonus"; `$9ab6` spawns the
mid-court barrier ("Bonus roll and the mid-court barrier" below).

Every successful tile roll branches to `$9aea`, which picks WHERE:

```
$9aea  clr.l $6e32 / st.b $6e16          ; bonus-icon render state armed
$9af2  move.b $6c5d,D0 / add.b $6ab5,D0 / move.b D0,$6c5d   ; same PRNG, rolled again
$9afe  and.w #7,D0                       ; D0 = 0..7, which of 8 eligible cells
$9b08  lea $5028,A1 / movea.l (0,A1,D0*4),A1   ; per-slot icon table
$9b1c  move.w #$fa,$6e38                 ; icon lifetime, 250 frames
$9b28  lea $761e,A0 / or.w #$0080,($02,A0,D0*8)   ; **SETS BIT 7**, near bank
$9b32  lea $759e,A0 / or.w #$0080,($02,A0,D0*8)   ; and the far bank, same slot
```

`$761e`/`$759e` are their banks' base plus one cell, so both ORs land on cell
`slot+1` of their own bank (confirmed live: a roll with slot=6 put the flag on
cell 7). Both banks are written unconditionally in the same straight-line
code -- a placement is not near-bank-only, though this project's committed
fixture only shows the near-bank copy surviving to pickup (see
`tests/fixtures/bonus.provenance.md` for why: a slow diagnostic pass let the
far-bank copy be consumed in real time between placement and capture, which
re-running with a same-session, no-round-trip seed avoided).

**`bd discr-ovl.4` accepted.** The writer of bit 7 (`$9b28`/`$9b32`) and the
writer of `$6e3a` (`$9d42`/`$9d52`/`$9d62`/`$9d72`/`$9d7e`, gated by the
`$6e3c` timer) are both named address for address, and
`tests/fixtures/bonus.ndjson` is a trace, cross-validated against a
same-session Hatari reference for 147 frames, in which a bonus is placed
and picked up.

### `bd discr-z8m`'s writer is also named -- the multiplier semantics are not

`$a2b0 move.w D0w,$6d9a` (inside the already-decoded near-grid pickup) is
`$6d9a`'s only writer: it copies whatever `$9d1c`-`$9d88` most recently
minted into `$6e3a`. Not a multiplier being written directly -- Part 10's own
retraction already established that `$6d9a` is a bonus CODE, and this closes
the loop on where that code comes from. What is **not** measured: the
`$a314 cmp.w #1,$6d9a` double-apply this bead was actually filed against needs
a code-1 roll specifically (2/128 per gate-fire), and every roll caught so
far -- across two independent placement-fixture captures plus a 20,000-frame
fast-forwarded hunt that recorded every code seen -- has come up code 2. Left
open. The hunt recipe (poll `$6e3a` idle, seed the instant it changes) is
proven and cheap to re-run; it has just not yet been lucky. See
`reports/part12-bonus.md`.

### discr-ovl.6: the fixture, and disc-core's own wall

`tests/fixtures/bonus.ndjson`, 152 idle frames from a live CHALLENGE seed:
`bonus_6d9a` goes 0 -> 2 at frame 151, `tiles[7].hp` goes `132` (`0x84`, bit 7
+ base hp 4) -> `4` (bit 7 stripped on pickup). `disc-core` matches the first
**150** ticks (`--skip-waived`) and then diverges exactly there: it has no
model yet for a bit-7-carrying cell, so its plain damage subtraction gives
`132 -> 129` instead of the ST's `132 -> 4`. That gap is discr-ovl.4/z8m's
open half, not a new bug.

## Part 12 (farbank) -- the coordinated PlayerId flip, and the far bank compared

Two beads, landed together because the second depends on the first's polarity
being real-player-consistent rather than internally-consistent-and-backwards:
**discr-ovl.8** (flip `disc.aim`'s convention to match the real polarity Part
12/owner pinned) and **discr-ovl.3** (compare the far wall's second tile grid,
open since Part 10 -- "There are TWO 16-cell tile banks", above). Every claim
below ties to an ST address, a Ghidra citation already in this file, or a
measured `tracecheck`/oracle run in this worktree.

### discr-ovl.8: `PlayerId::One` now means real player 1, everywhere

Part 12 (owner) pinned raw `disc+$11` == 0 to PLAYER 2's disc and 0xFF to
PLAYER 1's, and left `main.rs`'s feed mapping unflipped because `disc-core`'s
OWN internal `disc.aim == PlayerId::One` checks (`disc.rs`'s wall match arms,
`player.rs`'s owner-gated docks and catch window, and `anticipate`'s "is this
still my own disc" test) were written under the opposite, self-consistent
convention: raw 0 <-> `PlayerId::One`. Flipping the feed alone desynced the
two sides of a comparison that had never faced each other before (`aim` is
fed every tick, never compared) and regressed `p1_walk` 274 -> 10.

The fix is exactly what Part 12 (owner) filed discr-ovl.8 to do: flip the feed
AND every internal `disc.aim ==`/`!=` `PlayerId::One`/`Two` comparison in the
same commit, so the two sides agree on what `PlayerId::One` names -- real
player 1 -- consistently with every OTHER `PlayerId` use in the crate (the
`who` parameter to `anticipate`/`hit_test`/`p2_hit_test`, `PlayerId::index()`,
the per-player animation tables). The inventory, found by grepping the enum
and following the compiler's own logic errors where the flip changed a type:

| site | before | after | why |
|---|---|---|---|
| `main.rs` `seed()`, the feed | `Some(0) => One` | `Some(0) => Two` | raw 0 is real player 2 |
| `disc.rs::step`, the retire-check holder | `if aim==One {1} else {0}` | `aim.index()` | the hand inversion this line used, to land on the real holder despite the old internal convention, is what the flip lets go -- `PlayerId::index()` now IS the real holder |
| `disc.rs::step`, near wall force-or-transfer | `if aim==One` | `if aim==Two` | raw 0 (real player 2's serve) is what forces `dir_kind`+damages the near grid |
| `disc.rs::serve`, the served disc's `aim` | `PlayerId::One` | `PlayerId::Two` | every serve is unconditionally owner 0 (`$a9bc`), real player 2's |
| `player.rs::hit_test`, player 1's dock | `if aim==One` | `if aim==Two` | raw 0 docks player 1 (`$1116e`) |
| `player.rs::p2_hit_test`, the catch window | `if aim==One` | `if aim==Two` | raw 0 (still player 2's own serve) is what opens player 2's catch states |
| `player.rs::strike`, player 2's dock | `if aim!=One` | `if aim!=Two` | raw non-zero docks player 2 (`$c9a6`) |
| `player.rs::anticipate`, `theirs` | `match who {One => aim!=One, Two => aim==One}` | `disc.aim == who` | the two hand-tuned arms were compensating for the same mismatch `holder` was; once `aim` and `who` share a convention the gate collapses to one comparison |
| `disc.rs::step`, far wall force-or-transfer (new) | not modelled | `if aim==One` | raw 0xFF (real player 1) is what forces `dir_kind` and damages the far grid -- discr-ovl.3's other half |

Every site above that pre-existed is a **literal swap of the `PlayerId::One`/
`Two` compared against `disc.aim`**, nothing more -- the polarity change is
entirely at the boundary and at each comparison, never in the surrounding
logic, which is why the fixture numbers hold exactly rather than needing new
tolerance. Verified against all nine tracecheck gates, unchanged from their
pre-flip numbers (`golden`/`tile_damage` 99/214 both modes, `p1_walk` 274,
`handover` 21 bare / 222 skip-waived, `bonus` 150 skip-waived / 22 bare) --
`handover.ndjson` is the fixture that actually exercises both raw values on
the same disc slot (frames 259 and 339), so it is the trace that would have
caught a wrong flip, the way the lone tracecheck-only attempt was caught by
`p1_walk` regressing to 10. `docs/state-schema.md`'s `discs[n].aim` row is
updated with the closure; the row itself stays `waived:discr-ovl.2` (fed, not
compared) since `disc-core` still has no writer for the field or the four
possession counters it steers (discr-st8).

### discr-ovl.3: the far bank, compared

The far bank ($7596, `disc_core::GameState::tiles_far`) has existed in
`disc-core` since the four-slot collapse work, and the oracle has emitted it
(`banks`, both bank's 16 cells each) since Part 10e -- but nothing ever
compared it: `tracecheck`'s `checks()` had no `tiles_far[n]` rows, and
`scripts/oracle_diff.py`'s labeller fell through to "unlabelled" for
`$7596..$7616` even though the differ's window ($6a00-$76a0) already covered
those bytes.

Both gaps are closed the same way the near bank's own rows work: `checks()`
gains `tiles_far[n].tile_type`/`tiles_far[n].hp`, gated on the trace actually
carrying `banks` (`not_in_trace` reports the two rows by name on an older
trace, the same shape `discs[n].damage` already uses for a pre-Part-10
trace); `oracle_diff.py`'s `label_for` gains a `$7596..$7616` case. Since the
column and the seeding already existed, `disc::step`'s far-wall branch is the
only genuinely new code: `$a5d6`/`$9f5e` mirrors the near wall's
`$a618`/`$a24c` exactly (the cell-index formula, `disc_cell`, is shared --
"$9f5e is $a24c instruction-for-instruction" already established above, and
the substitution touches only the bank base and `$6d9a`/`$6d1c`, not the
column read), forcing `dir_kind` to `FAR_WALL_DIR_KIND` (`-1`, the mirror of
[`SERVE_DIR_KIND`]) and calling `impact()` against `tiles_far` instead of
`tiles`.

`tests/fixtures/farbank.ndjson` (295 idle frames, a fresh CHALLENGE seed,
`tests/fixtures/farbank.provenance.md` has the full recipe) confirms the
seeded bank against a live trace for 34 ticks -- both banks' cell 7 loses its
bonus flag (bit 7) in lockstep at frame 35, the same placer
(`$9b28`/`$9b32`, "SETS BIT 7, near bank ... and the far bank, same slot",
above) already named for the near bank, and `disc-core` has no model for bit
7 on either bank (the same discr-dc0/discr-ovl.4 gap `bonus.ndjson` already
gates around), so it diverges there -- reported on the near bank's
pre-existing `tiles[7].hp` row since schema order checks it first, not
because the far bank disagreed any earlier. `FARBANK_MIN_AGREE = 34` in
`mise.toml`, both bare and `--skip-waived` (this capture's player 2 rows do
not diverge before tick 34 either).

**What the fixture does not reach, and what was tried**: a genuine far-wall
DAMAGE hit needs a disc already owned by real player 1 to cross `$7596`'s
wall a SECOND time, which needs player 1 to reflect it (body-box bounce)
before it reaches the near wall and transfers back unconditionally. Multiple
idle captures (three fresh seeds) all show the same disc transferring out and
back with no interruption; a scripted attempt landed player 1 within single
digits of the disc's X at the crossing frame with no bounce resulting,
suggesting either the body-box test wants more than X overlap at one sampled
frame or the real collision resolves inside a multi-pass tick a single-sample
trace cannot see (Part 11f/11g's "0, 1 or 2 passes a frame" applies here
too); every attempt also hit the same hard ceiling, an unstubbed floppy/PSG
access around frame 460-500 consistent with a round-transition disk load the
oracle's stub list was never built to cover. The far-wall damage branch is
therefore modelled from the disassembly and code-reviewed against the
near-wall branch it mirrors, but **untested by any committed fixture** --
the same shape as discr-ovl.1's player-1 racket path (`$11030`-`$110a8`,
closed as "decoded, not fixture-exercised" since neither player ever swings
in either fixture). Full attempt log and recipe for whoever picks this up:
`tests/fixtures/farbank.provenance.md`.

Files: `crates/disc-core/src/disc.rs` (the flip's `disc.rs` sites, the
far-wall branch, `FAR_WALL_DIR_KIND`, a new unit test mirroring the near-wall
one), `crates/disc-core/src/player.rs` (the flip's four sites),
`crates/disc-tools/src/main.rs` (the feed flip, `tiles_far[n]` compared
rows, `SCHEMA_COMPARED`/`SCHEMA_WAIVED`), `docs/state-schema.md` (two rows
moved Waived -> Compared, both owner-polarity and far-bank prose updated),
`scripts/oracle_diff.py` (the far-bank label), `oracle/disc-oracle.c`
(comment only), `mise.toml` (`FARBANK*`, wired into `core-check`/
`tracecheck`), `tests/fixtures/farbank.ndjson` + `.provenance.md`. Full gate
table and the flip's own regression history: `reports/part12-farbank.md`.

## Part 12 (round): the four counters get a writer, and init/round-over/win are named without a fixture (discr-st8)

`bd discr-st8` asked for round init, scoring and win/loss -- the last
undecoded gameplay system. `reports/part12-owner.md` had already pinned the
four possession counters' writer PCs and directions (the serve and the two
wall handlers); this part gives them a `disc-core` writer, and decodes --
from the static image only, no fixture crosses a round transition -- what
starts a round, what ends it, and what decides who won it. Full chain, every
instruction: `reports/part12-round.md`.

### The four counters are computed now

`crates/disc-core/src/round.rs` (new): `transfer_at_far_wall` and
`transfer_at_near_wall`, called from `disc::step`'s two wall-bound match
arms, move `players[0]`/`players[1]`'s `discs_out`/`disc_cap` in lockstep --
the far wall moves player 2's pair DOWN and player 1's UP, the near wall the
exact mirror. Serve (`GameState::update`) and catch (`player::hit_test`/
`p2_hit_test`) already wrote `discs_out`; this was the missing third writer.

Both fields came OFF `docs/state-schema.md`'s waived list and into the
compared one (`players[0].discs_out`/`disc_cap`, `crates/disc-tools/src/
main.rs`'s `checks()`); the unconditional `disc_cap` feed in
`feed_disc_inputs` is gone. `tests/fixtures/p1_walk.ndjson` (`--min-agree
274`, the WHOLE trace) now exercises the far-wall transfer live -- frame 220,
`disc[0].own` 0 -> 255 -- with both fields genuinely computed, and the gate
holds at 274/274. `tests/fixtures/handover.ndjson` records both directions on
one disc slot (frames 259 far wall, 339 near wall), but `disc-core`'s own
replay of it diverges earlier (tick 222 skip-waived, tick 21 bare) on an
unrelated `discs[0].active` gap, so the near-wall transfer is measured
against that fixture's own recorded columns, not a passing tracecheck run
past frame 339 -- documented in `round.rs`'s own module docs rather than
claimed as tracecheck-verified.

*Superseded:* the `$6ca0.b != 1` training gate on both transfers is modelled
(`disc.rs`, `$a5e2` / `$a624`; round-rules) and training is compared over whole
stages (`training_stage*.ndjson`). When this was written it was not.

### Where `$aa50` sits: the round-start init chain

Ghidra's own analysis has no xref to `$aa50` and no operand-scan hit either
(`xref`/`scan aa50` both return zero) -- it sits in the same undissassembled
span Part 12b's `$968a` RNG reseed was found in, outside Ghidra's own CFG
walk from its entry points. A raw byte-pattern scan of `discram.bin` with
`capstone` (same technique as `reports/part12-rng.md`/`part12-dirkind.md`)
finds the one `bsr.w` that reaches it: `$965c`, inside a ~20-call chain from
`$9628` to `$96b6` that is unmistakably round-start init -- it falls straight
through into the already-known main VBL loop at `$96ba` (`move.w
$6ab8,-(a7)`, `GameState::update`'s own `$a4ea`/`$10eac` calls).

`$aa50` itself (disassembled in full, all 8 disc records): `active` and the
owner byte cleared, `world_y := 0x52` (82, `disc::SERVE_WORLD_Y`'s value
minus one -- not the same field, see its own doc comment), and a previously
undocumented word, `disc+$18 := 3`, right after `damage` (`+$16`) and before
the excluded pointer at `+$1a`. This crate does not carry it; flagged, not
chased further (no offset-relative xref technique reaches register-relative
accesses like this one without a full disassembly of the surrounding loop,
which was out of this pass's budget).

In the same chain: `$9682 clr.b $6c83` (the round-over tally, below) and the
already-known `$968a move.b $6ab5,$6c5d` RNG reseed (Part 12b), plus roughly
twenty other `bsr`/`jsr` calls to subsystems this pass did not open.

### The round-play loop, the round-over threshold, and the mode byte

`$9600`-`$97d6` is the per-VBL loop that plays one round: `$9700`-`$972e` is
the VBL-pacing wait (computing `$6ab8`, the pass count `GameState::updates`
already models from the trace side); `$96ba`-`$96cc` is the already-known
main update (`$a4ea` disc loop, `$10eac` player dispatch); `$97d0 cmpi.b
#1,$6c56; bne.w $9698` loops back for another frame unless `$6c56 == 1`
(unidentified, not chased).

*Read since as:* `$6c83` counts finished end sequences (the loser's, then the
winner's), not deaths; a match is one bout ("Match setup, clock and end").

`$6c83` is a GLOBAL counter -- not per player -- bumped +1 by each player's
own state-23 terminal handler: `$10abe` for player 1 (this file's own state-23
section already named the bump, "$6cab by 3 and $6c83 by 1"), and its exact
mirror at `$c3b6` for player 2. State 31's shared fallthrough into state 23's
terminal code (this file's own "state 31 forces an immediate round reset"
finding) reaches the same bump, so both of this project's known round-ending
triggers -- energy death and the sustained-jump exploit -- fund the same
counter.

`$9746`-`$975c` reads it against a threshold gated by `$6ca0`, read as a BYTE
at player 1's own base address (`+$00` -- distinct from any modelled `Player`
field, which starts at `+$02`): **`$6ca0` is the game-mode byte.** `cmpi.b
#1,$6ca0` recurs at `$9746` and `$97a8` in this same loop, and independently
at `$116c4` (`docs/disc-notes.md`'s discr-qqt section, "set to `$10` only
when the mode byte `$6ca0` selects training") -- three unrelated call sites
agreeing that 1 selects training. Training ends the round on the very first
death (`tst.b $6c83; bne.w $97ea`); challenge and tournament wait for two
(`cmpi.b #2,$6c83; bge.w $97ea`). This also RETRACTS `reports/
part12-owner.md`'s framing of the wall transfer's `$6ca0.b != 1` gate as "an
apparent flag on player 1's own record" -- it is not a flag on the record at
all, it is the mode selector, and the wall transfer is gated OFF entirely in
training.

### Win/loss: a previously undocumented field at `player+$72`

`$97b2`-`$97cc`, reached once a separate latch (`$6c9c`) permits it: `move.w
$6d12,d0; cmp.w $6d92,d0`. `$6d12` is player 1's base (`$6ca0`) plus `$72`;
`$6d92` is player 2's base (`$6d20`) plus the same offset -- one word past
`throw_damage` (`+$70`), previously undocumented. Whichever side is SMALLER
gets `down` set on ITS OWN record, and the LARGER side gets its own
`round_over` set (consistent with `round_over`'s established meaning,
"my opponent is out, I should stop too"): `$6d12 < $6d92` sets `$6d2d`
(p2 round_over) + `$cac` (p1 down); `$6d12 > $6d92` sets `$cad` (p1
round_over) + `$6d2c` (p2 down); equal does nothing.

A raw scan for writers of `$6d12`/`$6d92` finds a BCD-style
incrementer-with-carry at `$9938` (mirrored at `$9956` for player 2): `addq.w
#1` to a second word at `+$74`, then a predecrementing byte-walk back toward
`+$72` that clears each digit and carries into the one above it once it hits
`$a` (10). That shape -- a display-ready multi-digit counter with carry --
reads as a SCORE, but nothing on hand ties it to a specific event: no
fixture's `player+$72` ever moves, so this is named by its writer's shape,
not by an observed increment. `scenarios/round_watch.yaml` (new, unrun) is
built to watch it live across exactly this kind of exchange.

### The round-over exit, and where the FDC boundary actually sits

`$97ea`: `clr.b $6c4a` (the "round active" flag `$9658` set in the init
chain), a `jsr`, `clr.b $6c4a` again, one more VBL wait, then `rts` back to
its caller. `reports/part10-report.md` found the round's end without its
beginning; this part finds the beginning (`$9628`-`$96b6`) and the counter
that triggers the end (`$6c83` against `$6ca0`'s threshold), but `$97ea`'s
own caller -- whatever loads the next round or the match summary off floppy --
is outside every snapshot this project has taken. That caller is where the
FDC boundary actually sits, one level up from anything disassembled in this
pass.

### What is implemented, and what stays decoded-only

Only the four counters' wall-transfer writer (`round.rs`) is implemented and
gated. Round init, the round-over threshold and win/loss are decoded but not
modelled: no committed fixture crosses a round transition (the oracle cannot,
by design -- KNOWN_ISSUES -- and no live Hatari capture in this project's
history brackets one either), so there is nothing on hand to measure a
`GameState` model against. `docs/state-schema.md`'s round/score/win row stays
`waived:discr-st8`, reworded to name the addresses now known rather than the
two it used to cite. A future fixture needs a live Hatari watch armed on
`$6c83`/`$6ca0`/`$6d12`/`$6d92`/`$6c4a` from mid-round through the `$97ea`
exit and into whatever comes next; `scenarios/round_watch.yaml` is the
scaffold, and `scripts/ramdiff.py` on a `dump: pre`/`dump: post` pair
bracketing the transition would catch every field it writes, not just the
ones this pass already guessed.

## The animation cell format, and killing three feeds (Part 12, discr-rxx.1)

Part 10h decoded the *shape* of an animation sequence -- six-byte cells, a
four-byte frame pointer and a two-byte hold, ending in a zero longword -- and
named the eleven the fixtures touch by their loading site. What was still
missing was the frame pointer's OWN target: the 20-byte block `$f1ca` copies
out of it every frame, which is where `player+$1a` (`x_delta`) and
`player+$1c`..`+$22` (`hit_box`) actually live. This part reads that block
directly out of `discram.bin`, reconstructs `anim_cursor`/`x_delta`/`hit_box`
in `disc-core` from the tables alone, and measures it against all six
committed fixtures.

### The frame block: two fields at fixed offsets, the rest sprite data

A cell's first four bytes ARE a pointer (already established); dereferencing
it lands on the frame block `$f1ca` copies 20 bytes of. Reading every cell of
every sequence `player.rs` already carries a table for (20 sequences, all 20
already cross-validated below) and comparing against the one measured value
Part 10d named -- player 1's standing hit box, `[-3, 11, -20, 18]` -- pins two
of those 20 bytes exactly:

```
frame block + $00  ten bytes of sprite/graphics data this crate does not carry
frame block + $0a  word    x_delta        (player+$1a)
frame block + $0c  word    hit_box[0]     (player+$1c)
frame block + $0e  word    hit_box[1]     (player+$1e)
frame block + $10  word    hit_box[2]     (player+$20)
frame block + $12  word    hit_box[3]     (player+$22)
```

Confirmed three ways, none of them a guess:

1. **The holds fall out right.** Extracting every cell of all 20 sequences
   directly from `discram.bin` -- `(ptr, hold)` pairs read as a raw 6-byte
   struct, no disassembly -- and comparing the `hold` half against the
   `holds` arrays `player.rs` already carries (hand-transcribed in Part 10h,
   independently, from the handler disassembly) matches on all 20/20 with
   zero discrepancies. The cell format was derived purely from the frame
   BLOCK's own layout; the holds check is a completely independent
   cross-validation, and it holds.
2. **A sixth sequence, never catalogued, falls out of the same reader with
   the same shape.** `golden.ndjson` frame 0 seeds player 2's cursor at
   `$44b6` -- inside no table Part 10h named. Walking backward by 6-byte
   cells from it lands on a table base at `$449e`: six cells, hold 4 each,
   terminating cleanly at `$44c2`. Nothing about the reader was tuned to find
   this; it is what the SAME extraction produces when pointed at an address
   the fixtures merely happen to start inside.
3. **The one measured value matches exactly at the one cell it should.**
   Player 1's standing hit box, `[-3, 11, -20, 18]` (Part 10d), is cell 0 of
   BOTH idle tables (`$2c78`/`$468c`) under this offset scheme. Player 1's
   first frame of being knocked down, `[-4, 11, -19, 16]` (also Part 10d), is
   cell 0 of `ANIM_STRUCK_DOWN`/`ANIM_P2_STRUCK_DOWN` under the same scheme.
   Both hit on the first try.

`crates/disc-core/src/player.rs` embeds all 20 sequences' frame data as a
`Frame { x_delta, hit_box }` array parallel to each `Anim`'s `holds`, one
`const FRAMES_*` per sequence with the ST addresses of every frame block
cited in a doc comment -- the same convention the crate already uses for
other extracted tables.

### The cursor rule: `base + 6*cell`, and the tail's OWN two endings

`anim_cursor` (`player+$3a`) is not a separate piece of state to track --
it is `anim_base + 6*anim_cell`, recomputed inside `anim_tick` every time the
cell advances. The interesting part is not the arithmetic; it is exactly
WHEN a cell's frame data is visible, which turned out to have two different
answers depending on how the NEXT sequence gets entered.

**A natural mid-sequence advance is one full tick behind its own cursor.**
`golden.ndjson` frame 7: `anim_cursor` already reads `$2c96` (cell 5), but
`hit_box` still reads cell 4's `[-3, 11, -20, 18]`, not cell 5's `[-4, 11,
-20, 18]` -- catching up only at frame 8. `$f1ca`'s copy and the cursor
advance are both in the SAME tail invocation, but the copy runs first, using
the cell that is ABOUT to be superseded; the advance that follows updates the
cursor for next time, not the data just copied. `anim_tick` already does
this in the right order (copy, then decrement-and-maybe-advance), which is
why this part changed nothing about it.

**A generic fallback -- `$f202`'s own idle reload, reached when a sequence's
ending has nowhere more specific to hand off to -- reuses that SAME copy
rather than running a second one, but a distinct fresh dispatch (a NEW state
committing to its own sequence) gets a second, immediate tick.** Both halves
are measured, not assumed, and they read almost identically from `hit_box`
alone but differ once cross-checked against `anim_cursor`:

* `golden.ndjson` frame 71: a struck-down player's sequence just ended,
  landing on state 0. `anim_cursor` ALREADY reads `$2c78` (idle's base), but
  `hit_box` still reads `[-6, 11, -18, 16]` -- struck-down's stale cell, not
  idle's `[-3, 11, -20, 18]`. `struck_down`'s ending (`enter_anim(idle)`, no
  second tick) matches this exactly.
* `golden.ndjson` frame 14: the turn transient's sequence ends into WALKING
  instead. `hit_box` reads `[0, 11, -19, 17]` on that SAME tick -- `$2a8a`
  cell 0's real data, not the turn's stale `[-3, 11, -20, 18]`. Landing on a
  walk gets `enter_anim` FOLLOWED BY an explicit `anim_tick`, the same shape
  `enter_turn`'s own entry already used.

The hold count carries the same asymmetry, and it is the more consequential
one: a fallback that does NOT re-tick still consumes one unit of the fresh
sequence's hold immediately (`enter_anim_fallback`, used only for turn's
landing-on-idle arm) -- `golden.ndjson`'s second idle stretch (frames 32-37)
shows cell 0's 6-hold cell for five samples, not six. A fallback OR a natural
entry that does not go through this specific path (struck-down/up's own
ending, idle's own 16-cell wraparound, `run_out`'s ending) shows the FULL
hold: `golden.ndjson` frames 71-77 and `tile_damage.ndjson` frames 157-163
each show six full samples of idle's cell 0. Both are measured against
distinguishable evidence (the two idle cells, `[-3,...]` vs a table whose
cell 0 and cell 1 differ), not inferred from one ambiguous case.

### Player 1: 100%, nothing waived, across every established fixture boundary

`crates/disc-core/tests/anim_measure.rs` -- a standalone measurement, written
before `main.rs` was free to edit, that copies (not calls into)
`disc-tools`'s own seed/feed/passes logic so the numbers below carry the same
weight as `tracecheck`'s -- drives all six fixtures with `anim_cursor`,
`x_delta` and `hit_box` UNFED for player 1, comparing the reconstruction
against the trace every tick:

| fixture | ticks reconstructed | player 1 agreement |
|---|---|---|
| `golden.ndjson` | 99/99 (whole fixture) | 3/3 fields, 100% |
| `tile_damage.ndjson` | 214/214 (whole fixture) | 3/3 fields, 100% |
| `p1_walk.ndjson` | 274/274 (whole fixture) | 3/3 fields, 100% |
| `handover.ndjson` | 53 (an unrelated `discs[1].world_x` gap) | 100% up to there |
| `bonus.ndjson` | 64 (an unrelated `discs[1].world_x` gap) | 100% up to there |
| `farbank.ndjson` | 35 (an unrelated `tiles[7].hp` gap, discr-dc0) | 100% up to there |

Every one of the three fixtures with an established "nothing waived, nothing
resynced" boundary (golden 99, tile_damage 214, p1_walk 274) reproduces that
WHOLE boundary with player 1's animation cursor, X delta and hit box
reconstructed rather than fed -- zero player-1 mismatches on any of the three
fields, on any tick, in any of the three. The other three fixtures' own
established boundaries are gated by fields this bead does not touch (disc
physics, the far bank's bit-7 tile gap); this reconstruction runs cleanly
through all of them too.

One seeding gap this measurement needed, orthogonal to the format itself:
`disc-tools`' `Frame::seed` hardcodes `anim_cell`/`anim_hold` to 0 at frame 0,
which was harmless while `anim_cursor` was fed every tick regardless but is
wrong whenever frame 0 does not catch player 1's idle sequence at its very
first cell -- `golden.ndjson` frame 0 sits on `ANIM_P1_IDLE` cell 4 (one of
the 48-hold pauses) with only 7 ticks left on it. `anim_cursor` DOES have a
column, and the true remaining hold is recoverable by counting how many of
the FOLLOWING frames still show the same cursor (the whole trace is on disk
already, so this is available at seed time). `disc-tools`' new `seed_from`
helper does this once, at the one call site that seeds a replay's starting
state; every other `.seed()` call (feeding, resyncing, single-frame
comparisons) is untouched.

### Player 2 stays fed, and why that is a state-machine gap, not a format one

*Superseded (live-opponent-animation group 3):* player 2's animation is
computed and compared, and the snapshot wrapper below is gone ("Player 2's
animation is computed, not fed"). The text is the history.

Player 2's copies of all three fields stay fed. Two independent facts, not
one waiver of convenience:

* **Its own sequences are not fully catalogued.** The `$449e` table found
  above is one that surfaces within the first few ticks of `golden.ndjson`
  alone; player 2's idle/walk cycle is not the same well-understood territory
  player 1's is (`discr-75o`/`discr-b6x`'s existing scope, not this bead's).
* **The serve gate reads player 2's `anim_cursor` directly**
  (`disc::THROW_STATES`, `crate::player::step`'s doc). A wrong reconstructed
  value there would desync the serve trigger and corrupt the disc simulation
  for BOTH players -- observed directly while building this: reconstructing
  player 2 unconditionally regressed the disc loop (`discs[0].world_x`
  diverging inside what used to be golden's clean 99-tick run) the moment
  player 2's own uncatalogued sequences produced a wrong cursor.

`crate::player::step` is now a thin wrapper: it snapshots player 2's
`anim_cursor`/`x_delta`/`hit_box`, runs the real step (which may still touch
them internally, exactly as it could before this bead), and restores the
snapshot for player 2 only. Player 1 passes through untouched. This is what
makes "reconstruct player 1, keep player 2 fed" a real, enforced split rather
than a hope that nothing internal happens to touch player 2's copies.

### The three schema rows, split by player

`docs/state-schema.md`'s `players[n].anim_cursor`/`hit_box`/`x_delta` --
generic rows covering both players uniformly under `discr-75o` -- are gone.
In their place: `players[0].anim_cursor`/`x_delta`/`hit_box`, three new rows
in the Compared table (25 compared fields now, up from 22); and player 2's
copies folded into the existing `players[1].*` blanket row (`waived:
discr-b6x`, unchanged bead, now 8 fields instead of 5) -- the same shape
`disc_cap` used when discr-st8 gave it a writer for player 1 only. `checks()`
in `main.rs` only pushes the three new fields for player 0: a fed field can
never appear there (it would just compare against the echo of last tick's
own value `feed_disc_inputs` set moments before), which is why
`throw_dir_kind`/`throw_damage`/`reach` have no row either, for either
player.

Full format spec, per-fixture numbers and the feed-retirement patch:
`reports/part12-anim.md`.

## Player 2's own animation tables, and why its feed stays (Part 12, discr-rxx.2)

*Superseded:* the feed is gone ("Player 2's animation is computed, not fed").
The missing mechanic was the walk's `d2` cursor hold (Part 11d).

The direct sequel: catalogue every sequence player 2's own state handlers
enter, reconstruct its three fields the same way, and retire its feed too --
if it measures 100%. It does, for four of the six fixtures; the other two
found a real, still-open mechanic this bead does not decode. Full catalogue,
per-fixture numbers and the six bugs found: `reports/part12-p2anim.md`. This
section is the narrative.

### Six new tables, all read straight off the ROM

Walking the same reader backward from where player 2's fixtures already
start (mid-walk, mid-throw -- never conveniently at cell 0) named its own
idle/walk/turn/up/down sequences:

```
ANIM_P2_WALK_LEFT   $449e   6 cells, hold 4 each   -- the table discr-rxx.1
                                                       already surfaced and named
                                                       but did not catalogue
ANIM_P2_WALK_RIGHT  $434a   6 cells, hold 4 each
ANIM_P2_TURN_LEFT   $4992   1 cell,  hold 4         -- turning INTO or OUT OF a left walk
ANIM_P2_TURN_RIGHT  $4988   1 cell,  hold 4         -- the same, right
ANIM_P2_UP          $4522   6 cells, hold 4 each    -- state 5, holding UP from standing
ANIM_P2_DOWN        $459a   6 cells, hold 4 each    -- state 6, holding DOWN; the SAME
                                                       six frame blocks as UP, in reverse
```

Player 1 loads one turn table (`$2f7e`) for both directions; player 2 has
two, genuinely different tables (`$4992` vs `$4988`) -- not a simplification
this crate imposed, a real asymmetry in the image, confirmed by `golden.
ndjson` frame 7 (turning out of a left walk, `$4992`) and frame 86 (out of a
right walk, `$4988`).

Two more tables surfaced but stay uncatalogued-into-behaviour on purpose:
`$463e`/`$465a` are the two checkpoints player 2's own state 19 commits on,
reached only via a third, undecoded branch of the anticipation cascade
(`$cc98`, installing hook `$a88a`) that `farbank.ndjson` exercises at frame
48 -- past that fixture's own established boundary, so wiring it would be
measuring against nothing. `$439a` (8 cells, hold 3, a visibly different
"stumble" shape) is a "step over a hole" sequence player 2's walk-right
handler can substitute in, under a probe no fixture's floor ever triggers.
Both are named in `reports/part12-p2anim.md` for whoever picks up `discr-tun`.

### Five bugs `discr-rxx.1` didn't catch, because player 1's own data is
### ambiguous about them

Reconstructing player 2 against these six new tables surfaced five real gaps
in the SHARED tail/dispatch machinery -- not new code paths, existing ones
that were subtly wrong in a way player 1's own values never exposed:

* `anticipate()` dispatched `STATE_INTERCEPT`/`STATE_REACH` via a bare
  `enter_anim`, no follow-up tick -- `enter_anim` alone never copies
  `hit_box`/`x_delta`, only `anim_tick` does. Caught at `golden.ndjson` frame
  22, where player 2 enters the intercept pose. (Briefly a double-tick once
  paired with the very next bug's fix, before checking the ASM again: the
  dispatch itself ends in `rts`, not `bra $ac40` -- the SAME-tick follow-up
  call into `intercept()`'s own ongoing handler is what performs the copy,
  because `GameState::update` runs the disc loop, where `anticipate` lives,
  BEFORE the per-player dispatch, where `intercept` lives.)
* `intercept()`'s three non-committing exits returned early with no tick at
  all, when the ASM (`$c1b0`/`$c1b8`/`$c1cc`) shows every one of them still
  falls through to the shared tail. Left the intercept pose's whole
  animation frozen. Caught at the same frame, the very next tick.
* `p2_throw_choice`'s "fire alone" and "already at the disc cap" exits had
  the same shape of bug -- both `bra $ac40` in the real ST, neither ticked
  here. Caught at `tile_damage.ndjson` frame 60, Part 10j's own "the AI holds
  `$80`" frame -- previously read as "does nothing", which was only half
  true: it does nothing to the THROW, but the tail still runs.
* `turn()`'s idle-landing arm used `struck_down`'s verified "stale copy, no
  second tick" shape, on the assumption both endings share it. Player 1's
  own `ANIM_TURN` hit box happens to equal `ANIM_P1_IDLE` cell 0's, so
  nothing in player 1's data can tell a stale reuse from a fresh tick apart.
  `ANIM_P2_TURN_RIGHT`'s hit box does not coincide with `ANIM_P2_IDLE`'s, and
  `golden.ndjson` frame 89 shows the FRESH value the instant `state_index`
  changes -- so turn's two endings are symmetric (both fresh dispatches),
  and only `struck_down`/`struck_up`'s own endings are the genuinely stale
  ones, independently confirmed by their own differing values.
* `walk()` ignored `anim_tick`'s `Ended` result, so a walk running longer
  than its own table (six cells) ran `anim_cell` straight past the end.
  Every committed player-1 walk and every SHORT player-2 walk (golden,
  tile_damage) is short enough this never mattered before. Fixed to
  self-wrap, fresh, the same shape as the other four fixes above -- caught
  at `p1_walk.ndjson` frame 107, the first walk-right run long enough to
  exhaust the table.
* `disc::THROW_STATES`' release gate, in `GameState::update`, read
  `anim_cursor` AFTER `player::step` ran for this tick -- using this frame's
  freshly-ticked value where the real ST's own handler (`$c06e`) reads the
  cursor as the PREVIOUS frame's tail left it, before running its own copy.
  Invisible while player 2 was fed (`feed_disc_inputs` itself feeds from the
  previous frame, reproducing the same lag by construction); the moment
  player 2's reconstruction ran live it fired the serve one tick early.
  Fixed by snapshotting the cursor before the per-player step loop. Caught
  at `golden.ndjson` frame 51 (the served disc's `world_x` off by exactly
  the thrower's own step).

All five are shared code paths, fixed for both players, and player 1's own
274/274 (`p1_walk.ndjson`, `discr-rxx.1`'s original bar) still holds
unchanged with all five fixes in place.

### What's left, and why the feed stays

`p1_walk.ndjson` (frame 135) and `bonus.ndjson` (frame 144) both diverge on
`ANIM_P2_WALK_RIGHT` exhausting a cell one tick earlier than the ST. Both are
long walk-right runs; golden's and tile_damage's are short (2-3 ticks) and
never reach a second cell. Reading player 2's REAL walk-right handler
(`$b1d8`, not assumed from player 1's much simpler `$f7f6`) shows why: an
entire extra mechanic -- a column-table probe that can substitute a "step
over a hole" sequence, and a separate wall-approach parabola calculation --
runs between the step and the shared tail, and nothing here says which part
of it perturbs the hold timing. `reports/part12-p2anim.md` has the full
disassembly excerpt and the exact addresses.

House rules: 100% agreement per fixture or the feed stays. Two of six are
short of it, so `crate::player::step`'s snapshot/restore for player 2 stays
exactly as `discr-rxx.1` left it, and `disc-tools/src/main.rs` keeps feeding
player 2's three fields unchanged. All ten required gates hold at their
established numbers -- verified against the real `tracecheck`, not just the
standalone harness. `discr-tun` (child of `discr-rxx`) is filed for the
remaining walk mechanic, with the frames and addresses above as its starting
point.

## External corroboration: the original manual confirms the tile-HP model (Part 13)

`assets/disch/INSTRUCT.TXT` (the game's manual, from PP's 2012 HD
adaptation) independently corroborates two reverse-engineered findings,
with no access to our traces: the wall/floor tiles carry a hit count
rendered as a shape cycle -- pentagon(5) -> square(4) -> triangle(3) ->
equals(2) -> circle(1) -> gone -- which is exactly the per-tile HP byte
(`tile+$02`) and per-disc damage (`disc+$16`, writer `$a34c`/`$a310`) this
project measured; and lemniscate tiles are indestructible, matching the
type-word gate. It also states the arena as 2x4 floor + 2x4 back-wall
tiles per player with wall tile N destroying floor tile N -- the two
banks (`$7616`/`$7596`) read as 2x(2x4) per side. Win conditions
per the manual: drain the life meter, or destroy all standable tiles --
the second is the round-end condition discr-st8's decode bounded but no
fixture crosses. `docs/loriciel-formats.md` documents the file formats
this arrived with.

## NSQ frames decode to pictures: `$1170` is the blit pass, and the old run lengths were one too long (Part 14, discr-lul)

Evidence base for `*.NSQ` playback in `LAUNCHER.HA` (load `$1000`; `capstone`
over the raw bytes; full listings in `reports/part14-nsq.md`). Supersedes the
Part 13 reading (`reports/part13-codec.md` Finding 4, `reports/part13-formats.md`
§1), which took `W == 0` for an unfinished hand-off to a second stream reader
and put the leftover accounting disagreement down to that.

- **One `$1048` call = one frame = two passes.** After `$10ac` (`d1 := $FFFF`)
  and the scan `$10b6`-`$10ba`, `a5` still points at the frame's row table
  (the words before the first `$FFFF`) and `a4` at the byte after that
  `$FFFF`. Pass 1 (`$10c4`-`$116c`, reads `a4`) fills a bank of 32-byte
  tiles; `W == 0` (`$10d0`/`$10d2`, `d3 == 0`) ends it and enters pass 2
  (`$1170`-`$125c`, reads `a5`), which walks the row table as screen-blit
  records and ends at that table's own `$FFFF` (`cmp.w d1,d0` at `$1172`;
  `d1` is touched nowhere else between `$10ac` and the `$1264` restore). Nothing
  after `W == 0` is read through `a4`, and no branch in `$1170`-`$1268` goes
  back to `$10c4` (`$111e`/`$116c` are pass 1's own loop).
- **Pass 1** (`W = src[i+1]<<8|src[i]`): `tile = (W & $7ff0) >> 4`, `nib = W & 15`.
  `W & $8000 == 0`: `(nib+1)*32` raw bytes. Else `(nib+1)*16` words as runs until
  the budget is exactly zero (`$111a`/`$111c`): control byte `c < $80` is a fill
  of **`c`** copies of the next word, `c >= $80` is **`c & $7f`** literal words
  (`$10fc`-`$1108`, `$110e`-`$1116`: `d2 -= d0` before `subq.w #1,d0`, then a
  `dbra` loop). The previous decoder used `+1` on both; with that, 47/50 of
  `50.NSQ`'s and 25/27 of `LORI.NSQ`'s non-empty streams overshoot their budget
  and "finished" only by tolerating it and wandering to a later zero word.
- **Pass 2**: word `(w & $f800) == $f800` is a position (`cell = w & $7ff`;
  40x25 grid of 8x8-pixel cells, `row,col = divmod(cell, 40)`, `$118c divu #$28`)
  followed by a record word; any other word is a record continuing at the next
  cell. Record: `tile = w & $7ff`, `reps = ((w & $7800) >> 11) + 1`, `w & $8000`
  -> tile index advances per cell. Cell blit = 8 rows of `movep.l` (one byte per
  plane, stride 2) from bank words `[r]` and `[8+r]`.
- **Palette**: a frame whose first record word is not `$f800`-masked starts with
  a 32-byte record that `$126a` bit-descrambles to 16 ST `0RGB` words; the
  caller copies it to `$ff8240` (`$2c7e`/`$2c82`, source `[$2e8a]`, updated only
  when `$1260` returns a non-null `a0`, `$2cb8`-`$2cc2`).
- **Measured, strict, each file as exactly its `byte_size`, `assets/disch/DSC`**
  (`python3 scripts/loriciel_depack.py --nsq-check assets/disch/DSC`):
  `50.NSQ` 50/50, `LORI.NSQ` 36/36 (27 + 9 empty), where "accounted" requires
  all of: pass 1 reaches `W == 0` in the file with every budget exactly zero;
  pass 2 ends on the same `$FFFF` the scan found; every blitted tile was
  written by this or an earlier frame (4250 and 2332 blits, 0 violations);
  frame data ends (even-rounded) exactly at the next entry's offset, the last
  frame exactly at `byte_size` (`$10f34` = 69428, `$63f8` = 25592). With the old
  run lengths the same test passes 3/50 and 2/27 (+9 empty). The earlier
  "streams run 40-340 bytes past the end of `50.NSQ`" (the "10th offset") was an
  artifact of that bug and is retracted: no stream leaves its file.
- The old figures reproduce as: 50/50 + 36/36 (buffer runs on to the end of the
  disk image, decoder merely returned), 38/50 + 32/36 (file bytes only). The
  third (34/50 + 30/36) did not reproduce under any variant tried.
- Rendering the decoded bank/screen/palette gives the DISC title and arena with
  the three fighters (`50.NSQ`) and the Loriciel panther logo with "PRESENTS"
  (`LORI.NSQ`). Frame 0 blits all 1000 cells (and clears the screen, `$10a0`-
  `$10a8`); later frames are 2-86-cell deltas.
- **Open**: the caller exchanges `[$12a0]`/`[$12a4]` after every `$1048`
  (`$2cc8`-`$2cd8`), so successive frames land in alternating screens; the
  port uses one screen. Whether the second screen starts as a copy of frame 0
  or the deltas are against frame k-2 is not settled statically. Next
  measurement: Hatari breakpoint at `$1048`, log `a2` and a hash of the 32000
  bytes at `a2` on entry for the first six calls.

## Player 2's AI is whole: 18 tables, checked call by call (Part 15, discr-rxx.3)

Full account: `reports/part15-ai.md`. In short:

* `$d2cc` runs once per main-loop pass and writes `$6da1`. Its only caller is
  `$10ec6`.
* The rule table is chosen per opponent: `$ce7e` sets
  `$6da2 = ($e3f2)[$6c60 - 1]` at round start. 1..=15 are the roster, 16 is
  empty (training), 17 and 18 are short lists of unknown purpose. `$efa8` is
  opponent 15 only.
* 23 tests, 9 actions, 4 identities, 5 plan steps. All implemented in
  `disc-core::ai`; all 264,250 recorded calls across two sets reproduce.
* `$1556`, the reachability masks, change during a round (`$a07a` clears,
  `$9eca` restores).
* Floor hp for cell `c` is bank index `1 + c`.
* The wall transfer flips the disc's owner byte: `$a5ea` sets it, `$a62c`
  clears it. Both are skipped in training (`$6ca0 == 1`; modelled since
  round-rules).

**Retracted from Part 12 (AI):** the y arrival window `[ty-2, ty+2]` (it is
`[ty-2, ty]`); row 17's threshold of 90 (it is 100); the claim that the region
could not be disassembled.

## Match setup, clock and end, measured (round-rules 1)

Oracle runs of the original code; fixtures `tests/fixtures/match_*`, script
`scripts/match_probes.py`. This extends `reports/part12-round.md`.

**Setup** (`$9628`-`$96b6`, plus `$116ac` for the opponent record). `$9e92`
copies 64 bytes per opponent from `$6296` to 16 cells at `$759e` and 16 at
`$761e`: 8 hit tiles, then 8 walkable tiles with 1 hp. `$11684` reads 8 bytes
per opponent from `$6716`: player 1's disc cap, player 2's, four clock digits.
`$11542` rows are threshold, energy, reach, speed, damage; player 2's speed is
negated. Mode 0 uses opponent 1, training opponent 16.

**Entrance.** State `$1c`, x `$9f`, y 18 / 54; state 0 at x 117 after 76 VBLs,
for every opponent, with the clock already running.

**Clock** (`$81dc`). `$6c81` counts 49..0, the borrow is on the VBL that finds
it at 0; `$6c82` is set by the borrow that finds `$6c7c` already all zero.

**End.** `+$0c` is "lost" (`$111ca` energy below zero, `$10de4` fall, `$97cc`
time-up), `+$0d` "won" (`$f1b4` among others). `$6c83` counts finished end
sequences (`$10abe`, `$c3b6`): the end block leaves at 2, or at 1 in training.
At time-up with nothing finished it compares the score words, leaves a tie
running, and in training always gives the match to player 1. `$a55e` collapses
the discs of a side whose flags are set.

**Retracted:** `part12-round.md` reads `$6c83` as a count of deaths ("two
deaths end a round"): it counts the end sequences of one loser and one winner,
and a match has no rounds. The round-rules design also named a pending state
`$13` at setup: none is written.

Hatari (`scenarios/match_exit.yaml`, idle challenge match, opponent 15) reached
`$10abe`, `$c3b6` and the `$6c4a` clear at `$97f4`, 20 VBLs after the second.

## Match setup in disc-core (round-rules 2)

`GameState::new_match`; tables generated by `scripts/match_tables.py`.

**Entrance.** The sequences are `$28f0` (player 1) and `$4304` (player 2):
11 cells, holds 8 for six cells and 6 for five. Setup loads the first and
counts one off its hold, so the fighter is idle after 77 passes. From cell 6
(`$2914` / `$4328`) each pass adds `x_delta - 1` to x (`$10c94`, `$c588`):
-13 once, then -1, from 159 to 117. `$6d2b` is set by setup and stays set, so
the AI runs, and draws, during the entrance.

**Indestructible tiles.** `$9f98` / `$a28a` compare the whole hp word with 7.
The skip is itself skipped under bonus code 3, which does damage a 7
(`tests/fixtures/match_tiles.ndjson`).

**Modelled.** In training `$9a52` gives both sides bonus code 4 with a count
of 5000 (measured: `training_stage*.ndjson`), the code `$11178` tests before
taking energy off. `$81dc` counts it down only while the clock runs and not
after time-up, so hits score but take no energy; a claimed mark gives no code,
so it keeps the protection, and a fall still ends a stage. See "Training".

## The far bank collapses in its own pool (falling-and-floor-loss 2)

A far-wall destroy (`$a068` -> `$a10e`) claims one of four slots at
`$775e`..`$778e` (`$a138`-`$a16a`; stride `$10`, `st` the busy byte, target
`$75d6 + d5`). `$96ae bsr $a1d4` advances them through `$14980`, once per outer
iteration, before `$96b6` advances the near pool `$779e`. Measured in
`tests/fixtures/farhit.ndjson` (oracle, poked seed): far tile 8 is destroyed and
`$014994` clears `$7616` 49 frames later; near cells are untouched.

**Retracts** "four collapse slots" as a total: there are four per side. Also
retracts `disc-core`'s earlier behaviour, where a far destroy cleared the near
bank's walk copy.



## The finished frame and its palette bands (faithful-arena-rendering group 1)

At `$9700` the buffer at `($6aac)` holds a complete 320x200 frame; `$9702`
swaps it into `($6ab0)` and writes the screen base. A match frame has three
palette bands: lines 0-39 (colours 4-7 and 12-15 are `$0752`, set by `$8198`),
40-124 (the table at `$156FC`, colour 15 from `$6c54`, set by `$8320`) and
125-199 (colour 15 from `$1571a`, set by `$8362`). Checked against Hatari: see
`tests/fixtures/frames.provenance.md`.

## Player 1's depth movement, measured (player-one-offense 1)

States 5 (`$fb6e`) and 6 (`$fe32`), recorded in
`tests/fixtures/p1_depth.ndjson`. One row a frame; left or right adds one unit
of X; release loads idle with no tail pass. Sequences `$2b0e` and `$2b86`, six
cells of 4, the same frame blocks in opposite order. Past row 25 / below row 2
the state becomes 24 (`$2a22`) / 25 (`$2a56`), eight cells of 4, with no
sideways step on that frame.

**Retracted:** the status table said Left/Right in state 5 "bail to the
undecoded `$aae8` parabola calc". They move X by one; `$aae8` is called only
when that step leaves 8..152, on the way into state 13 or 14. It also said the
fire branch is taken on "fire (+availability)": with the counters equal and
DOWN clear, `$fb90` clears the fire bit and movement continues.

A destination cell with no floor steps the player back into 24, or sends them to
29 or 30 (`$fcdc`-`$fe2e`, `$ffa0`-`$100f8`). Since measured and implemented:
"Movement in depth: what stops it" below.

## Falling and the end sequences (falling-and-floor-loss 3)

Disassembled from `seeds/match_challenge.seed` and recorded in
`tests/fixtures/fall_p1.ndjson` / `fall_p2.ndjson` (oracle, poked seeds).

**Floor check.** After the passes of each main-loop iteration, `$96d0 bsr
$10f16` (player 1) and `$96d4 bsr $c76c` (player 2). Each stores the cell in
`+$10` (column(x) + 8, plus 4 when Y > 14 for player 1, Y <= 58 for player 2),
returns if the state is `$15`, `$16`, `$1d`, `$1e` or `$1f`, and otherwise
tests the walk copy. On 0: state `$1f`, sequence `$2f92` / `$49a6` (six cells
of four), sound priority 5 / 4, and a draw hook in `$6cce` / `$6d4e` chosen by
the row (`$138e4` or `$1334a`; `$14324` or `$1455c`). The four hooks read as
drawing code (projection and blit); the one game byte they touch is the
countdown of `$6cab` / `$6d2b` described below (read in `$138e4`, `$1334a`,
`$14324`, `$1455c`, and the standing hook `$12d30`; their ends not read).

**State 31** (`$10dda` / `$c69a`) sets the faller's lost flag (`$6cac` /
`$6d2c`) and the other player's won flag (`$6d2d` / `$6cad`) on every run,
then plays the sequence. It shares its shape with states 23 and 26: test the
terminator first, copy, advance, never change state; on the terminator
`$10aba` / `$c3b2` adds 3 to `$6cab` / `$6d2b` and 1 to `$6c83`.

**State 26** (`$10c38` / `$c52c`) is the winner's end sequence: the idle path
enters it when the won flag is set (`$f122`, `$abd0`), with `$2dd4` / `$47e8`
(20 cells).

**The control byte `+$0b`** is `$ff` during play. `+3` makes it 2; the render
list includes the player while it is non-zero and the hook counts it down, so
it reads 1 then 0 on the next rows and stays 0. `$10eb2 tst.b $6cab; bpl` then
skips the player for good, which is why each sequence is counted once.

**Retraction.** Part 12 read state 31 as "an immediate round reset" from a
Hatari dump taken 10 frames after entry that showed player 1 back at its
starting state. The fall itself resets nothing: in the recordings the faller
stays in state 31 to the last frame. What the dump showed was most likely the
training match ending on one finished sequence (`$9746`) and being set up
again; that run was not re-examined.

The trace columns do not include `$6cce`, so which hook ran is from the code,
not from a recording.

## Score, and what training turns off (round-rules 3)

`$9938` adds a point to player 1, `$9956` to player 2. The word at
`player+$72` is two decimal digits (tens byte, ones byte); `$9938` also counts
in binary at `$6d14`. Callers, from a scan of the RAM image:

| site | scores | when |
|---|---|---|
| `$11174` / `$c9ac` | the other side | a disc connects with the body, before the shield test |
| `$a382` / `$a0b4` | P2 / P1 | a near / far tile is destroyed |
| `$a2a8` / `$9fb6` | P2 / P1 | a flagged (bonus) tile is claimed |
| `$110d6` | P1 | training only, a racket return with `$6c9e` = 2 |

The owner byte and the four disc ledgers move at a wall (`$a5ea`, `$a62c`)
only when `$6ca0` is not 1: in training the disc turns round and stays its
thrower's (`match_hits.ndjson`).

## Gap jumps and stumbles (falling-and-floor-loss 4)

Measured on the oracle: `tests/fixtures/gap_*.ndjson`
(`tests/fixtures/edges.provenance.md`), both players.

A walk step that reaches a cell which is neither `$6cb0` nor standing
(`$f65c`-`$f6a6`, `$f870`-`$f8ba`; `$b03c`, `$b252` for player 2) leaves the
walk:

* column 1 going left or 4 going right, or a hole in the next cell too: the step
  is taken back and the player enters state 13 (left) or 14 (right) with `$29ee`
  / `$29ba` (8 cells of 4), with no tail on that run;
* otherwise state 21 / 22, running the tail on the entering run. The walk's
  first cell gets 8 cells of 3 (72 units), any other 6 (54).

A step past X 8 or 152 clamps and enters the same stumble (`$f6ee`, `$f902`);
`$aae8` there makes the side wall's impact mark, a picture only, kept in
`GameState::effects` (`disc_core::effects`).

When the stumble's sequence runs out, the direction bit still set (`btst`) and
X not 8 / 152 move the player 2 units over the edge into state 31, with its own
fall sequences `$2fe2` / `$300a` (`$49f6` / `$4a1e`); otherwise idle. The last
stumble cell's `x_delta` (9, back from the edge) is applied by the idle path.

**Retraction.** Part 12 read state 14 as a "Right+Fire windup". It is the
stumble, entered from the walk; fire plays no part.

In a two-player match (`$6da0 = 0`) player 2 reads `$6c59`, not `$6da1`.

## The match picture's colours and backdrop (faithful-arena-rendering group 2)

* **Backdrop by opponent.** `$154dc` indexes the long table at `$67a6` with
  `$6c60` and loads the list's files; the first is the backdrop, at `$156fc`
  (16 colour words, 32000 byte screen). 1-15 cycle `DECOR01`-`04`, 16-18 take
  `DECOR01`, 0 takes `DECOR00` (Hatari, `tests/fixtures/backdrops.ndjson`).
* **Restore buffer.** `$1571c` holds the backdrop **plus** the floor and
  far-wall tiles (`$121d0`).
* **Colour 15.** `$115d4` keeps the picture's colour 15 in `$6c54` (court
  band) and writes `$0200` to `$1571a` (lower band).
* **Fades.** VBL handler `$8250` (in, `$6c4c`) and `$82a8` (out, `$6c4d`):
  every third VBL (`$6c52`) each gun moves one level towards the table at
  `($6c4e)`, or towards 0. Recorded in `tests/fixtures/palette_fade.ndjson`.
  Nothing cycles the palette during play.
* **Retracted (discr-1e1.3.1.9):** that the loader does more to
  `DECOR00.DAT` (14572 bytes differed). Its container asks for the depacker's
  own bit-plane pass (`$344`); both depackers took the preceding literal flag
  for that bit. After a match fills the output the game still reads an empty
  literal run's flag before leaving at `$3b4`
  (`offline-asset-pipeline` design, findings of group 1).


## The states only the opponent reaches (live-opponent-animation 2)

Measured on `tests/fixtures/match_p2*.ndjson` (oracle), except where marked
code-read.

| state | handler | entry | sequences | leaves by |
|---|---|---|---|---|
| 7 | `$ba9c` | a stance with a disc within 10 in depth | `$48aa` `$48cc` `$48f4` `$4916` `$493e` `$4960` (high at disc height >= `$50`) | sequence end -> 0 |
| 8 | `$baa6` | fire+down (`$af98`) | `$4864` | swing; `$86`/`$8a` turn to 9/10; else 17 with `$499c` |
| 9 | `$bbf8` | fire+down+left (`$af58`) | `$4882` | swing; `$82`/`$8a` turn to 8; else 17 with `$4992` (code-read) |
| 10 | `$bd26` | fire+down+right (`$af7c`) | `$4896` | swing; `$82`/`$86` turn to 8; else 17 with `$4988` |
| 19 | `$c1ec` | disc on the right (`$cc98`, hook `$a88a`) | `$463e` | commit -> 16 with `$45c8`; miss -> 17 with `$465a`; end -> 0 |
| 23 | `$c36a` | out of energy (`$ac1c`) | `$4784` | never |
| 26 | `$c52c` | player 1 out, `$6d2d` (`$ac00`) | `$47e8` | never |

Stance turns run one cell through state 20: `$486e` (8->9), `$4878` (8->10),
`$488c` (9->8), `$48a0` (10->8), all code-read. A held stance compares the whole
joystick byte and keeps its pose with the walk's trick: the hold is reloaded and
the cursor never stored.

The shield box is what the stance writes to `$6d44`/`$6d46`/`$6d48`: 8 is
(0, -6, 6), 9 is (-2, -25, -10), 10 is (2, 10, 25). `$c87e` takes a disc with
x in `[X + low - 8, X + high + 4]` that is still approaching, turns it round,
adds the first number to `vel_x`, gives it to player 2 and pushes player 2 one
step back (2 rows, to `$45` at most). The push is code-read.

**Retraction.** "The racket path" was treated as making states 7-10 immune to
the body box. A disc the box does not cover falls to `$c934`, the ordinary
strike (`match_p2.ndjson` frame 474).

Intercept and state 19 poses that do not commit end in state 0 through the
shared tail's end (`$ac78`).

Not seen in the `match_p2*` recordings: states 24, 25, 28, 29, 30; 13, 14, 21
and 22 only by random search. Since then 13, 14, 21, 22, 24, 25, 29 and 30 are
implemented for both players from their own recordings ("Gap jumps and
stumbles", "Movement in depth"); 28 is still unread.

## The screens outside a match (match-hud-and-screens 3)

Recorded on Hatari only (every one of these screens touches the floppy):
`scenarios/screens_*.yaml`, `tests/fixtures/screens_*.ndjson`,
`tests/fixtures/screens.provenance.md`. Pictures were looked at, not committed.
"Code-read" marks what the recordings do not show.

### Which program draws what

* `LAUNCHER.HA` (load `$1000`) plays `LORI.NSQ` and `50.NSQ`, then loads
  `PROGRAM.HA`. (The boot sector's EXO-7 text screen belongs to the crack.)
* `PROGRAM.HA`, resident, draws everything else. Top level: `$8000` init,
  `$8c10` front screens, `$116ac` opponent setup, `$9628` versus screen and
  match, `$11782` what follows (D0 = 0: another match, else `$8c10`).

| screen | routine | files |
|---|---|---|
| credit cards | `$9536`, records `$5f10` (10 bytes) | `DISC.DAT` `$6ae80`, `GENERIC.DAT` `$6bf40` (list `$67fa`) |
| main menu, character grid | `$8f8c`, `$904a`, `$8dd0`, `$91ea` | `DECOR00.DAT`, `OPTIONS.DAT` |
| CONTINUE / RESET | `$90c6` | same |
| mode row, opponent grid | `$916c`, `$8cdc`, `$8d32` | same |
| versus | `$92b6` | same |
| result | `$942c` | same |
| victory | `$95ac` | `VIC.DAT` at `$156fc` (`$154ac`) |

* `DECOR00.DAT` is the backdrop of every front screen: `$154dc` with
  `$6c60 = 0`. At the main menu `$156fc` holds the 32032 bytes hashed for
  opponent 0 in `backdrops.ndjson`, and rows 0-179 of the shown screen equal
  its picture (buttons cover the rest), so that record is the reference for
  the decoder too.
* `OPTIONS.DAT` is loaded at `$6ae80` on each entry (`$680e`): portraits, name
  and rank plates, buttons, pointer, labels. Resident tables `$5f56`-`$628e`
  point into it; each entry is a long address and two words.
* `HEADS.DAT` (256 bytes, loaded once at `$79be`) is the eight player
  characters, 32 bytes each: name (8), points word (`+8`), portrait pointer
  (`+$a`), name-plate pointer (`+$e`). `$15556` writes it back (name at
  `$6a38`) on each entry to the front screens, so points persist on the floppy
  (code-read; the recordings protect the floppy). The 15 opponents are the
  records at `$77de` in the program, same layout; `$6c60 = n` is record
  `15 - n`.

### The flow

```
LORI.NSQ -> 50.NSQ (loops) --Space or fire--> load -> credits (loop)
  --any key or fire--> ONE PLAYER / TWO PLAYERS
ONE:  SELECT YOUR PLAYER -> [CONTINUE / RESET] -> mode row
      mode row --Escape--> credits
      TRAINING      match, match, match ----------------------> mode row
      CHALLENGE     SELECT YOUR OPPONENT -> versus -> match -> result -> mode row
      TOURNAMENT    (versus -> match) x4, stops at a loss ---> result -> mode row
      CHAMPIONSHIP  (versus -> match) x15; loss: result; after the 15th: victory
                    -> mode row
TWO:  SELECT THE FIRST PLAYER -> [C/R] -> SELECT THE SECOND PLAYER -> [C/R]
      -> (versus -> match) until one leads by two -> result -> credits -> menu
```

Versus, result and victory wait for fire (either joystick), with no time limit.

### Opening

* `LORI.NSQ`: 36 frames, 6 VBLs each (the first 10); frames 29-35 are one
  still picture. Space and fire do not shorten it.
* `50.NSQ`: 50 frames, looping until Space or fire on joystick 1, looked at
  once a frame (`$2e38`). A letter or Return does nothing. The loop takes the
  decoder's own time: at 50 Hz 3 to 8 VBLs a frame, but 51 for frame 0 (a
  whole new picture) and 49 for frame 49, which stays up while it is decoded;
  403 VBLs a turn. One frame can differ by a VBL between runs.
* **Retracted**: "3 to 10 VBLs each (about 360 a loop)". Those were counted at
  60 Hz (the US TOS of the recordings; `LAUNCHER.HA` never writes `$ff820a`),
  between the ends of two turns, and title frame 0 was never timed.
  `screens_opening_flips.ndjson` times every screen flip at 50 Hz.
* The logo's colours are the file's own records; the title is shown with
  sixteen words of `LAUNCHER.HA` at `$2f32`, not with `50.NSQ`'s records.
* The last logo frame stays up about 1030 VBLs while `50.NSQ` is read.
* Credits (`PROGRAM.HA`): seven cards, 211 VBLs each including the dissolve,
  looping. Any key, or fire on either joystick, goes to the menu (only while
  a card is held: see "Time" under "The front screens, decoded").
* Music (original-audio 5.1, `tests/fixtures/music.provenance.md`): silent
  logo; after `DISC.ALL` has loaded, `LAUNCHER.HA` `$1766` starts a four-voice
  sample player (Timer A mixer `$25c2`, Timer B sequencer `$1ac0`, song
  `$7de76`) that loops until the title is left (`$195a`). Nothing else has
  music. Under the US EmuTOS of these captures the launcher runs at 60 Hz, so
  the VBL counts in that record are 60 Hz frames (the frame times above were
  taken with 50 Hz set); `PROGRAM.HA` runs at 50 Hz.

### Controls, screen by screen

* **Two buttons / four buttons** (`$91ea`): left and right move an arrow one
  button and stop at the ends; up and down do nothing; fire chooses. The arrow
  starts on the leftmost button. Escape works on the mode row only.
* **Character grid** (`$8dd0`, two rows of four, rank plate above each face):
  left and right step through the eight and wrap; up and down change row and
  stop at the edge; fire chooses; the chosen face blinks. Escape does nothing.
  Player two uses joystick 2 (`$6c59`) and cannot take player one's face.
* **CONTINUE / RESET** appears when the chosen character has points: CONTINUE
  keeps them, RESET writes 0.
* **Mode row** (`$916c`): above TRAINING / CHALLENGE / TOURNAMENT /
  CHAMPIONSHIP stand 16 faces in rank order, the 15 opponents with the player's
  own face inserted where their points put them. It is the same grid as
  SELECT YOUR OPPONENT (two rows of eight, own face skipped, wrapping).
* The keyboard moves nothing in any menu.

### Versus and result screens

* Versus: both faces with rank plates, "VERSUS", and at the bottom the mode.
  Tournament adds 1/8 FINAL, 1/4 FINAL, 1/2 FINAL, FINAL at the top. Two
  players see the label CHALLENGE, and ADVANTAGE under the player who is ahead
  in wins. The two players swap sides (and so places on this screen) after
  every match.
* Result: one face, its rank plate, name, "WINNER", and the mode.
* Victory: `VIC.DAT`, "CONGRATULATIONS! YOU BECOME GREAT GUIDE!".

### What follows a match (`$11782`)

* Time-up with equal scores ends nothing: the match goes on with the clock at
  00:00 and `$6c82` set until the scores differ (or somebody is out). There is
  no drawn result.
* CHALLENGE: result screen, win or lose. TOURNAMENT: the next versus screen
  after each of the first three wins; a result screen after the fourth or after
  a loss. **Four matches**, not the manual's eight; the opponents are drawn at
  random without repeat (`$11744`). CHAMPIONSHIP: opponents 1 to 15 in order,
  no result screen between wins.
* TRAINING: three stages (`$6c60` 16, 17, 18; clock 01:00), each ending in the
  next; no screen of its own.
* Two players: the result screen comes once a player leads by two wins: 2-0,
  or after 1-1 at 3-1.

`$11782` is reached 20 VBLs after `$97ea` (the wipe, `$97ee`-`$980e`; longer
while a sample plays, "The exit" below) with `$6c5d` unchanged: frames 906 and 926 of the idle match, `$6c5d` = `$3e` at
both, `$6ab4` `$1fa9` then `$1fbd` (oracle `--probe`; game-modes design,
findings of group 3). So a draw made there uses the generator the match left
and the exit's frame counter plus 20. `$11744`'s draw cannot hang: it rereads
`$6ab5` each turn and the VBL advances it (code-read; this retracts "never
ends if `$6ab5` is 0").

**Points** (the record's `+8`; ranks below). Measured by time-up: a win in
CHALLENGE over a stronger opponent added 1/8 of the opponent's points
(1024 -> +128, twice); tournament wins added 8, 16, 32, 45 and then a bonus of
1000 (total 1101); winning the championship set 16400 (`$4010`). Measured on
Hatari with poked endings (`results_hatari.ndjson`, discr-1e1.4.1.11; DOUGH,
1024 points): a win by knock-out or fall adds 1/4 of the opponent's points
(0 -> 256), not 1/8; a win over a weaker opponent adds nothing (2000 stays);
a CHALLENGE loss to a weaker opponent takes 1/4 of the player's own points by
time-up (2000 -> 1500) and 1/8 by knock-out or fall (2000 -> 1750); a
tournament or championship loss takes nothing; when both floors go at once the
first side wins. Code-read: the cap is 16383; two-player matches and abandoned
matches give nothing.

**Ranks** (`$11e9a`), with plates seen on the versus screens: 0 NOVICE, 256
APPRENTICE, 512 DISCIPLE, 1024 INITIATED, 2048 VETERAN, 4096 CHAMPION, 8192
MASTER, 16384 GREAT GUIDE.

### Pause and abandon

* P (scancode `$19`) toggles `$6c57`; the loop at `$1208a` holds the last frame
  with nothing drawn over it. Tab, Space, Return and fire do not resume it.
  Only `$19` does in the code, so the manual's Tab and Break are not in this
  image.
* Escape (`$6c56 = 1`, checked once per loop iteration at `$97d0`). One player:
  straight to the mode row, no result screen. Two players: the result screen,
  naming the player ahead in wins, then the credits. **Retracted**: "the first
  player when level". A series abandoned level shows the second player, at 0-0
  and at 1-1 on Hatari (`screens_two_players`; "Modes and progression").


## Player 2's animation is computed, not fed (live-opponent-animation 3)

Player 2's `anim_cursor`, `x_delta` and hit box are no longer restored after a
step or fed by `tracecheck`; they are compared like player 1's. No committed
trace stops earlier for it. Bare replay still stops before `--skip-waived` on
`match_score` (104 against 232, `players[1].world_x` at frame 105) and the
`input_latch_*` traces (29, `players[1].state_index` at frame 30); resyncing
the animation fields gives the same stops, so these are player 2 movement gaps.
Gates that rose: `handover` 21 -> 222, `bonus` 22 -> 150,
`bonus_code1` (not in `core-check`) 17 -> 46 after the merge. None fell.

**Retraction.** "Player 2 stays fed" (Part 12) no longer holds. So does the
report that `handover` unfed stops at frame 15 (state 15 where the original
enters 17): that was the replay's seed, not the simulation. `handover` frame 0
is mid-throw (cursor `$45ea`), and the harness gave player 2 cell 0 with no
hold. A replay must take both players' cell from the recorded cursor and the
hold from the leading frames that share it.


## Movement in depth: what stops it (falling-and-floor-loss group 5)

`$fbb2`-`$100fc` (player 1, states 5 and 6) and `$b594`-`$ba98` (player 2),
read whole and recorded in `tests/fixtures/drop_*.ndjson` (oracle only).

* One row a pass. Past the limit (25 / 2, 69 / 50): clamp, state 24 (up) or 25
  (down), with the tail run on the new sequence.
* The stick sideways adds one X unit; past 8 / 152 the sideways stumble (14,
  13), the row step kept.
* A hole in a new cell, straight ahead: the row step is undone, state 24 / 25.
  Diagonal: if the cell the handler tests is sound, state 29 / 30, a jump of 18
  passes with `$6cd4` = 2 or -2; if not, 24 / 25 when only the row changed,
  else the X step is undone and the player stumbles.
* 24 and 25 (`$10ac4`, `$10b7a`, `$c3bc`, `$c478`) fall when the direction is
  still held at the end of the sequence, except player 1 on row 2 and player 2
  on row 69.
* **ST bugs.** Player 2 up-left from the far row tests `cell + 3`, which past
  the bank's end is player 1's hp records 1 to 3, where `cell - 5` was meant;
  player 2 moving down tests its own hp records. Player 1 up-right from cell 12
  or the far row stumbles sideways without the row-only test.

**Retractions.** The `$aae8` call in states 5 and 6 is the side wall's impact
effect, not an aerial attack. States 24, 25, 29 and 30 are now recorded.

## Sounds from the simulation (original-audio group 4)

Oracle only (`tests/fixtures/sound_events.provenance.md`).

* `$9baa` and `$9c1c` are inside `$9b3e`, the mid-court barrier. **Retracted**:
  they are not "bonus mark hit". A claim of the marked tile has no start site
  of its own and goes on to `$a3ba` / `$a0c0`, the tile's IMPACT.
* **A knock upward can end in a fall.** `$10592 cmpi.w #$19,$6ca6; bge $105a4`
  and `$be90 cmpi.w #$32,$6d26; ble $bea0`: from that row the next new cell of
  state 12 moves the player one row further and enters state 31 (`$2f92` for
  player one, `$49ce` for the opponent). The note that the far arm's work was
  "not decoded" is superseded.
* The launch sample starts before the search for a free disc slot.

## The status display of a match (match-hud-and-screens 1, 2)

Measured on the oracle (`tests/fixtures/hud_frames.ndjson`,
`scripts/capture_hud.py`); drawn by `disc-app/src/status.rs`.

All of it is bit plane 2 of lines 0-39, where colours 4-7 and 12-15 are all
`$752`. Offsets are into the screen; glyphs are 8x8 at `$c00` (digits, then
letters from index 10).

| routine | draws | at (x, y) | data |
|---|---|---|---|
| `$123be` (round start) | `TIME`, `:`, meter frames | (0,2), 320x16 | `$fe6` |
| `$9a1a` (round start) | names, glyphs shifted right by 1 | (0,2), (248,2) | 8 bytes at `($6d18)`, `($6d96)` |
| `$9970` | scores | (56,2), (304,2) | `$6d12`, `$6d92` |
| `$99b8` | meters, 72x3 | (0,13), (248,13) | energy 0-15, table `$1533c` |
| `$998c` | clock | (136,11), (168,11) | `$6c7c`-`$6c7f` |
| `$99d4` | disc icons, 16x11 | rightwards from (0,20), leftwards from (304,20) | `$6d0c`, `$6d8c`; icon `$ed0` |
| `$9a36` | bonus caption, 40x16 | (72,2), (208,2) | `$6d1c`, `$6d9a`; table `$151c0` |

* The disc icons count the discs a player has (`$6d0c`), held or in flight
  (`$6d0a` is not read).
* Bonus captions by code: POWER DISC, SPEED DISC, SPECIAL DISC, SHIELD, MASTER
  DISC.
* Names are in 32-byte records: characters from `$79be`, the roster from `$77de`
  (opponent 15 first), the training opponent `LORI` at `$67f2` (`$116ca`).
* Retracted (match-hud-and-screens design, first table): right meter at x 240,
  player 1's bonus at x 64. They are at 248 and 72.

## Player 1's throws, catches and shields (player-one-offense 2-6)

Oracle only; not compared with Hatari. Fixtures `p1_throw`, `p1_run`,
`p1_catch`, `shield_stance`, `shield_deflect` (the two shield ones from poked
seeds); tests `crates/disc-core/tests/{p1_throw,shield}.rs`. Details:
`openspec/changes/archive/2026-12-27-player-one-offense/design.md`.

**Standing throw** (states 15 / 16, `$f34e` / `$f3b2`). Steps 4 units, releases
on the fifth cell (16 frames after entry) and reads the stick at the release,
not at the press. The disc starts one row beyond the thrower (player 2's one
row nearer), kind +1, damage 1, `vel_x` 1 with the stick sideways, `vel_y` -5
with up. The single sideways step belongs to kind +1 for player 1 and -1 for
player 2. With no direction the last throw's side picks the probe. Releases:
state 15 at cursor `$2bee` (x - 9), 16 at `$2bc6` (x + 3). `$a894` takes a free
slot, owner `$ff`, `$6d0a` + 1.

**Running throw** (states 3 / 4, `$2d16` / `$2cdc`): fire in a walk with room
38 units ahead. One unit of slide a pass, a lunge of 10 on the fifth cell that
also ends the slide, release on the eighth cell (cursor `$2d40`, x - 11;
`$2d06`, x + 4) with the stick as it then is; `vel_x` 2 each way, `vel_y` -5
with up. With no room it is a standing throw: 15 after a left walk, 16 after a
right one. `$f306` is also reached from states 5 and 6 (code-read).

**Catches** (`$1100c`-`$1102c`), own disc only: state 18 `[x - 26, x]`, 19
`[x, x + 26]`, 27 `[x - 16, x + 16]`; the slot retires and the count drops on
the same row. A miss in 18 or 19 loads `$2c1a` or `$2c46` and state 17. A disc
on the right selects state 19 (hook `$a7cc`, `$2c2a`, `$1145c`; player 2:
`$cc98`, `$a88a`, `$463e`). An own disc that hits player 1 knocks them down and
takes no energy (`$1116e`). (A group 2 note that a returning disc takes
player 1's energy in `disc-core` was retracted: it never did; the catch was
what was missing.)

**Shield stances** (states 8 / 9 / 10, `$f4d4`; fire + down). Both players run
the same machine with the same frame blocks. Player 1's side stances and turns
to them need floor 13 units to that side and X inside (28, 132); player 2's
need nothing. A held stance compares the whole joystick byte; any other value,
fire alone included, drops it through state 17. A disc passing outside the box
starts a swing within 10 in depth, high from disc height 80. **ST bug**, kept:
the box words `+$24`..`+$28` are written by the stance's handler, which runs
after the disc loop, so the first pass in a stance tests the previous box (or
zeroes): `Player::shield_box`.

**Deflection** (`$11030`-`$110a8`; player 2 `$c87e`). Box
`[X + low - 8, X + high + 4]`, no height test; up, left and right add 0, -2, +2
to `vel_x`. A disc outside it strikes the body as usual. Own discs turn too;
only the other player's changes owner and moves the four ledgers. The defender
goes back 2 rows, stopping at row 2 (player 1) or `$45`. In training player 1
does not take the disc (`$110b0`), and in the third stage (`$6c9e` = 2) the
return scores player 1 a point (`$110ce`-`$110d6`). `disc::reflect` was not
this mechanism and is gone.

## The opponents' hit boxes are copied from player 1's (live-opponent-animation)

`$cd54` and `$ce3c` are two copies of one loop inside `$ccba`, player 2's match
setup (`$9672`, once per match). Opponents 1-15 reach `$cd54`; 16-18 branch at
`$ccd2` to `$ce3c`. Each copies `+$0C..+$13` (the hit box) of 219 frame blocks,
`$161e`.. over `$3032`.. (step `$16`; player 2's block is player 1's plus
`$1a14`).

Measured (oracle, `--call 0xccba` on `match_challenge.seed` with those bytes
zeroed, `$6c60` 15-18): every block comes back with player 1's box. No write in
the 1388 frames of `match_p2.script`. `disc-core` assumes the copy happened, as
the original does for every opponent: all 253 cells of its 46 player 2
sequences carry the box in the seed's RAM. The boxes in
`disc_assets::resident_image()` are the file's, so a consumer of boxes from it
must apply the copy (`offline-asset-pipeline` design, findings of group 2).

## Clock, pause, abandon and the end (round-rules 3 and 4)

Oracle only; `match_timeup_{p1,p2,tie,training}.ndjson`, `match_keys.ndjson`,
`match_hits.ndjson` (`crates/disc-core/src/round.rs`).

* **Order in a frame.** The clock runs in the VBL handler. The pause and the end
  test (`$9732`-`$97e2`) close a loop iteration, after a VBL wait, so they see
  that frame's clock and precede the next iteration's passes. `disc-core` runs
  them at the head of an iteration, and on the first frame after a pass that
  earned an exit (an exit starts no iteration).
* **Pause** holds the loop at the end of an iteration: the VBL handler of the
  frame the key is seen in still counts, and after release the clock counts
  from the next frame.
* **Time-up frame.** `$81f8` skips `$8230` on the frame time-up is reported, so
  timed powers lose one frame there.
* **Winner.** `$949a` names player 1 if `$6cad` is set, else player 2 (both
  flagged: player 1).
* **Retired disc slots** count down once per loop iteration (see `$012582`
  above).
* **Energy exactly 0** does not mark a fighter down (`$111c4 bpl`). A down
  fighter enters state 23 from the idle handler (`$f11c` / `$f1a0`), which sets
  the other's won flag.
* **A racket return** scores for player 1 in training's third stage
  (`$110d6`).
* **Not modelled:** the 20-VBL wipe before `$6c4a` clears, escape's clear of
  the mode byte. (The time-up cue, listed here by round-rules 4, is reported
  since original-audio 4.)

## Bonus roll and the mid-court barrier (bonus-system 1, 6)

**Retraction.** Part 12 read `$9d34 blt.w $9ab6` as "D0<4 (4/128) -> no bonus":
`$9ab6` spawns the barrier. Of 128 values 4 give the barrier, 4 fast throw, 2
double damage, 2 shield, 2 long reach, 1 tile breaker and 113 nothing.

* **Roll.** `$6c5d += $6ab5; & $7f`; a tile or barrier adds `$6ab5` again, and
  that byte `& 7` is the cell, or `& $70` the barrier's x. The countdown `$6e3c`
  reloads to 20 and runs only while neither object is out or being removed.
* **Lifetime**, in gate calls with the rolling one as call 1: life `$6e38`
  reaches 0 at call 251, the marks clear at 252, `$6e16` / `$6e17` become 2 at
  259; two removal draws take them to 0. No early re-mint: every later roll came
  after the previous one was withdrawn (`$9cdc`), 24 runs of 6000 frames. The
  107-frame gap of `reports/part12-z8m.md` is unexplained (its trace was not
  kept).
* **Barrier** (`$9ab6`-`$9ae8`): `$6e17` = `$ff`, x `$6e36`, life 250 gate
  calls, appearing dither `$6e20` = `$ee6`, pictures `$6e18` = `$4f94`.
* **Deflection** (`$9b3e`, after each disc's hit tests, `$a65a`): a disc
  crossing depth 40 at height 70 or more, from 8 left to 16 right of x, ends one
  deeper than it came, at depth speed 1 back the way it came; `$6e38` = 0. It
  still turns discs while it retracts. It also starts a sound (`$6c5b`,
  priority 1; sites `$9baa` / `$9c1c`, once read as "bonus mark hit").
* **Drawing** (`$12438`): 8 pictures of 32 x 38 (4 planes and a mask) from
  `BONUS01.DAT`, listed at `$4f94`, projected at depth 40. The bonus **icon** is
  not in that file; it is in `DALLES01.DAT` (`docs/loriciel-formats.md`).

Evidence: `bonus_probes.ndjson` (`barrier_test`, `lifetime`),
`barrier_window.ndjson`, `barrier_match.ndjson` (oracle);
`bonus_hatari.ndjson` (Hatari). `disc_core::Bonus::deflect`.

## Claiming a tile, and what the powers do (bonus-system 2-5)

Oracle only unless said; `bonus_probes.ndjson`, `double_damage.ndjson`,
`power_{breaker,shield,reach}.ndjson` (`disc_core::{bonus, powers}`).

* (uses, frames) per code 1..5 (`$9aa2`): (5,0), (0,500), (3,0), (0,1000),
  (0,1000). Held code / uses / frames: player 2 `$6d9a` / `e` / `c`, player 1
  `$6d1c` / `$6d20` / `$6d1e` (`$a2b0`, `$9fc6`). The frame countdown runs in
  the VBL only while `$6c80` (`$8230`-`$824c`).
* Only the struck wall's mark clears at once; the other goes on the next gate
  call. **ST bugs**, kept: a claim before the object has appeared leaves the
  other wall's mark, and claiming it later gives code 0; two claims of one
  object in one pass would give the second code 0 (probed, not seen in play).
* Uses are spent by a damaged destructible tile and by every body strike,
  shielded ones included. A shield is a damage of 0: point, knock and the
  thrower's use are as without one. Code 3 damages an indestructible tile
  (hp 7). Fast throw replaces the thrower's depth speed in the release both
  players share, so the sideways step doubles (`$c0e8`).
* Power damage, breaker, shield, reach and speed sites: `$9f90`-`$a05a`,
  `$a282`-`$a344`, `$c9b4`, `$11178`, `$cb56`, `$11316`, `$c094`.
* Tile breaker, shield and long reach are recorded in play, held by player 2,
  and confirmed on Hatari (`powers.provenance.md`, `powers_hatari.provenance.md`).
  Player 1 holding one of them is covered by probes only.

## Drawing floors, walls, players and discs (faithful-arena-rendering 3-5)

Oracle only (`tile_frames`, `tile_restore`, `players`, `effect_frames`; poked
seeds except the `ref_*` frames). Only the oracle's screen memory has been
compared with Hatari (`frames.provenance.md`). Code: `disc-app/src/{tiles,
project,players,discs,effects,compose}.rs`.

**Tiles.** `$121d0` draws the far wall (32x16, opaque) and both floors (colour
0 transparent) into the restore buffer at a round's start; at that time
`$121fe` draws a tile with bit 7 set as 7. Effects then draw on the screen:
`$a1d4` (wall breaking `$76de`, far floor dissolve `$775e`), `$a0f2` (hit flash
`$769e`), `$a4bc` (near floor dissolve `$779e`). Wall picture by hit points:
1 circle, 2 equals, 3 triangle, 4 square, 5 pentagon, 6 hexagon, 7 lemniscate.
A surviving hit flashes for 4 iterations; a destroyed wall tile runs 5 pictures
of 8 iterations (40), while its floor tile dissolves through 48 masks, one an
iteration. (Retracted: "both disappear together", and the app's earlier shape
heuristic.) The near wall has no tiles.

**Projection** (`$a668`-`$a6ae`, repeated in each draw hook). `$7abe` and
`$7b5e` are empty on disk and filled at start with 80 and 40 times the depth
(`$11592`). Screen y is signed by the leftover high byte for heights below 60.
A player's height is always 99 (`$11482`, `$ccbe`).

**Players.** Frame block `+$14` is the width, not mirroring, and the two hooks
read it differently: player 1 (`$12da6`): 0 = 32px, positive 48px, negative
16px; player 2 (`$140e4`): 0 = 16px, else 32px. (Retracted: width tied to
`+$15`.) Each hook draws a shadow first (`$13f34`, `$14868`): colour bits 0 and
1 ORed in where the floor mask `$6ae80` is set. A data bit under the mask is
ORed into the background; two frames of player 2 have such bits (`$5984e`,
`$595ba`): **ST bug**, kept. Player 1's picture stays in `$6ce4` while a new
sequence has copied none. The silhouette and the sinking faller are in
"Struck and falling players" below.

**Order after the simulation:** marks with a layer (`$ab42`), bonus icon
(`$9c36`), then discs, players and barrier by depth (`$9d9c`: farthest first;
at one depth barrier, player 2, player 1, discs 7..0), marks at layer 0
(`$ab64`), near-wall flashes (`$a484`).

**Discs and marks.** A disc is drawn as older trail, newer trail, shadow, disc.
Both trails take the size of the disc's last depth (`disc+$1a`); a serve leaves
`+$1a`, so its first frame has the slot's previous size (**ST bug**, kept). A
wall mark is drawn 15 iterations (5 pictures, 3 each) and holds its slot 17; it
is made by a disc (side, far, near wall) and by a player pushed into a side
wall. A far hit that claims a bonus tile marks layer 0 (**ST bug**, kept). A
near wall with a tile flashes instead: 80x40, 4 iterations, slot free after 6.
The barrier's picture steps once per draw (`$6e18`). All of this is in
`GameState::effects` (`disc_core::effects`), which nothing in the simulation
reads; it matches the original iteration by iteration over four runs
(`effect_runs.ndjson`). A mark ends at its first picture that is off the screen
(`$12c00`, `$12ac8`); the core has no screen and keeps the slot
(discr-1e1.3.2.13). Not drawn: a mark or disc whose projected line is off
screen.

## Modes and progression (game-modes-and-progression 1, 2, 3, 6)

`modes.ndjson`, `modes_training.ndjson`, `series.ndjson` (oracle);
`disc_core::career`. Menus: `screens_*.ndjson` (Hatari).

* Tournament is four matches, drawn without repeats; championship opponents
  1..15 until a loss; training runs 16, 17, 18 whatever the results. Strength
  follows `$11542` for both sides; arenas repeat every four opponents.
* `$6d14` is player one's points of the match: `$9938` is `addq.w #1,$6d14`
  before the two-digit score; setup clears it (`$1150e`); `$11782` adds it to
  the rating after each training stage.
* A loss costs rating **only in challenge**. Tournament and championship leave
  at `$11846` / `$118e0` when `$6cad` is clear, so their penalty branches
  (`$11886`, `$11920`) are unreachable.
* Champion is rating `$4010` (16400), above the range: matches skip it and the
  tournament bonus does not apply. Training caps at `$3fff` and so takes the
  title away (**ST bug**).
* Two players: a random opponent is drawn (`$11716`; `$6c96` set by the menus,
  `$90a6`) for arena and clock. Player 2's strength is the second character's
  record at `$6d96`, speed negated (measured); that `$9022` puts the record
  there is code-read. This retracts "two players use opponent 1": that probe ran
  mode 0 with `$6c96` clear.
* The series goes on until one side leads by two wins; the sides are exchanged
  after every match (`$6c97`). Afterwards the records are back in starting order
  and the result shows `$6d18`'s character only if they have more wins
  (`$11a24`, `$9496`): a series abandoned level shows the second player (**ST
  bug**). The winner shown was then compared with Hatari over six series,
  abandoned level ones included (`screens_two_players`, discr-1e1.5.1.15).
* Menu rules (`$8c10`-`$92b4`): ESC leaves the game type menu only; the player
  stands before the first opponent not rated above them (`$8d60`).

## Training (game-modes-and-progression 5)

`training_stage{1,2,3}.ndjson` (oracle, whole stages, replayed),
`training_hatari.ndjson` (Hatari).

* Both sides get code 4 with 5000 at setup (`$9a52`): hits score, no energy is
  lost; a fall still ends a stage.
* The stage is the opponent number less 16 (`$6c9e`, `$6c60`).
* **Marks** (`$9c52`, `$9d8a`): a mark has no countdown (`$9d0c`); training goes
  to `$9d8a` whenever nothing is showing and writes code 10. Stage index 0 only
  draws a position (one of the eight cells, flagged on both walls);
  other stages place nothing and draw no random number. With no input a new mark
  follows every 260 frames.
* A claimed mark gives no code. Player 2 claiming one (no stage lets them) would
  read a "power" from past the code table (**ST bug**).
* **Racket point** (`$110d6`): third stage, a racket return of the opponent's
  disc scores player one.
* Training's time-up: player 1 wins whatever the scores. A third-stage session
  with other input replays in full only since the back-edge fall (`$105a4`,
  "Sounds from the simulation") was added (`training_traces.provenance.md`;
  that session is not committed).
* The mark is drawn with the bonus icon (`effect_frames.ndjson`, the
  `target_*` frames; discr-1e1.3.2.11).

## Struck and falling players; two-player colours (faithful-arena-rendering 5)

Oracle only, from poked states (`body_runs`, `body_frames`,
`exchanged_frames`), except the two-player palette, which also matches Hatari
(`screens_two_palette.ndjson`).

* Which routine draws a player is the long at `$6cce` / `$6d4e`, with a counter
  at `$6cd2` / `$6d52`. A player struck in states 1-4 or `$15` / `$16` gets
  `$130da` / `$141f6` with a counter of 4: five draws of the shadow and the
  picture's mask in colour 4.
* A faller has no shadow and drops 2 lines a draw. `$1334a` / `$14324` hide it
  behind the floor; `$138e4` / `$1455c` draw over it. Player 2's counter stops
  once its picture is 26 lines under the projected point. **ST bug**, kept:
  player 1's sinking draws add to player 2's counter too.
* **Retracted:** "dissolving". The routines `$139ac` and `$1462a`, which read
  the dissolve table `$ee6`, are installed by no instruction.
* Two players: player 2's discs and trails are painted by other routines
  (`$6c97`), and `$115d4` with `$6c96` set copies the table at `$11644`
  (`$11664` when exchanged) over `$156fc`; colour 15 of the table becomes
  `$6c54` and `$1571a` gets `$200`.

Code: `disc_core::effects` (hook and counter), `disc-app/src/{effects,
backdrop,discs}.rs`.

## Set-up's own frame, and what set-up leaves (discr-1e1.5.1.13)

* The first loop iteration (`$969e`-`$96cc`) runs straight after set-up, with no
  VBL handler in between: that pass counts neither `$6ab4` nor the clock and
  shields (`GameState::new_match`; `match_entrance.ndjson`). Idle training
  stages then last as long as on Hatari (`training_hatari.ndjson`).
* A whole challenge match set up by `new_match` keeps the original's `$6c5d` to
  `$11782` when the recorded joystick and timing are replayed
  (`match_whole.ndjson`, oracle only).
* That first iteration lasts two video frames in every recorded set-up, so the
  second frame starts none and the next iteration runs two passes
  (`GameState::in_first_iteration`, set by `new_match`; `tick()` heeds it,
  declared timing says for itself).
* What set-up does not write stays from the match before, and the recreation
  carries it (`disc_core::match_setup::Carried`, discr-1e1.5.1.16; oracle
  only): each side's last side `$6ca8` / `$6d28`; the last mark's position
  `$6e36`; each disc record but its Y, live byte and owner (`$aa50`); each
  player's grid cell `$6cb0` / `$6d30`, which `$96d0` writes only after the
  first passes, so the opponent's first decision reads the old one; and three
  marks the renderer leaves that the opponent reads at disc x = 9 (`$7718`
  set, the third slot of `$770e` used, the fourth of `$769e` used). Before a
  program's first match both cells are 0 (Hatari, first set-up after a boot),
  which no position gives: the recreation starts them there
  (`match_whole_st_first`; with the start position's cell the generator is
  wrong from the first pass).
* The floor collapse steps before the passes, not after the players (retraction
  under "The tile collapse runs in the render pass").

## Opening music (original-audio 5.1)

Hatari only; nothing was listened to (`tests/fixtures/music.provenance.md`).
`LAUNCHER.HA` plays four sampled voices mixed in software from `DISC.ALL`
(Timer A sample output, Timer B `$1ac0` sequencer), from about 2 s before the
title until fire or Space; `PROGRAM.HA` has no player. Addresses and data layout:
`openspec/changes/archive/2026-12-27-original-audio/design.md`, findings of group 5 and of task
5.2. The player is ported (`disc-app`'s `audio/music.rs`): its volume register
writes equal a Hatari recording of a whole pass, with only the moment of each
write taken from the recording (commit `fcfb1b6`). The front end applies a
sequencer tick at once, where the original spreads it over the mixer's
interrupts. Nobody has compared the ported music with the original by ear
(discr-1e1.6.1.11).

## The front screens, decoded (match-hud-and-screens 5)

`PROGRAM.HA` `$8c10`-`$95aa` with the blitters at `$11a40`-`$11d52`. The
pictures and places below, drawn over `DECOR00.DAT`, give the recorded screen
memory of every `screens_*` record of a menu, a grid, a versus screen or a
credit card (`crates/disc-app/src/front`, its tests).

### Pictures

A record points at 16 pixel groups of four plane words, rows of groups with no
header: `u32` address, `u16` groups a row less 1, `u16` rows less 1.

| what | records | drawn by |
|---|---|---|
| rank plates, 64x12 | `$5f56`-`$5f9c`, ten bytes, the last word a mask | `$11b46` |
| VERSUS, 48x12 | `$5fa6` | `$11a40`: colour 0 is clear |
| buttons and titles, 13 lines | `$5fb0`-`$605a`, ten bytes | `$11b46` |
| pointer, 16x13, 4 frames | `$6064`-`$607c`; order at `$9292` (8 entries, 5 VBLs each) | `$11bce`: a fifth word a group, 1 = keep |
| portraits, 32x37 | 23 of twelve bytes from `$6084`: with a second address, the lit picture | `$11ac6`: opaque |
| name plates, 32x10 | 23 of ten bytes from `$6198` | `$11b46` |
| portrait frame 48x39, name frames 48x12 | `$627e`; `$6286` opponent, `$628e` character | `$11a40` |

`$11b46` writes every pixel, except that in the last group the pixels outside
the record's mask word are ORed on what is there. The "lit" picture is one plane
of 2 x 37 words: its pixels become colour 11 on an opponent (`$11c58`) and 3 on
a character (`$11cb8`).

**Who has which.** `$9810` fills 23 player records from `$77de`: name from
`$9852`, portrait `$6084 + 12 i`, name plate `$6198 + 10 i`, and for the first
15 the points at `$990a`. So `i` 0-14 are the opponents, the strongest first,
and 15-22 the characters; `HEADS.DAT` is then loaded over the last eight.
The rank plate is the first of the thresholds at `$11e9a` (16384, 8192, ..,
256, 0) the points reach.

### Places (x, y)

| screen | contents |
|---|---|
| main menu `$904a` | buttons (84,180), (162,180); pointer at x 145 or 223, y 185 |
| character grid `$8f10` | portraits at x 54 + 59 c, y 19 or 90; name 41 lower; rank plate 10 left and 14 higher; title (84,180) |
| CONTINUE / RESET `$90c6` | portrait (144,41), name (144,82), rank (134,27); buttons as the main menu, CONTINUE left |
| ranked list `$8d32` | portraits at x 6 + 39 c, y 5 or 63, name 41 lower |
| game types `$916c` | buttons at x 6, 84, 162, 240; pointer at 67, 145, 223, 301 |
| opponents `$8cdc` | the list; title (84,180) |
| versus `$92b6` | portraits (100,41), (186,41), names 82, ranks 10 left at 27; VERSUS (138,56); ADVANTAGE (90 or 176,100); round label `$941c` (124,7); mode (124,180) |

The versus screen names a two player match CHALLENGE and marks the side whose
player has more wins (`$6c9a - $6c98` positive: the left).

### Time

* Every screen is drawn under a black palette and faded in by the handler's
  `$6c4c`; a choice waits for the fade in to end, sets `$6c4d` and waits for
  black (`palette_fade.ndjson` has the routine). The loops read the controls
  during a fade in, not during a fade out.
* A fade is eight steps of one level, three VBLs apart, the first two VBLs
  after the flag is first seen, and the flag clears three after the last. In
  between the screen stays black while the next one is drawn: 9 VBLs to a
  character grid, 3 to CONTINUE / RESET, 14 to the game types, 13 to the
  opponents; where files are loaded (credits, player count, versus, the match,
  after a result) 96 to 276 VBLs on Hatari's floppy (`front_fades.ndjson`).
* The grids blink: lit at first, changed every 4 VBLs (`$8de4`); a move lights
  the new face at once without restarting the count.
* Credit cards (`$9536`): the logo (`DISC.DAT`, 8 groups x 67 rows at (96,23),
  colour 0 clear) fades in, then each card dissolves in over 8 VBLs, holds, and
  is taken off 209 VBLs after its first step; 211 VBLs a card
  (`screens_dissolve.ndjson`). Step `k` ANDs each row of the card with word
  `row mod 16` of the k-th sixteen words at `$ee6` and ORs colour 1 into the
  buffer not shown, so the screen shows the steps `k`, `k-2`, .. together. A
  key or fire is looked for only while a card is held: 200 times, VBLs 9 to
  208 from the card's first step, as levels (`$6c56`, the joystick bytes), so
  a tap that ends during the dissolve is missed (`credits_sampling.ndjson`).
  The test does not clear the fire bit, so a fire still down when the menu
  after the credits reads it chooses ONE PLAYER; fire held from the title is
  seen at the first look, a key held from the title is not
  (`credits_held.ndjson`).
* The match is set up after the versus screen is left, so the time spent there
  seeds it (`$968a`).

## A match's end and the dissolves (match-hud-and-screens 6)

Hatari (`screens_transitions.ndjson`, `screens_pause_escape.ndjson`) unless
said otherwise. Code: `disc-app/src/{transition,front}.rs`.

### The opening dissolve (`$9e92` -> `$121d0` -> `$12126`)

The court is composed in the restore buffer `$1571c`, both screens are cleared,
the fade in is started, and eight steps follow, 4 VBLs each. Step `k` ORs the
court masked by the sixteen words at `$ee6 + 32k` into the buffer not shown, so
the screen holds steps `k`, `k-2`, ..; it is complete from step 4. Colours: the
handler's fade from black, every line alike (the split starts with `$6c4a`,
`$9658`): the first colour step 3 VBLs after the flag, the first dissolve step
swapped in 3 or 4 after it (`dissolve_hatari.ndjson`). The match is seeded from `$6ab5` 2 VBLs after the last step
(`$968a`), so the dissolve is part of what seeds it: 31 VBLs from its start.
**Retracted**: that a match opens with a plain fade.

The mask's row is not `row mod 16` (`$120c0`, `$12164`): rows 0-14 take words
0-14, row 15 word 0, rows 16-30 words 1-15, row 31 word 0, and so on. The
credit cards' dissolve (`$11fa0`) is another routine and does take `row mod 16`.

### The exit (`$97ea`)

The wipe `$12092` draws the restore buffer alone, with the mask's pixels
**cleared**, so players, discs and the display go at once and the court thins
out to black: step 0 is on screen 3 VBLs after the exit, then one every 2, and
the colours are cleared at 20 (`$9802`), where `$11782` runs.

The length depends on the sample player (`wipe_hatari.ndjson`): a step's
drawing fits two frames with little to spare, so while a sample plays it takes
three, and the first step comes a VBL later. Steps are swapped in at 3, 5, ..,
17 with no sample and 4, 7, .., 25 with one all through; the colours go 3 VBLs
after the last step, at 20 to 28. Time up, knock-out and fall as poked give 20
(no sample left); Escape during a sound gives more. Other interrupts in the
wipe can add a frame too: once, a step with no sample took 3 (Escape's own
key going up, probably).

**What a set-up is entered with** (`setup_state_hatari.ndjson`, bd
discr-1e1.1.2.26). The exit leaves nothing of the match behind it that the next
set-up sees: `$6c80` and `$6c4a` cleared (`$97ea`, `$97f4`), the sixteen colours
cleared (`$9802`), no sample playing (Timer A stopped, `$6c5b`/`$6c5c` clear:
the handler's last bytes, `$83fe`), and `$10abe` then `$116ea` point `$6d96` at
the next opponent's record (`$77de + 32 x (15 - opponent)`). A recording made
from set-up resumes a seed frozen mid-round, so the recipe writes the same
(`scripts/match_probes.py`, `from_setup`; `--palette-black`). Under
`--timing legacy` it does not, to keep those files' bytes: they carry `$6c4a`
into the match, the fade never ends and their wipe takes 26-27 VBLs.
**Retracted**: that the `*_st` recordings made from set-up do the same. Fixed
so, the oracle reaches `$969e` 6,079,964 cycles after the set-up's VBL
(Hatari: 5.98 to 6.14 million; before: 6,567,032) and its wipe takes 20 VBLs,
or 28 with a sample all through, stepping as Hatari's does. A joystick report
arriving during the wipe can add 1 or 2; the recipe holds the stick still from
the exit, which changes only the rows after the loop is left.
**Retracted** too: that the oracle overcounts a step (from one seed it draws a
step in 319,972 cycles, Hatari in 319,996). Then:

* the winner's screen `$942c`: portrait (144,41), name (144,82), rank
  (134,27), `WINNER` (record `$605a`) at (134,96), the mode's label at
  (124,180). It names `$6d18` if `$6cad`, else `$6d96`; a loss shows the
  opponent. Fire on either joystick leaves it (`$9514`);
* the victory picture `$95ac`: `VIC.DAT`, a `.DAT` picture like `DECOR00.DAT`;
* or the next match's versus screen, or nothing (training; a one player match
  abandoned).

A knock-out win and a tournament loss (`results_hatari.ndjson`) lead to the
winner's screen as the time-up endings do.

**A fire held through these screens** (`result_fire.ndjson`, Hatari; bd
discr-1e1.4.1.27). `$93fa`, `$9514` and `$9606` test the fire bit and leave
it. A fire held from the match leaves the winner's screen or the versus screen
as soon as it has faded in. After a one player game the game types (`$916c`,
joystick 1 alone) take a fire still down at their first look: TRAINING begins
with no new press. A
direction held with it is taken first. Abandoned matches and the end of
training, which show no screen, do the same.

**The black after a result screen** (`result_pause.ndjson`, Hatari with the
floppy at its own speed; bd discr-1e1.4.1.25). From the screen black to the
next one's fade in, over three boots a case: winner's screen to game types 175
to 184 VBLs (median 178, 12 boots), victory picture to game types 299 to 305
(300), two player winner to the credits' logo 273 to 282 (276; their first
look 306 to 315). The game types are read from the VBL their fade in starts.
The handler stores reports all through: a fire let go in the black is gone, one
pressed in it is taken. **Retracted**: the 100 to 110 VBLs first noted from
`result_fire.ndjson`, whose boots had Hatari's fast floppy on.

Where no screen is shown the original is black too (293 VBLs after Escape, 294
after training, 245 before a championship's versus screen, 241 between two
player matches, medians of three), and before a result screen (about 242,
winner; 154, victory). The recreation reproduces only the black after a result
screen (the owner's decision).

The versus screen reached from the menus leaves the bit set too: held, the
match reads it from its first iteration on (`versus_fire.ndjson`, Hatari, one
and two players; bd discr-1e1.4.1.29).

### Escape while paused

Ignored: the loop `$1208a` holds, and after P the match goes on; the key is not
remembered. (This settles the code-read note of "Pause and abandon".)

### The last frames of a match

A player whose end sequence is over (`$6cab` = 0) is not drawn; the composed
frames equal the original's up to the exit (`end_frames.ndjson`, oracle).

## `$da0e` under ST timing: the VBL ends the loop (bd discr-1e1.1.1.16)

With the low nibble of `$6c5d` in C..F and `$6ab5` a multiple of 16, the
redraw loop `$da0e`-`$da32` never leaves by itself. It costs 80 cycles a draw
(probe `cyc` at `$da12`) until the VBL handler's `addq.w #1,$6ab4` (`$8198`)
changes the stride; the nibble then counts up to 0 and the stick is 0. It
happens in play (`training_stage3_st` row 489, 1,749 draws; `match_spin_st`
row 473, 1,660). The draws before the VBL are CPU time, so the generator's high
nibble is not a function of game state: a replay declares the count
(`<trace>.vbl.json`), and a game with no recording lets the VBL fall after 256
draws, a chosen value (discr-1e1.1.1.17). The simulation computes the rest (the
stick, the stride, the lost frame), and no generator value is taken from a
recording.
