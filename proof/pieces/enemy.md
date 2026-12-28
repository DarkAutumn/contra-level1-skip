# The enemies of level 1

`enemy.py` writes three pieces, `enemy-loop`, `enemy-types`, `enemy-makers`; the settings lie beside it. **CHECKED-BY-TOOL** (table of 2026-12-27, L=BD): each is `piece ok` at every depth of its entries, and `spancheck --join` takes them together with `flow` (`cc3473e`), `draw-write`, `heads` and `start`: every contract stated for or by the enemies fits. Not reviewed. No map is committed.

| | loop | types | makers |
|---|---:|---:|---:|
| Has | `7:C1C9`: the 16 slots, hits, what a hit does | `7:E659` with the jump at `7:E678`, all routines of all types | `7:C1D1 C1E1 C1D9` |
| Instructions | 485 | 2,098 | 580 |
| Lines in the settings | 32 | 64 | 29 |
| Rows | 39,598 | 151,051 | 19,343 |
| Contracts, and assumed ones | 30, 103 | 2,726, 33 | 165, 2 |
| Search on 8 cores, from nothing | 14 min, 0.9 GB | 36 min on a busy machine, 3.8 GB | 3.5 min, 0.2 GB |
| Check, 8 threads | 2,613,720 checks, 109 s | 9,981,658 checks, 731 s on a busy machine | 1,277,030 checks, 25 s |
| Entered at S | B3-F4 | B1-F2 | B3-F4 |
| Lowest S | A9 | A9 | AE |

Found with `spangen-60ec6942`, checked with `spancheck-proved-8d2a0429` against `t2.claim` and the table of branch `t2`. Without the door's hit points (branch `t1`, `t1.claim`): 49,158, 109,334 and 16,853 rows.

# What is shown

- **Only a bullet brings the door to routine 3, and only with its last hit point.** Three stores can reach the routine of a slot with type 11: `7:EE49` sets 1, `7:E793` makes 2 of 1, and `7:E99F` sets 3, always with hit points 0. `7:E99F` is only reached from `7:E3F4`, behind `sta $0578,y`. So `0578+X`=00 at `7:E740`.
- **No falcon, no barrier.** No row stands at `7:E30D`, `7:E316`, `7:E9E5` or `7:E2E8`: the kind of an item is 0-4 for every slot, and `$B0` is always 0.
- **The jump at `7:E678` only goes to level 1's routines:** at each dispatch type and routine are a pair that the type's table has. Type 12 with 06, which would run data at `0:A720`, never gets there.
- **All stores by the number of a slot stay in the slots,** the ones for a new enemy too: a search that finds no free slot is told apart.
- **Nothing in the pieces writes** `18 19 1C 22 29 2C 2D 30 38 39 3A 3B`. The only way to `$3B` is `7:E740`, a stop of the claim; what it has to show there holds: type 11, routine 3.
- **The list for the next NMI:** entered with 0, 18 or 21 bytes, `7:C1C9` gives back one of 108 lists, a row for each. In here only `7:C193` writes it. `7:EA93` ends at `$06E4`.
- **The stack comes back even,** and the bank: 0 behind the loop, 2 behind the makers.

# Entries

All with `i=0 001B=01 0120=05`. `flow` relies on the first four.

| Contract | Asks for, beyond the table |
|---|---|
| `7:C1C9` all enemies | `18`=5, `1C`=0, `22`=0, `80 81`=C8 E6, the slots at rest, one of three lists |
| `7:C1D1` enemies of the screen | `64~0082` as in `flow.py`, the slots at rest. Gives both back |
| `7:C1E1` soldiers | the slots at rest |
| `7:C1D9` the table of level 1 | `18`=5, `2C`=0 |
| `7:E659` `routine_RR_at_LL`, for the loop | the slot that runs has routine RR, the list LL bytes. `_full`: 40-65, there is no room |

**The slots at rest,** three relations for each. They aren't in the table, since each one fails for some instructions in here:

| Relation | Broken for a moment | Needed for |
|---|---|---|
| type 12 only with routines 00-05 | `0:8D0E` to `7:E81F` | the jump |
| the width `0598`: type 05 only with bit 2 clear, type 11 only 0C, no other type 0C | from `sta $0528,x` to `7:EE34`; for the door to `7:EE75` | the soldier's counter at `0:870D`, the sound at `7:E401`; the door's hit points |
| type 12 only at height 80 | from `2:B478` to `2:B49C` | `7:EA93`, else `$0700` |

# The door's hit points

"Type 11 with routine 3 has hit points 0" can't stand in the table as it is: at `2:B478` the door may be put over an enemy that is in routine 3 and still has some. The state width tells the door apart instead. Only it has 0C, and that is stored after the routine has been set to 1. Two pairs for each slot say the same thing, one for the hit and one for `7:E740`:

- hit points left and routine 3 or more: the width isn't 0C
- width 0C and routine 3 or more: no hit points

So the hit (`7:E345`, `7:E3D8`) is there twice, for the door's width and for any other: `bullets_door`, `hit_door` and `bullets_other`, `hit_other`.

# Taken for granted

| What | From |
|---|---|
| The table, with the pair of VAR_A and state width and type 11 with routines up to 0B, both added for this piece | ContraTable |
| `lag`, as in `heads.piece`, and `0120=05` | SpanGenerator |
| `play_sound`, for the 27 sounds that the game plays: gives back bank, X and Y | SpanGenerator |
| `7:C193` as `bridge_at_LL`, `supertile_at_LL`, `supertile_full`, read from `draw.contracts`. Its five ways out are said as one, with relations between `0021` and the header bytes: weaker, never stronger | DrawPiece |

`kill_player`, the score and the background collisions are followed here, not assumed.

# By type

Rows and places in the contracts of the types' own routines, without the helpers. The dear ones are those that draw: 16 contracts for each such routine.

| Type | Routines | Draw | Rows | Places |
|---|---:|---|---:|---:|
| 00 item | 3 | | 266 | 87 |
| 01 bullet | 4 | | 173 | 82 |
| 02 box, explosion | 11 | 3, 4, 5 | 12,351 | 176 |
| 03 capsule | 3 | | 123 | 73 |
| 04 rotating gun | 10 | 3, 4, 6, 7 | 6,613 | 196 |
| 05 soldier | 11 | | 1,249 | 392 |
| 06 sniper | 9 | | 1,183 | 297 |
| 07 red turret | 9 | 3-6 | 6,860 | 202 |
| 10 bomb turret | 6 | 2, 3 | 2,276 | 113 |
| 11 door, up to the stop | 3 | | 20 | 18 |
| 12 bridge | 5 | 2 | 5,400 | 160 |

The largest others: the loop itself 46,845, drawing (`7:EBAA EBB5 0:850E 82A4 8B96`) about 30,000, enemies of a screen 7,862, making a slot 9,472, turrets' shots 9,890.

# Suspicious places

None is a bug that play can reach.

| Place | Why | What came out |
|---|---|---|
| `7:E401`, the sound of a hit | the index is VAR_A, a table of 5 bytes; the soldier counts VAR_A up without end | a soldier makes no such sound (bit 2 of `0598`), and a new enemy's VAR_A is cleared before its state width is written. A pair of the table now |
| `0:8D0E`, the bridge's routine 6 | at a dispatch it would run data | set to 2 in the same call. Shown |
| `2:B473`, no slot is free | the door then takes the slot of an enemy that still lives, and type 11 stands with its old routine, up to 0B | `7:EE49` sets 1 six instructions later. Nothing dispatches in between |
| `7:EA93` with `inc $07` at `7:EAA0` | at 32 other heights a bridge at the lower right edge would clear two bits of `$0700`, the first byte of the draw list | both bridges stand at 80 (`2:B85C 2:B860`), so the highest byte is `$06E4`: shown, `Y` ends at 64 there |
| `7:E3BB-E3C5`, the search for a laser's first part | ends by equality with `$08` only | the part that hit is in state 1, so the loop ends there at the latest |
| `7:E33E`, a weapon is picked up | old weapon and new one are put together with OR | only R keeps the old low bits, and it has none of its own |

**Two mistakes that later runs brought up:** this file once said that `7:EA93` stays below `$0700` while the map of that time let it reach `$0704` (the search had lost the loop's counter). And the loop said of its types "not drawn" and "drawn" as two ways out where the types' piece has one: each piece was ok by itself, only the join refused.

# What helped

- **`slot 0528+[0083]` with `split ... 0528+X 04B8+X`** over the code of the types: rows by type and routine, whichever slot it is. With `follow 0083 X`, or X and the running slot lose each other.
- **Where another slot is filled in, the running one has to be known by number** (`split ... 0083`): only then is it seen that the new slot isn't the running one. The same for X where a relation is broken for a while.
- **A contract at each routine's own address.** Only 14 of 74 pairs of type and routine draw; only those are there for each length. With everything behind the jump apart by length the search was stopped at 685,000 rows.
- **Lengths only up to the writer.** Behind it one row, with `0021` tied to each header byte (`follow 0021 0718-074C` and so on). Rows for each new length were 296,000, this way about 109,000.
- `0083` stands in the entry of `lag` though the handler doesn't need it. So every contract knows the byte.
- `track 0017`, whose bullet hit: newer searches lose it and stop with `7:C4B2` open.
