Reviewed by fable on 2026-12-25; read at nes-contra-us `687d651c`

# Second reading of Contra's flags, buffer, dispatches, banks and `$E740`

Read on 2026-12-25 at `e0ef999`, from `nes-contra-us/baserom.nes` (SHA-256 `26541a55…5519`) and `contra.dbg` (`e66a8329…d8eb`). For steps C3 to C6 of `docs/plan.md`. All sections have been read by a second reader; section 9 names what that reader did not recompute.

**Summary**
1. **I found no route to a skip.** Every row that concerns the flags in level 1 agrees with the first reading, **as long as the stack is intact (S)**. S isn't shown here. The second assumption, that no NMI comes too early (T), now follows from a cycle bound, given S, for level 1 play and the text screens (5.4).
2. **Direct stores** (section 1.1): 28 in the whole ROM, the same list as the first reading's 1.3.
3. **Indexed stores that can reach a flag:** 222 zero page, 8 absolute sites. All bounded. The worst index in the player code is `$FF`, and even that misses the flags.
4. **`$0700`:** the 8-bit index can't leave the page except through `$0702,x` (last address `$0801`). The largest `$21` in level 1 play is `$66`.
5. **Enemy dispatch in level 1:** for all 11 types, no routine leaves its table at dispatch, and only type `$11`, routine 3, reaches `$E740`. No enemy or bullet store in level 1 code has an index above `$0F`, so none writes a type by accident (3.4).
6. **Disagreement: Lead 2 has a second harmful caller in level 1.** `init_APU_channels` is also called from bank 3 (`3:BF81`, end sequence 02) and returns **into bank 3**. The first reading calls that path harmless. It comes after the door's destruction too, so it is no skip.
7. **Lag handler:** it shares only `$1B` and `$07ED` with the code it interrupts. At all seven places of the pull sequence only registers and stack bytes are live, and a nested frame restores them.
8. **More types lead to a boss end in level 1** than the known `$13`: also `$1F $28 $2E $34 $3C $45`, and a few by accident. No writer produces any of them.
9. Trap image: nothing in level 1 reads `$E740-$E742` or bank 7's unused `$F612-$FBFF` as data.
10. Not closed: section 7. What the review and later work changed: section 9.

FACT = read from bytes, or the output of a script over the bytes. INFERENCE is marked. Places are `bank:address`; names come from `contra.dbg`.

# 0. How it was read, and what every row takes for granted

**Code against data.** Two methods, compared:

| Method | Result |
|---|---|
| **Reachability** from the reset and NMI vectors, my own decoder over the 128 KiB. It follows calls with a summary for each (address, mapped bank, `$07EC`, `$07ED`), the tables after each `jsr $C857`, and all five `jmp (zp)` through their tables, for **all eight levels** | 14,513 places, plus the bank and table helpers, which the walk treats as single steps |
| **`contra.dbg`**: spans without a data type | 14,615 places that decode |

- No reached place is outside the second set, apart from 8 (`0:9098 90A4 90A6 915B 9CBA 9CBB 9CBC B080`). They are data behind a branch that is always taken but tests a table's value, which the walk can't know: `0:90A2`, `0:9159`, `0:9CB8` (`lda table,y` / `bne`; `0:90A2` only for attributes 0 to 3, an enemy of levels 2 and 4). Three more such branches I gave to the walk as always taken: `7:C8E1`, `7:D17F`, `7:E1D7`.
- The 14,615 include three pieces of data that happen to decode: `0:9C1C`, `1:A004`, `1:A570`. None is a store.
- In the second set but never reached: the helpers, 1 unused routine each at `1:8774`, `1:878F`, `2:B269`, `7:C89C`, `7:E797`, `7:E8C7`, `7:E930`, `7:EAFF`, `7:EDE8/EDFC`, a few lone `rts`, and `7:E736` (types `$09`, `$0D`).
- Section 1 covers **the union of both sets**: 2,916 store instructions (1,145 `zp`, 222 `zp,x`, 138 `abs`, 1,363 `abs,x`, 45 `abs,y`, 3 `(zp),y`, no `(zp,x)`). Not counted: pushes. `txs` occurs once (`7:C016`).
- 103 byte pairs elsewhere look like a direct store to a flag: 13 straddle operands, 90 lie in data. Four more in data name a flag's mirror with an absolute operand. They only run after a wild jump.

**Index values.** A second script propagated concrete A, X, Y, carry, N and Z through calls, loops and ROM tables, and widened to "unknown" when it had to. Where an index comes back from RAM (`ldx $11` and so on) I checked by hand that nothing between save and restore writes that cell. These cells are named in the rows.

**Assumptions of every row**

| | Assumption | Who has to show it |
|---|---|---|
| **S** | Return addresses and pushed bytes stay intact, so code runs only where the walk goes | O7 (steps B, E4) |
| **T** | No NMI arrives while the handler's head (`7:C060-C08F`), the frame's own sound call (`7:C097`), or a lag handler (`7:C0B6-C0D9`, with its sound call `7:C0CE`) runs | **5.4, given S,** for level 1 play and the text screens; for the demos of levels 2 and 3 also 7.6. It stays named in the rows, to show where it is used |
| **P** | Pass 1: RAM zero at power-on. The first bank may be any | - |

The scripts were throwaway and are not kept; the two paragraphs above are enough to write them again.

# 1. Stores that can reach `$18 $1C $2C $2D $30 $3B`

## 1.1 Direct stores: agree

| Flag | Places |
|---|---|
| `$18` | `7:C00F` `7:C305` (inc) `7:C30E` `4:BB92` (dec) |
| `$1C` | `7:C2CD` `7:C451` `7:C8B7` |
| `$2C` | `7:CE7B` (inc) `7:CEC2` (inc) `7:CF27` `7:CF67` `7:CFAF` `7:D01C` (inc) |
| `$2D` | `3:BE72` (inc) `4:B98C` (inc) `4:BA40` (inc) `7:CF2B` `7:CF69` |
| `$30` | `4:B8CC` `4:BB90` `7:C433` `7:CF4D` (inc) `7:CF5C` |
| `$3B` | `3:BE30` `3:BF7A` `7:CE65` `7:CF14` `7:EAF3` |

- 28 places, all reached by the walk. Banks 0, 1, 2, 5 and 6 have none. No direct store names a mirror (`$0818` and so on).
- The values and conditions in the first reading's table 1.3 match the bytes.

## 1.2 The three `(zp),y`: agree

| Place | Range | Bound |
|---|---|---|
| `7:C12C` `clear_memory` | `$01BF-$0000`, then `$07DF-$0200`; writes 0 | A, X, Y constant at both calls (`7:C017`, `7:C020`), NMIs off. It overwrites its own pointer with the same zeros |
| `7:C494` | `$0300-$06FF`; writes 0 | `$01` runs 3 to 7 against X=7, `$00`=0 |
| `7:CDA8` indoor fence | `$0700` + `$21` + 5, 64 bytes | first writer of its frame, so `$0705-$0744`. **To reach `$0818` it would need `$21` ≥ `$D4`.** Outdoor levels never call it (`7:DC54`) |

The lag handler writes none of `$00 $01 $12 $13` (5.1).

## 1.3 Indexed, zero page

For `zp,x` the address wraps inside page 0, so **every** base can reach a flag with some index. All 222 sites:

| Sites | Index | Why it holds | First reading |
|---|---|---|---|
| Player pairs: 204 sites with base `$90-$DA`, `$F1`, `$F5`, `$F9` | 0 or 1; at four sites also `$FF`, see below | see 1.4 | agrees, but doesn't name `$FF` |
| `5A 5C 5E`: `5:B392 B397 B39B B39D` | 1, 0 | loop `ldx #1 … dex/bpl` | agree |
| `32,x`: `7:C469` | `$22`..0 | `$22` has two writers, `7:C3DB` (inc) and `7:C3E4` (back to 0 when it becomes 2), so 0 or 1 | agree |
| `32,x`: `7:C502 C50C` | `ldx $02` at `7:C500` | `$02` := player at `7:C4A9`, no call and no store to `$02` between | agree; see 1.5 for the player number |
| `32,x` `38,x`: `7:DA03 DA08`; `38,x`: `7:D429` | 0 or 1 | 1.4 | agree |
| `00,x` clear: `7:C483` | `$28-$EF` or `$40-$EF` | exit on X = `$F0`; one jump to `7:C481`, from `7:CF3E` with `$40`; three calls of `7:C47F` (`$28`) | agree |
| `00,x` `01,x`: `7:C895 C899` | 0, `$43`, `$6C`, `$6E` | all six callers load a constant: `4:BB6C`, `7:C9E5 CA17 CA55 CD1D CD24` | agree |
| `00,x` `01,x`: `7:C8A1 C8A5` | - | never reached | agree |
| `04,x`: `7:C373` | 1, 0 | loop | agree |
| `40,x`: `7:CE6D` | 0 to `$1F` | `cpx #$20` | agree |
| `49,x`: `7:D077` | 0 to `$0E` | `cpx #$0F` | agree |

## 1.4 The player index

The value run starts at `handle_invincibility_and_weapon_strength` (`7:D460`), once with X=0 and once with X=1. X is changed and restored in these places only:

| Place | X comes back from | Why nothing disturbs it |
|---|---|---|
| `6:B401-B406` fire a bullet | `$11` | no store to `$11` in anything reached from `6:B409` |
| `7:D723-D756` indoor, up pressed | `$10` | none between, apart from the save itself |
| `7:D402` transfer a life | Y = X eor 1 | - |
| `7:D3F0` | a loop from 1 down | leaves X=1, X=0, or **`$FF`** |

**`$FF`:** player state 3 runs `player_state_routine_03` (`7:D3E6`). With `$2C`=04, two players and neither of them game over, its loop ends with X=`$FF`, and `7:D467 D480 D486 D48A` then use it. They hit `$AD $AF $CD $D3`, no flag. State 3 is only written by `3:BEE7` (indoor end of level), when `$2C`=09, and `$90` is cleared before play goes on. INFERENCE: so it never happens; harmless either way.

The other player loops are `7:D371-D3E3` (X from the bits of `$38`/`$39`, `and #$01`, then `inx` only if `$DF`=2, that is X=0), `7:E1D9` (1, 0; `7:E411` keeps X through `$11`), `3:BE15`, `3:BE45`, `5:B35E`, `7:C384`, `7:D454`.

## 1.5 Indexed, absolute

An absolute base reaches a flag directly from `$00xx`, or through the mirror `$0800-$08FF`. Of 1,408 indexed absolute sites only these can, for any index up to `$FF`:

| Site | Index that hits a flag | Actual index | Why |
|---|---|---|---|
| `7:D421` `sta $0032,y` | 9 (`$3B`) | 0, 1 | X eor 1 |
| `7:C44B` `$07E2,x` | `$36-$59` | 3 to 0 | loop |
| `7:C4B2 C4BE` `$07E2,y`, `7:C4C1` `$07E3,y` | `$35-$59` | 0, 2 | player × 2, below |
| `7:D0AE D0B8` `$07C0,x` | `$58-$7B` | 0 to `$1F` | exit `cpx $02` by **equality**, tested when X is a multiple of 4. `$02` and `$36` := A at `7:D081`, constants `$10`/`$20` at the calls; nothing in the loop writes `$02` |
| `7:C142` `$FFD0,y` (wraps past `$FFFF`) | `$48-$6B` | 0 to 7 | Y is a constant, a table byte `and #7` (`7:C9BD`), or a bank number read back. It also writes the value it has just read from the same address |

- Zero page bases with `abs,y` don't wrap: `$003C`, `$003D`, `$0042`, `$00AC`, `$00CE` can't reach a flag with **any** Y. That is stronger than the first reading's bound.
- `$0700,x` ends at `$07FF`, `$0702,x` at `$0801`. No index makes them reach a flag. Agrees.
- **The player number in `7:C4A8`** is Y: `ldy $17` (`7:E956 E965`), or X (`7:E2F2`). `$17` is set at `7:E2D6` (X of the player loop) or `7:E3D8` (A = `$0448,x`). `$0448` has two writers: `6:BBF6` (0) and `6:B587` (Y from `$11`, the player). Nothing reached from `7:E942` writes `$17` before its use. Agrees.
- `4000,x` to `4003,x`: X = 0, 4, 8 or `$0C`. They hit neither `$4014` nor `$4016`.

**Row 1 (O1, O2, O3): I would close it for all levels, given S.**

# 2. The `$0700` buffer

**Claim:** nothing written through it leaves `$0700-$07FF` (`$0801` for `$0702,x`), and in level 1 play it ends at or below `$0765`, plus the final 0.

- Every full handler drains it before game code runs (`7:CBC9`), and both formats end at `7:CC1C` with `$0700`=0, `$21`=0. A lag handler neither drains nor writes. So each logic frame starts with `$21`=0.
- Each writer loads X from `$21`, stores with `$0700,x`, and writes X back. `7:C9C6` (graphics loading) sets `$21` to 0.

| Writer | Guard (bytes) | Adds | In level 1 |
|---|---|---|---|
| `7:DE1A` column | none | 5 + 28 = 33 | play, when (`$65` and 7) = 0 |
| `7:DF48` column attributes | none | 3 + 7×3 = 24 | play, when (`$65` and `$0F`) = 3 |
| `7:DEBE` row, `7:DF96` row attributes | none | 37; 13 | no |
| `7:C536` supertile | `$21` < `$40` | 27; 33 with one attribute; 34, 36 or 38 with palette | all level 1 enemies |
| `7:C6F8` tiles | `$21` < `$50` | 9 + 4n; n=2, or the low 3 bits of a table byte: 17 to 37 | no |
| `7:CCE4` alternate tiles | `$21` < `$10` | 5 + 32 = 37 | play |
| `7:CD54` fence | none | 69 | no |
| `7:CB60` text | none | 1 + 10 to 35 | text screens |
| `7:CBB9` last 0 | none | 1 | every frame |

- **Play:** the scroll step is 1 pixel. `$77` is written by level 5's tank only. `$68` is 0, 1, or `$98,x` (1 at `7:DA4A`, which only a positive speed reaches, `7:D60E`). The extra speed `$D4` (`7:D5FE`) needs an enemy that can be stood on, bit 6 of `$0598`; no level 1 type has it, and no store there sets it. So a frame writes a column **or** attributes. The last guarded write starts at `$3F` or below: `$3F` + 38 = `$65`, plus the 0: `$66`. Building the level (`7:DBEE`): 33 + 24 + 1 = `$3A`. Agrees.
- **Text:** most at "game over", strings 6, `$0D`, `$0E`: 36 + 13 + 19 + 1 = `$45`. The first reading says "below about `$48`". Agrees.
- `7:CB0D CB28 CB2B CB2F CA9A CAA2 CAB7` write digits **below** `$21` with bases `$06FC-$06FE`. A string of at least 11 bytes precedes each, so they stay above `$0700`.

**The end of the buffer.** X is 8 bits, so the index wraps from `$FF` to `$00` **inside** `$0700`. An overflow would need a write that starts above `$FF` - 38. On its way it would cross `$07C0` palettes, `$07E0` scores, **`$07EC` and `$07ED`**, and `$07F0-$07FF`. No flag is within reach at any length.

**A possible hang, no skip** (the first reading suspects it too). `7:C2C3` sets text mode (`$23`=0) at a demo's end and leaves `$0700` as it is. If that frame wrote tile data and no `FF 00` follows, the flush at `7:CC2E` runs to the marker byte `$FF` at `$07FF`, wraps to `$0700`, finds a byte below 4, and starts again, for ever, with NMIs off (`7:CBF1`). It writes only `$08` and `$09` in RAM. Buttons don't steer a demo, except that Start or Select ends it by another way that starts a new text.

**Row 2 (O4): given S, and T for the number `$66`, I would close it for the flags in all levels, and for `$07EC`/`$07ED` in level 1.** Without T a nested frame between `7:CC25` and `7:C090` could fill the buffer before the outer frame does; INFERENCE: `$21` would then reach about `$88`, still far below `$EC`. Open for other levels: 7.6.

# 3. Dispatches

## 3.1 `jsr $C857`

`7:C857` doubles A, takes the word behind the `jsr`, and has no check. From A ≥ `$80` it wraps.

| Site | Index | Entries | Values | Can it leave? |
|---|---|---|---|---|
| `7:C24A` game routine | `$18` | 7 | 0 to 6 by 1.1. `inc` runs in routines 0, 1, 3, 4 and at level 8's end (5 to 6); `dec` in 6 | no |
| `7:CE32` level routine | `$2C` | 11 | 0 to 3 by `inc`, then constants 0, 5, 7, 8, `$0A`, `inc` 5 to 6 and 8 to 9 | no |
| `7:D4B0` player state | `$90,x` | 4 | writers: `7:D427 D9FD` (0), `7:D511` (0 to 1), `7:D568` (`kill_player`), `3:BEE7` (3). Both ways to `kill_player` stand in state 1 (`7:D547`; `7:E1DF`), so 2 | no. Entry 4 would be `$0100` |
| `2:B534` soldier generator | `$79` | 3 | `2:B545` (inc, in routine 0), `2:B643` (inc, unless 2), `2:B732` (0) | no |
| `6:B43E` fire | `$08` = `$AA,x` and `$0F`, +5 indoors | 10 | `$AA` low bits: 0, or 1 to 4 from `7:E32D` (5 to 7 leave earlier at `7:E307`) | no |
| `7:F3A9` bullet speed | `$06` and 7 | 9 | 0 to 7 | no, whatever `$06` is |
| `3:BE06` end sequence | `$2D` | 3 | set to 0 with `$2C` (`7:CF2B`), `inc` in 0 and 1 only (`3:BE72`) | no |
| `3:BE7F` end walk | `$30` | 8 | 0 in level 1 | no |
| `2:B2A6`, `2:B301` indoor sprites | `$BC,x` | 8, 5 | not level 1 | not checked |
| `4:B8BB`, `4:B946` ending | `$19`, `$2D` | 6, 3 | `$18`=6 only | not checked |

## 3.2 The five `jmp (zp)`

| Site | Index | Bound |
|---|---|---|
| `7:C86D` | above | above |
| `1:8285` sound command | bits 4 and 5 of the byte, 4 entries at `1:86CD` | any byte is fine |
| `1:849F` channel start | X = `$0120`, 7 entries at `1:86BF` | `$0120` is written at `1:80DC` only, 0 to 5 |
| `6:B989` player bullet | `$0388,x` and `$0F`, +6 indoors: 12 entries; then `$0438,x`: 3 entries | `$0388`: `6:BBEA` (0), `6:B58F` (weapon + 1 = 1 to 5), `6:B68A` (sets bit 7). `$0438`: 0; `inc` at `6:BA42`, reached from the routine 0 of each kind only; 2 at `7:E3CF` |
| `7:E678` enemy | 3.3 | 3.3 |

All agree with the first reading. The pointer bytes `$02-$05`, `$08`, `$09` and `$E4`, `$E5` can't change between store and jump: the lag handler writes only the last two, and those are used by sound code (T).

## 3.3 Enemy dispatch

`7:E659`: type × 2 (bit 7 drops out). Below `$10` the pointer is at `$E6A8`, otherwise at (`$80`) + 2 × (type - `$10`). `$80/$81` := `$E6C8` in level 1, written at `7:E690 E695`, and zeroed by the clear at `7:C483`. The same routine then empties all slots (`7:C494`), and `7:CE78` sets the pointer again at level start, before enemies run. Routine 0 is skipped (`7:E629`).

**Method.** For every type and every routine a script followed the routine to its end and tracked `$04B8` of its own slot: every `inc`, every constant store, removal, and re-use of the freed slot. After each routine it also applied the "destroyed" value of the type (`7:E974`, only if it is not below the current routine). The set was closed from routine 1. Collisions were left out where they only remove.

| Type (level 1) | Entries | Destroyed → | Routines reached | X at the end |
|---|---|---|---|---|
| 00 item | 3 | 0 | 1-3 | own slot |
| 01 bullet | 4 | 4 | 1-4 | own slot |
| 02 pill box, also explosion | 11 | 5 | 1-5; explosions start at 6 or 9 (`7:EAD0`) and run to 8 or 11 | own slot |
| 03 capsule | 3 | 3 | 1-3 | own slot |
| 04 gun | 10 | 7 | 1-10 | own slot |
| 05 soldier | 11 | 5 | 1-11 | own slot |
| 06 sniper | 9 | 5 | 1-9 | own slot |
| 07 turret | 9 | 6 | 1-9 | own slot |
| 10 bomb turret | 6 | 3 | 1-6 | own slot |
| **11 door** | 7 | **3** | 1-7 | own slot |
| 12 bridge | 5 | 2 | 1-5 | own slot |

**None leaves its table at dispatch.** Within a call, type `$12`'s routine 5 makes its number 6 (`0:8D0E` to `7:E793`) and then 2 (`0:8D13` to `7:E81F`). Only a lag handler can come between, and it dispatches nothing. The same run found no overflow for the other common types and for types `$10-$20` of level 2 and `$10-$15` of level 3, which demos run. There one level 3 routine advances another slot (the dragon's arm, `Bugs.md` 4). No level 1 routine writes another slot's routine, except to fill a slot that `7:EDCE`/`7:EDCA` reported free; all callers test the result.

**Types in a slot, level 1.** Stores to `$0528`: `2:B478` (level data and `$3F`), `2:B6F3 B752` (5), `7:EAC8` (2), `7:F2EB` (1), `0:82F1` (0). I decoded all 13 screens of the data (`2:B82B-B8A9`): types 02-07, `$10 $11 $12`. The screen index `$64` ends at `$0C`, and the table has an entry for that (`$FF`, empty).

**If a type of `$13` or more ever stood in a slot,** the pointer comes from behind level 1's three entries. For types `$13-$7F`, 26 of the 109 pointers lie in RAM. The other levels' ends of a boss are reached so:

| Type | Routine | Leads to |
|---|---|---|
| `$13` | 5 | `$E740` |
| `$28` | 6 | `$E740` |
| `$3C` | 4 | `$E740` |
| `$1F` | 5 | `0:A03C`, `jmp $E740` |
| `$2E` | 12 | `0:A8DB`, `jsr $EAEA` |
| `$34` | 7 | `0:AD4E`, `jsr $EAEA` |
| `$45` | 4 | `0:BD51`, `jsr $EAEA` |

The first reading named `$13` only. These seven are the entries inside real tables. With a routine past its table there are more, by accident:
- Type `$46` with routine 8 lands on `$EAEA` itself: its pointer is `$E736`, and the word at `$E746` is the operand of the `jsr` at `$E745` (`20 EA EA`).
- **Types `$09` and `$0D` do the same with routine 10** (pointer `$E732`). They are below `$13`, and they set `$3B` **without passing `$E740`**.
- 53 more pairs with routine numbers up to 127 enter `0:A8BD` (`bmi $A8DB`) or `0:BD4C` through code bytes read as table words.

So Lemma A should exclude **every** type from `$13` up and types `$09` and `$0D`, not a list of pairs. No writer in level 1 produces any of them.

## 3.4 Can another array's store write a type?

`$0528-$0537` can be hit from any base in `$0429-$0527`. The arrays are 16 bytes apart or closer, so an index of 16 or more is always needed. The code has 204 such stores, bases `$0438` to `$0518`. FACT by a value run over each routine (index 0 to 15, a constant, or unknown), and by hand where the last column says so.

**Level 1 code: 86 of them, all `abs,x`, none with an index above `$0F`.**

| Places | X | Bound |
|---|---|---|
| `0:8044 804A 8050 8056`, `0:833D 8343 8349 834F`, `0:8653 8659`, `0:8774 877A 8780 8786`, `0:88D0 88D5 88DA 88DF` | the running slot | the enemy loop: `ldx #$0F`, `dex`, `bpl` (`7:E624-E656`). Every level 1 routine keeps X in 0 to `$0F` to its end |
| `7:E891 E8D2 E8D5 E8DB E8DE E8F3 E911 E924 E92C EB46 EB4E EC64 EC69 EC88 EC8D ED80 EDA8 EDAE EDB3 EDB8` | the running slot | the same |
| `0:82EC`, `7:E793 E80B E81F E99F` (routine) | the running slot, `$83`, or a loop from `$0F` | the same; `7:E9E7`, `7:EA18`. `$83` is stored at `7:E62B` in the loop only |
| `7:EAD0`, `7:EE13 EE16 EE1C EE1F EE22 EE25 EE49`, `7:F318 F31D F322 F327` | a new slot | `7:EDCE`/`EDCA`: `$0F` or 6 down. With no free slot X is `$FF` and Z is clear; **by hand:** all 15 callers branch away on that. `7:EDD9` gives 0 to `$0F` |
| `6:B4C6 B4E5 B4F7 B4FC B587 B7FB B810 B83D B843 B84C` | a new bullet | **by hand:** the search `6:B569-B57B` tries A + 1 slots from X. (A, start) is (3; 0 or `$0A`), (5; 0 or `$0A`), (9; 0 or 6): `$0F` at most. After a failed search X can be `$10`, and all six callers branch away on that. The laser takes four from 0 or `$0A` (`6:B513-B539`) |
| `6:BA42 BA60 BB5A BB66 BB71 BB7A BB84 BB8D BC96 BCCC BCD5`, `6:BBF3 BBF6 BBFC BBFF BC02 BC05 BC08 BC0B` | the running bullet, or a new one | `cpx #$10` at `6:B95C`; all bullet routines keep X |
| `7:E3CF` | a bullet that hit | loop from `$0F` (`7:E353`). **By hand:** the laser's search `7:E3BB-E3C5` starts at 0 or `$0A`, which isn't above the bullet's own number `$08`, and stops there. When they are equal, the first test (`7:E3C0`) already ends it: `$0438,x` = 1 was tested at `7:E35A`, and nothing in `7:E3D8` stores it |
| `7:EDFE` | - | dead code |

**Other levels: 118 sites, INFERENCE.** The same run gave no index above `$0F`, except:
- three places where it didn't know X: `0:9E6F`, and `7:E793`, `7:E99F` when level 3's dragon calls them for a linked slot;
- one routine that hit the run's limit (`0:9C03`, level 3);
- `0:BCE7` (level 8), not covered.

`7:E79C E936 E93E` are dead.

**Row 3 (O5, O6): I would close it for level 1, given S.**

# 4. Banks

## 4.1 Which bank is mapped

**Claim:** at every instruction in `$8000-$BFFF`, the bank is the one that the code was assembled for. FACT by the walk, which carries the bank, `$07EC` and `$07ED` through every call from both vectors with any first bank: no place was entered with an unknown bank or with one whose bytes there are data (apart from section 0's eight). **It leaves out interrupts**; 4.3 and section 5 add them.

- The first byte of each bank is its own number (bank 7's too, at `$C000`), so `lda $8000` reads the bank.
- Every switch goes through `7:C142`, `lda $FFD0,y` / `sta $FFD0,y`: the bytes there are 0 to 7, so bus conflicts can't matter.
- 22 calls of `load_bank_number` (`7:C139`), each with a constant Y just before it, except `7:C9C0`: bits 0-2 of a table byte, and all 27 entries give 0, 2, 4, 5 or 6.
- Bank 7 is never selected. It can be mapped low only as the power-on bank, until the first full handler gets to `7:C094`; until then only `$8000` itself is read there.
- Pointer reads in shared code run with one bank each, except reads of bank 7's own tables and `7:C9D1-CA21`, where the caller picks the bank.

## 4.2 `$07EC` and `$07ED`

| Byte | Writers | Readers (= restores) |
|---|---|---|
| `$07EC` | `7:C13C` | `7:C146`, from `7:C1A3 C1B6` (always 0), `7:CA5B` (1, 3, 4, 5, 6), `7:E198 E1A3` (2, 3) |
| `$07ED` | `7:C152` | `7:C161`, from `7:C179` (`play_sound`), `7:C18D` (`init_APU_channels`) |

- Others that could hit them: `$0700,x` at X=`$EC/$ED` (section 2: at most `$66`), `$0702,x`, `$07C0,x` at `$2C/$2D` (at most `$1F`), `$07E2,x` at `$0A` (at most 3). The reset's clear stops at `$07DF`, so both keep old RAM; but each is written before its first use.
- No nesting of `load_bank_number` loses a value that is needed: in the walk, `7:C146` always finds the caller's bank.
- `play_sound` inside the sound code exists (`1:82BA 82C6 866F 86B3`), but only under `1:80D5`, never under `1:879B`. So `play_sound` never nests in itself in one thread.
- The lag handler uses `7:C13F`, not `7:C139`: `$07EC` stays. It keeps the interrupted bank on the stack.

## 4.3 The race in `init_APU_channels` (Lead 2): agrees, and one more caller

- `7:C183` calls `load_bank_1` and `local_previous_1_bank` without bit 7 of `$1B`. `play_sound` sets the bit before and clears it after (`7:C170`, `7:C180`).
- **What goes wrong:** a lag NMI after `sta $07ED` (`7:C152`), whose sound tick calls `play_sound`, runs `load_bank_1` itself with bank 1 mapped, so `$07ED`=1. The restore at `7:C161` then maps bank 1. The tick calls it for percussion in slot 3 (`1:82BA 82C6`), when slot 1 ends sound `$57` and `$0194` isn't 0 (`1:866F`), and when `$4A` ends in the noise slots (`1:86B3`). `$0194` is 0 in level 1 until routine 08 sets it (`7:D012`).
- **How long:** from the end of `7:C152` to the store that clears the slot's sound code at `1:8719`: **100 cycles** for slot 3 (59 to the loop, then 41), 76 for slot 1. The NMI needs `$1B`=1, so the frame must be overrunning, and the slot's counter must run out in that very tick.

| Call in level 1 | After it | Effect |
|---|---|---|
| `7:C051` reset | NMIs off | none |
| `7:C8A8` title, `7:CE4B` level start, `7:CFA3` continue | bank 7 code, then an explicit bank | none |
| `7:CF22` from `7:CF18` (game over) | end of the frame's logic; `7:C0A2` loads bank 1 | none |
| **`7:CF22` from `3:BF81`** (end sequence 02) | `rts` to **`3:BF84`** | with bank 1 mapped, the CPU finds `$FF` fill there (`1:BDE5-BFFF`) in place of `lda #$05`. INFERENCE: 41 times the undocumented `FF FF FF` (`isc $FFFF,x`), each adding 1 to zero page cell X-1 (for X=0 a write to ROM, which selects a bank); then one more across `$C000`, then the reset code from `$C002` on |
| **`7:E740`** (door destroyed) | the enemy loop goes on | the next slot below with a type under `$08`, or `$10-$12`, reads its table from bank 1 and jumps there. The next explicit bank is only at `7:C1D1` |

The other callers are not level 1: `7:DDEC` (indoor, so also in the demo of level 2), `0:A83F AD49 BD4C`, `4:BAD1`.

**Corrected 2026-12-26:** `7:DDEC` runs only when level 2's boss screen begins. No demo got there in any run. The race can't start there in a demo and would do no harm (`demo-hazards.md`, 2).

**Disagreement:** the first reading lists `b7:3236` (`7:CF22`) as harmless in level 1. That holds for one of its two callers.

Both harmful places run **after** the door was destroyed (`3:BF81` needs `$2C`=09 and `$2D`=2). So they are outside pass 1's claim.

**Row 4 (O9): I would close it up to the destruction, given S and T.** After it: open, 7.3.

# 5. The two handlers as interrupters

## 5.1 What each writes

**Lag handler** (`7:C0B6`; everything reached from it, `play_sound` included):

| | |
|---|---|
| RAM | `$E0 $E1`, `$E4-$EF`; `$0100-$0185` (sound arrays, slots 0 to 5; bases up to `$0180`, so `$0185` is the code's bound. With the game's sound data it is `$0181`: the only command that writes `$0180,x` occurs for slot 1 only, in level 1's music); `$07ED`; `$1B` |
| Net effect on `$1B` | none: `play_sound` sets bit 7 and clears it, and the handler plays sound only if the bit was clear |
| Stack | at most 24 bytes: 7 on entry and 17 more (static maximum over the call graph) |
| Registers | A, X, Y, P restored from the stack; the bank restored from its pushed number |
| Hardware | `$2000 $2001 $2005`, `$4000-$4005 $4008 $400C-$400F $4010-$4013 $4015`; reads `$2002` |
| Reads of the game's RAM | `$1B $20 $25 $FC-$FF`, `$0194` |

**Full handler:** may write all RAM the game uses. Statically at most 39 bytes of stack (7 and 32), for level 1's enemies as for all. So 63 with one lag handler on top, against 105 reserved. INFERENCE: the maximum takes paths that may exclude each other.

## 5.2 What is shared with interrupted code

| Cell | Who else uses it | Verdict |
|---|---|---|
| `$E0-$EF` | nothing outside sound code in any bank; the clears write 0 | safe |
| `$0100-$0185` | nothing outside sound code. The game's own page 1 bytes are `$0190-$0196` | safe |
| `$07ED` | `7:C14C`/`C15E`: under bit 7 in `play_sound`, **bare in `init_APU_channels`** | 4.3 |
| `$1B` | read, change, write in `play_sound` and `7:C090` | safe, no net change |
| `$FC $FD $FF`, `$0194` | the lag handler only reads them | a wrong scroll for a frame at worst |
| `$2005 $2006 $2000` | game code writes `$2006`/`$2007` only between `clear_ppu` and `7:C0E7`, with NMIs off, and in the handler's head | safe |

`$00-$17`, `$F3`, `$F7` and `$07EC` are not touched. Agrees with the first reading.

## 5.3 Every kind of place

| Interrupted place | `$1B` | Handler | Live there | Disturbed? |
|---|---|---|---|---|
| `forever_loop` `7:C057-C05D` | 0 | full | A, carry | no; `$1A` moves on between `lda` and `adc`, which only changes the random number |
| End of reset, `7:C0F2-C0F6` | 0 | full | A, one return address | no |
| Head of the handler, `7:C060-C08F` | 0 | (full) | - | needs T; `$2002` is read at `7:C066 C0F7 C104`, and no VBlank begins between that and the stores at `7:CC25 C113` (5.4), so turning NMIs on there starts nothing |
| Frame's own sound, `7:C097` | 1 | lag **with sound** | `$0120-$0123`, `$E0-$E7`, A X Y | it would be, but T excludes it (5.4) |
| Pads, game logic | 1 | lag | `$00-$17`, registers, bank, `$07EC` | no |
| A bank switch, between any two instructions of `7:C139-C145` | 1 | lag | A = old bank, or Y and A = new bank | no: the bank is read back and restored, registers too |
| `play_sound`, `7:C173-C17B` and `1:879B` | `$81` | lag **without sound** | `$E8-$ED`, `$0122`, `$07ED` | no |
| `play_sound`, first and last three instructions | 1, `$81` | lag | A = copy of `$1B` | no |
| `init_APU_channels` | 1 | lag with sound | `$07ED` | **yes**, 4.3 |
| Graphics loading, `7:C9A3-CA5B` | 1 | none, NMIs off; at `7:C0EF` one may come at once | as game logic | no |
| Sprites, `1:AE9D` | 1 | lag | `$00-$0D`, `$35`, `$0200-$02FF` | no |
| `7:C0AB-C0AD` | 1 | lag | A = 0 | no |
| **Pull sequence** | 0 | **full** | next table | no |
| Lag handler's own pulls, or its body | not 0 | lag | the same, and the sound cells of `7:C097` | needs two NMIs within one lag handler: T excludes it |

**The pull sequence.** After `sta $1B`, an NMI edge is taken before one of seven instructions. The edges that lead there span 23 cycles, by the poll points from `lda #$00` to `plp`. An edge during `rti` is taken after it, and doesn't nest.

| Taken before | Bytes that the suspended handler leaves on the stack | Live in registers |
|---|---|---|
| `C0AF pla` | 7 | nothing |
| `C0B0 tay` | 6 | A = old Y |
| `C0B1 pla` | 6 | Y |
| `C0B2 tax` | 5 | Y, A = old X |
| `C0B3 pla` | 5 | Y, X |
| `C0B4 plp` | 4 | Y, X, A |
| `C0B5 rti` | 3 | Y, X, A, P |

- The nested handler saves and restores all four and the stack above its own part. The suspended one reads **no RAM** any more: no `$07EC`, no `$1B`, no bank. So a nested frame may change everything, and only the stack counts. Agrees.
- By induction the same holds at every depth: each suspended handler is in this sequence, since `$1B`=0 nowhere else but in the loop and in the two rows that T or the reset covers.
- What fails with depth is S: pushes below `$0197` first hit `$0190-$0196`, then the sound arrays, which every sound tick rewrites. That is step B's subject, not read here.

## 5.4 Assumption T

`7:C097` and `7:C0CE` run sound with `$1B`≠0 and bit 7 clear. A lag NMI there would run the same code again and overwrite `$0120`, `$0123` and `$E0-$E7` under it. The code has no guard; only time prevents it. The first reading doesn't list this.

**Claim: T holds, given S and P, for level 1 play and the text screens.** Where a demo of level 2 or 3 runs, it also needs 7.6: a count of 0 in the buffer would make the drain longer than a frame. By induction over the NMIs: if T held so far, the sound data is well-formed, and the bounds below apply to the next handler.

**The least distance between two NMI edges is 27,506 cycles.**
- An edge comes when VBlank begins with bit 7 of `$2000` set, or when a store sets bit 7 while the VBlank flag is up.
- Only three stores can set bit 7: `7:CC25`, `7:C113` and `7:C0EF` (`7:C11F` writes 0; `7:CC8F` has it clear always; `7:CBF1 CC51` have it clear for header bytes 1 to 3, by `7:CBC6-CBC8` = `00 04 00`, and all writers of play and text store 1 or 2). Before the first two, the same handler has read `$2002` (`7:C066`, `7:C104`), and fewer than 27,497 cycles pass from that read to the store (table below), so no VBlank begins in between and the flag is down. `7:C0EF` doesn't read it.
- So an edge can be late only at `7:C0EF`, and by less than a VBlank: 20 lines, 2,273.3 cycles. The next one comes with the next VBlank, 29,780 or 29,781 cycles after the last VBlank began: at least 29,780 - 2,274 = 27,506 later.
- The handler starts at most one instruction after its edge. I take off 9 cycles for that: **27,497** remain.

**The longest handler parts,** by adding up cycles over all branches (page crossings included; an unknown value takes both sides):

| Part | Cycles at most | Basis |
|---|---:|---|
| One sound tick, by slot 0 to 5 | 2,066, 2,120, 1,053, 1,444, 748, 1,518 | below |
| `handle_sound_slots`, all six slots and its own work | 9,429 | the slots' sum is 8,949 |
| **Lag handler**, interrupt to `rti` | **9,610** | 174 + 6 + 9,429 + rounding of branches |
| Full handler, interrupt to the end of `7:C097`, without buffer and sprite DMA | 10,170 | 32 palette bytes (541) included |
| Sprite DMA | 514 | |
| Buffer | 6,950 for a buffer in which no byte is read twice (no count of 0); 1,600 for level 1 play's `$66` bytes | 15 a byte in tile format, at most 27 in text format. A count of 0 means 256 (`7:CC60-CC7C`) |
| Samples | 350 | 4 for each byte played (one in 432 cycles) and each start. `docs/plan.md`, E3, has at most 305 a frame plus 4 a start |

| | Longest | Room up to 27,497 |
|---|---:|---:|
| Lag handler | 9,960 | **17,500** |
| Full handler to the end of its sound call, any buffer without a zero count | 17,984 | **9,500** |
| The same in level 1 play | 12,634 | 14,800 |

So no NMI comes in the head, in the frame's sound call or in a lag handler. If the drain of the buffer ever hung (section 2), NMIs would stay off, and T would hold too.

**How the slot numbers were found.** A slot reads its stream until it has played a note or ended. A script started from every entry of the sound table (`1:8710`; codes 1 to `$59`, slots 0 to 5) and followed each stream to every place where a tick can begin: 8,889 places over the six slots, loops and calls of the data included. For each place it took the longest path through the real code, `play_sound` within the tick included. Known were the stream, the slot, and flag bits 0 and 3; everything else (volumes, counters, other slots, pause) was open.
- Facts it uses, all read: `$015A,x` is 0 to 4 (`1:8560` stores only below 5); the length loops take a low nibble; the envelope command `$FE` jumps back to a plain byte in all 54 tables.
- **Check against `docs/research/frame-work.md`**, whose model was fitted to runs of the core: the same script gives its 252 for a silent call, 174 for the rest of the lag handler and 152 with bit 7 set. The heaviest call seen there took 4,903.
- INFERENCE remains in one respect: the numbers for the slots come from one script. The second reader checked the argument, the sums and the lag handler outside its sound call by hand, but not these numbers.

**If T failed** (INFERENCE by reading): in the head, a whole frame would run nested and the outer one after it, at the price of 7 or more stack bytes. In a sound call, the outer tick would go on with the inner one's slot and pointer and read notes from the wrong place; I haven't shown what it could then store.

**Row 5 (O8): I would close it for level 1 play and the text screens given S (T follows), except for `init_APU_channels`.** For the demos of levels 2 and 3 it also needs 7.6.

# 6. `$E740` and the stores of `$3B`

## 6.1 Ways to `$E740`

The bytes `40 E7` occur six times: tables of the door (`0:8BCD`), of level 2/4's eye (`0:8E6F`), level 3's mouth (`0:9922`) and level 7's door (`0:B209`); the `jmp` at `0:A03C` (the gemini boss of level 4, type `$1C` in the table of levels 2 and 4); and picture data (`2:9E19`). `7:E73F` is an `rts`, so nothing falls into it.

**Claim (Lemma A in level 1):** at `$E740`, X is the slot of the door: type `$11`, routine 3, HP 0.

| Step | Why | Places |
|---|---|---|
| Only `7:E678` leads there in level 1 | 3.3 | - |
| Type `$11`, routine 3 is the only pair | 3.3: no other table has the entry, and no routine leaves its table | `7:E6CA`, `0:8BC9` |
| Type `$11` comes from one place | one triple in the data, screen `$0B`, offset `$B0`, odd, so it is never dropped: with no free slot it takes a slot of type 1, or slot 0 | `2:B471-B478`, `7:EDD9` |
| Slot | any: the highest free one, 15 down | `7:EDCE` |
| Routine 3 is only set by `set_destroyed_enemy_routine` | routine 1 leads to 2, routine 2 to 2 or 0 | `7:E99F` |
| It is called with HP 0 | its two callers in level 1 are below | |
| HP stays 0 until the next frame's dispatch | the stores to `$0578` are `7:E2E5` (0), `7:E3ED`, `7:EE81` (new enemy in a free slot), `0:8274 828A` (pill box, own slot) | - |

| Caller of `7:E974` | HP | In level 1 |
|---|---|---|
| `7:E942`, from `7:E3F4` (bullet) | 0, just stored at `7:E3ED` | **the only way**: 32 hits, HP `$20` at `7:EEE5` |
| `7:E942`, from `7:E2E8` (barrier) | 0, just stored at `7:E2E5` | needs `$B0`, whose only non-zero store is `7:E320`, for item 5 |
| `7:EA05`, from `7:E30D` (falcon) | **not 0** | needs an item 6 or 7 |
| `7:EA05`, from `7:E748` | any | after `$E740` itself, so not first |

- Items get their number from the box or capsule (`0:82DF`, attribute and 7). Level 1's data has 0, 1, 2, 3 and 4. So neither barrier nor falcon exists there. Agrees.
- **For Lemma A this means:** "HP 0" holds because of level 1's data, not because of the code. If the statement ever covers a level with a falcon, HP 0 is wrong there.
- After routine 3 the slot goes to 4 in the same call. A second hit can't set 3 again (3 is below 4, `7:E99D`).

## 6.2 Ways to the stores of `$3B`

| Store | Reached from | Condition |
|---|---|---|
| `7:EAF3` (1) | `7:E745`; `0:A8DB AD4E BD51` | 6.1; the last three belong to levels 5, 6, 8, and in level 1 need types `$2E $34 $45` (3.3) |
| `3:BE30` (`$81`), `3:BF7A` (2) | `7:C233`, called from `7:D01F` only | `$2C`=09 |
| `7:CE65`, `7:CF14` (0) | level start, game over | - |

`$2C`=09 comes from `7:D01C` in routine 08, and 08 from `7:CF25`, which needs `$3B` not 0. Agrees.

## 6.3 Reads of the changed bytes (trap image)

Assumed change: 3 bytes at `$E740-$E742`, and new code somewhere in `$F612-$FBFF`.

| Kind of read | `$E740-$E742` | `$F612-$FBFF` (all `$FF` today) |
|---|---|---|
| Fetch | `7:E678` as above; `jmp` at `0:A03C` | none |
| `abs,x`/`abs,y` whose 256 bytes cover it | `7:E663 E668` (Y ≤ `$1E`: up to `$E6C7`), `7:E68D E692` (Y ≤ `$0E`) | `7:F58F F594` (`$F5AC,y`, Y = 2 × `$0F`, which is 0, 1 or 2: `$F5B1` at most) |
| Pointers | enemy type table (`$80`),y: only types `$4C` and `$4D`. Enemy tables (`$02`),y: types `$09`/`$0D` with routine 7 or 8 (their pointer is `$E732`; in no level 1 slot) | none found |
| Pointers past a table | types `$46`, `$09`, `$0D` read `$E746` (3.3), which isn't changed | - |
| Sample DMA | samples are `$FC00-$FC50` and `$FCC0-$FF10` (`1:88DB`; percussion numbers 0 to 5 in all sound data, so `$5A` and `$5B`) | not touched |
| Bank 7 at `$8000` | mirror `$A740`: never read (4.1) | never read |
| Power-on, RESET | - | - |

So the first read of a changed byte is the opcode fetch at `$E740`. For `7:F58F`: `$0F` is set at `0:8F4D` (1), `0:A076` (1), `7:F2A4` (1), `7:F453` (0 or 1) and `7:F4D2` (2), right before each of the ways to it, in all levels.

**Row 6: I would close it for level 1, given S** (and T, for the row on samples: it needs sound data that is read in order).

# 7. Not closed

| # | What | Why | What would close it |
|---|---|---|---|
| 7.1 | **S, the stack** | every row rests on it, and nothing in the code bounds nesting | step B, E4 |
| 7.2 | **T:** shown in 5.4 for level 1 play and text screens, the sound part by one script | for a proof it needs the checker, or a second count of the slots | `min_until_tick` at these places in the lifted machine: the bounds leave 9,500 cycles |
| 7.3 | **Lead 2 after the door's destruction**, `7:E740` and `3:BF81` | I didn't follow the jumps into bank 1. At `3:BF84`, X decides which zero page cell gets +41: X = `$19 $1D $2D $2E $31 $3C` would be a flag | only needed for Lemma C and for play after the destruction |
| 7.4 | Dispatches `2:B2A6`, `2:B301` (`$BC,x`), `4:B8BB`, `4:B946` | not level 1. The first two do run in the demo of level 2, as does `7:DDEC` | bound `$BC` in the indoor code. **Corrected 2026-12-26:** the demo of level 2 runs `2:B2A6`; `2:B301` and `7:DDEC` need the boss screen, which no demo reached in any run. The bounds for `$BC` are in `demo-hazards.md`, 6.1 |
| 7.5 | Enemy routines of levels 4 to 8 past the end of their tables | not run: only the common types and levels 1 to 3 | the same script, if those levels ever count |
| 7.6 | `$21` in other levels: `7:C6F8` takes its row count from the low 3 bits of a table byte. **0 would mean 256 rows**, which wraps the whole page, `$07EC` and `$07ED` included. A count of 0 in the buffer also breaks T (5.4) | I didn't collect the numbers that callers pass. No level 1 enemy uses it; the demo of level 2 may | list the callers of `7:EC08/EC0A` and `7:C1A6` with their numbers. **Closed 2026-12-26 for levels 1 to 3:** no caller can pass a number that gives 0, and the buffer stays within `$66` bytes (`demo-hazards.md`, 3) |
| 7.7 | The demo's end with tile data in the buffer (section 2) | a hang at most | a replay that watches `$23` and `$0700` |
| 7.8 | Indexes of the enemy and bullet arrays outside level 1 (3.4): five places | the script didn't know them, or stopped | read `0:9C03-9E6F` and `0:BCB4-BCE7` |

**Tie to the tool.** For `tools/writers` to count as the third witness, these are the places where it should have to state a basis: the save and restore cells of 1.4 and 1.5 (`$10 $11 $17 $02 $83 $0448`), `cpx $02` at `7:D0C3`, `$0120` in bank 1, and Y at `7:C9C0`.

# 8. Agreement with the first reading

| Subject | Verdict |
|---|---|
| Direct stores, `(zp),y`, clears, zero page groups | agree |
| Its missing 229 sites | found: 222 `zp,x` and 7 `abs,y` with a zero page base |
| Player index | agree; `$FF` added (1.4) |
| `$0700` | agree: `$66`, same bytes for each writer, `$0801` |
| Dispatch table | agree in all rows that I checked |
| Types `$13` and above | agree on `$13`; six more, and accidental ones, `$09` and `$0D` among them (3.3) |
| Bank race | agree on the mechanism; window 100 cycles; **disagree on `7:CF22`** |
| Lag handler's writes | agree; `$1B` was missing there; `$0181` is right for the game's sound data, `$0185` is the code's bound |
| Pull sequence | agree |
| Reentry of the frame's own sound call | not in the first reading (T) |
| Door, items, HP | agree |

The first reading, `survey-risky-code.md`, has since been corrected, so its current text no longer has the points on which this file disagrees.

# 9. What changed after the review

Each point was checked against the bytes before it went in.

| Section | Change |
|---|---|
| 0 | three more branches that are always taken; three pieces of data among the 14,615 |
| 0, 5.3, 5.4 | T now covers the lag handler too. It was an open assumption; now it has a bound for level 1 play and the text screens: 9,500 cycles of room at least |
| 2 | Row 2 names S and T; `7:C9C6` also writes `$21` |
| 3.3 | `$80/$81` are also cleared; type `$12` holds 6 within a call; accidental ways to `$EAEA` |
| 3.4 | new: the indexes of all stores that could hit a type |
| 4.3 | the race has more triggers than percussion; what `$FF` fill does; the callers of other levels |
| 6.1 | gemini is level 4's boss, not level 6's |
| 6.3 | `$0F` before `7:F58F` read at all places; Row 6 names T |

Sections 3.4 and 5.4 were read in a second look, which corrected the first search pair and the reason for the laser's search (3.4), and limited 5.4 to buffers without a zero count.

Not recomputed by the second reader: the walk's 14,513 places and the banks at each call (4.1, 4.2), the stack maxima 24 and 39, the byte counts of the buffer's writers, and in 5.4 the maxima of the sound slots, the 8,889 places and the envelope tables.
