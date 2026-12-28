# The draw list

The list of bytes to draw at `$0700` with its length `$21`: all that writes it in T1, and the code in the NMI handler that empties it (the drain, `7:CBC9-CC3E`). Three pieces, made by `draw.py`; what others take from them is in `draw.contracts`, from the same file.

**CHECKED-BY-TOOL:** `piece ok` at all depths, L=BD, from `spancheck-proved-a5a4aa34` with `../table.set` and `sound.facts` behind it. Not reviewed.

| Piece | Has | Instructions | Lines in settings | Rows | Contracts | Search | Checked at | Check, 8 threads |
|---|---|---:|---:|---:|---:|---|---|---|
| `draw-drain` | the drain | 74 | 8 | 46,448 | 11 | 27 s, 0.4 GB | `B7-F6` | 3.0 million, within the handler's (`nmi.md`) |
| `draw-write` | supertiles, texts, lives, stage, scores, other tiles | 540 | 50 | 78,494 | 147 | 30 to 90 s, 0.5 GB | `A0-F4` | 6.7 million, 133 s |
| `draw-scroll` | the scroll with columns and attributes, the building of the level | 368 | 47 | 122,573 | 40 | 75 to 160 s, 6.4 GB | `A0-F4` | 10.4 million, 116 s |

That what was found keeps what `draw.contracts` promises is tried with `spancheck --join`, for each piece (`draw.py promise NAME`). The scores didn't at first (PlayerPiece found it): their exit said nothing of six digits. `digits()` repairs that.
**False control:** a list whose first header says two groups where one stands doesn't close.

# What is shown

1. **`$21` stays within 00-66 at every store.** Largest list 65, and the last 0. Nothing is written behind `$0765`, so not `$07EC/$07ED`. Below: the digits go to three or more bytes before the end, never below `$0700`.
2. **The list is one of 119** whenever a drain begins, given that each neighbour passes it on (below): 110 lists of play and 9 of the text screens, or its first byte is 0.
3. **For each of them the drain ends,** at `7:CC28` with the stack as it came, `$21`=0 and `$0700`=0. It writes `$00-$02`, `$08`, `$21`, `$0700` and no other RAM. It takes at most 1,600 cycles of the 18,500 that the entry asks for. So no NMI comes before `7:C090`, which was the reason for the whole. (It asked for 26,000 until the handler was written, see `nmi.md`.)

**The lists of play** (`play_lists()`): nothing, a column (33 bytes) or attributes (24) from the scroll; then supertiles (27, 33, 34, 36 or 38 bytes) as long as the length is below 40. Or the other tiles alone (37). Or a column with attributes, while the level is built.
The kinds of attributes in front of a supertile depend on where an enemy stands; all four are allowed anywhere.

# Why no part of its own in the claim

mini-Contra had the list in a second part, a second map of the whole program. **Contra doesn't need it:**

- **The content has to be known, but few carry it.** A contract that doesn't write `$21` or `$0700-$0765` leaves all facts about them alone. Of the routines in play only the scroll, the loop over the enemies with the drawing ones, and the other tiles write them.
- **The writers need only the length:** 15 contracts for the lengths below 40 and one for the rest, not one for each list.
- **The drain needs 11 entries, not 119.** In a group of lists in which each length stands once, relations between `$21` and each header byte say everything (`one_of`). `layers()` makes 8 groups for play; one for the building of the level, one for the texts and one for "first byte 0" come on top.
- **`flow` has closed with all 110 lists apart** (ContraTable's word). A second map would have to walk all other code again, with nearly all facts about types, routines and banks, only to know where it goes.

**It can't be a fact of the table:** up to eight lists have the same length, so pairs with `$21` don't tell them apart, and pairs of other bytes fail while a list is written. A new kind of fact, "one of these alternatives holds", would do it and free the neighbours from carrying anything.
It isn't needed, and it would have to be proved.

# Entries, and who has to show them

All entries: `i=0 001B=01`, but for the drain. `flow` is ContraTable's piece, `enemies` EnemyPiece's.

| Contract | Called by | What it asks for beyond the table |
|---|---|---|
| `drain_*` | the handler, `7:C07B` | NMIs off, none waiting, `t=18500`, `$1B`=0, one of the lists, `$23`=FF for those of play and 0 for texts |
| `supertile_at_NN`, `supertile_full` | enemies, `7:EBC8`, `0:8CA8` | bank 0, the length |
| `text_AA_at_NN`, stage, lives, scores | flow | string and length: 04 at 0 or 24, 06 at 0, 0D at 24, 0E at 31, 01 and 81 at 0, lives at 16; `$1E`=0, `$22`=0 |
| `other_tiles_*` | flow, `7:CF06` | length 0, or 18-65: then it only returns |
| `handle_scroll_*`, five cases | flow, `7:CEF7` | length 0. Five states of screen, stop, timer and pixel (`SCROLL`); `42/43`=8001; the column goes with the pixel (`AHEAD`), `60` with `62`; in a lost game `65` with `29` |
| `init_lvl_nametable_animation` | flow, `7:CED8` | length 0, `2C`=3; `60` and `63` go with `61`, the columns left |
| `init_ppu_write_screen_supertiles` | flow, `7:CE75` | bank 2, `42/43`=8001, `58`=0B, `75`=0 |

**Taken for granted, and from whom**
- The table, `36` and `FC` in it among others (ContraTable).
- The two lag handlers, `load_bank_number`, which has to say `07EC<b` (`track 07EC` does it), and `play_sound` (SpanGenerator). `load_alternate_graphics`, `7:D064` (ContraTable, `load`).
- That a drawing enemy gives back what the writer gave it, and no other enemy writes the list (EnemyPiece).

# Places that looked suspicious

None is a bug that play can reach.

| Place | Why | What came out |
|---|---|---|
| `0:8CB5` to `7:EA93`, `sta $0680,y`, then `inc` at `7:EAA0` | **with a made-up height it hits `$0700`:** Y goes up to 80 for a tile row of 1C or 1D (EnemyPiece's count, checked by reading). That would knock two bits out of the list's first byte | the only caller is the bridge, always at height 80, so Y is at most 64. It rests on the level's data; the enemies' piece carries the height, and my contracts `bridge_at_NN` give `12` and `13` for it |
| `7:DCAE`, the screen after the next | from screen 0C it would be 0E, and the table of screens ends at 0D: a pointer out of picture data | only if column 20 comes up on screen 0C, that is at pixel 80. A lost game that scrolls on gets to 60 at most. Shown with `AHEAD`. Even then only `$0600-$06FF` would be hit (READ) |
| `7:DF48` with `60`=20 | six attributes behind a header that says seven | `60` is below 20 at each call |
| `7:E1D7`, `bne` that always jumps | with Y=0 it would fall into `7:E1D9`, the players' collisions | the screens are unpacked byte by byte in the map: never |
| `7:CF1F`, text mode set behind play lists | `$21` stays as it was, only `$0700` is 0 | the drain stops at once: `drain_none` |
| `7:C16B` to `7:C183` | `init_APU_channels` may come back with bank 1 (known) | no writer calls it |

# What the rest needs, by comparison

- One line of settings for 9 instructions. In the scroll some 420 rows for an instruction, in the writers some 145. The many rows of the scroll come from counting pixels: the table's facts about `64 65 75` cost more than the list.
- For the others the list costs: 15 entries for each drawing routine of the enemies, 108 exits of the loop over the enemies (ContraTable's count), one exit of the frame for each list, ten entries of the handler.
