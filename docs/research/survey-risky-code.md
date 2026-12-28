Reviewed by fable on 2026-12-25; read at nes-contra-us `687d651c`

# Survey: the risky places in Contra's code, for the level 1 boss wall

I read the source, `contra.cfg`'s results in `contra.dbg`, and nothing else; no build, run or trace. What is marked TESTED was added later from other files, which are named. The corrections of the review are in the text; the last section lists them. "Plan" is `docs/plan.md`, "section 4 of the old plan" is that of `docs/original-plan.md`. Lines and code are FACT by reading unless marked INFERENCE. `b7:NNN` means `nes-contra-us/src/bank7.asm:NNN`, and so on. Addresses come from `contra.dbg`, `ram.asm`, or the author's address comments.

# Summary
- **The state machine in section 4 of the old plan is right.** Additions are in 1.4.
- **I found no software route to a skip by reading.** Nothing in level 1 advances on player position, only on `$3B` or `$2C`.
- **Every zero page indexed store has an index that is bounded by its code.** The dangerous ones are listed in 2.2 with the index that would hit each flag.
- **Two things the old plan lacks** (both are in `docs/plan.md` now): a store near `$07C0` can reach zero page through the RAM mirror (2.3), and `init_APU_channels` has an unguarded bank race (5.4).
- **The only thing with no bound in the code is NMI nesting** (5.5). Nestings do chain: ten deep by buttons alone, 45 bytes (TESTED). From 96 bytes on, `exe_soldier_generation` breaks a return address.

# 1. State machine and direct stores

## 1.1 The intended path, checked

| Step | Where |
|---|---|
| Door routine 3 = `boss_defeated_routine` `$E740` | table b0:2183 (`$8BC9`), entry b0:2186; code b7:7566-7570 |
| Calls `init_APU_channels`, then `level_boss_defeated` with A=`$57`, then `destroy_all_enemies`, then falls into `enemy_routine_init_explosion` | b7:7567-7574 |
| `level_boss_defeated` `$EAEA`: play sound, `$2A`=FF, `$3B`=01 | b7:8384-8389 |
| `level_routine_04` `$CEE3`: if not paused and `$3B`≠0, `$2C`=08 and `$2D`=0 | b7:3184-3189, 3238-3244 |
| `level_routine_08` `$CFEA`: wait while `$2A`=FF, then count `$2A/$2B` down, then need at least one player with state 1 and not game over; `inc $2C` | b7:3366-3401 |
| The door's last routine sets `$2A`=`$30`, `$2B`=0 | b0:2206 ff., `set_delay_remove_enemy` b7:8393 |
| `level_routine_09` `$D01F`: sequence 00 waits until no player jumps, `$3B`=81; 01 walks; 02 sets `$3B`=02 each frame, then `$2C`=05 | b7:3407; b3:1235, 1270, 1314, 1539, 1544 |
| `level_routine_05` `$CF2E`: clears `$40-$EF` and `$0300-$06FF`, tests `$3B`, zero = game over, else `inc $30`, `$2C`=0 | b7:3248-3284 |

## 1.2 Call sites of `level_boss_defeated`
- b7:7569, b0:7029 (boss UFO), b0:7793 (giant robot), b0:10485 (heart). No others.
- `boss_defeated_routine` itself is reached from tables at b0:2186 (door), 2671 (level 2 eye), 4506 (level 3 mouth), 8583 (level 7 door), and `jmp` at b0:5672 (gemini, level 4).
- **In level 1, Lemma A has to exclude every type from `$13` up,** because all of them read a table that isn't theirs. Seven of them lead to a boss's end through a real table: `$13` (routine 5), `$28` (6), `$3C` (4) reach `$E740`; `$1F` (5) reaches the `jmp` at `0:A03C`; `$2E` (12), `$34` (7), `$45` (4) reach `jsr level_boss_defeated` at `0:A8DB`, `0:AD4E`, `0:BD51`. No writer in level 1 produces such a type (6.1).

## 1.3 Every direct store

| Address | Line | Label | Value and condition |
|---|---|---|---|
| `$18` | b7:236 | `reset_vector` | 0 |
| | b7:881 | `increment_game_routine` | `inc`; from routines 00 (b7:735, through b7:877), 01 (b7:801), 03 (b7:842, timers done), 04 (b7:861), and level 8's end (b7:3269) |
| | b7:893 | `set_game_routine_index_to_a` | 0 (b7:822 demo over; `reset_game_routine`, END or no continues), 3 (b7:1065 Start), 1 (b7:1087 demo stopped) |
| | b4:545 | `game_end_routine_05` | `dec`, 6→5, after the credits |
| `$1C` | b7:830 | `game_routine_03` | 0, first frame |
| | b7:1157 | `reset_players_score` | 0; new game or CONTINUE |
| | b7:2033 | `load_intro_graphics` | 1 |
| `$2C` | b7:3105 | `inc_level_routine_index` | `inc`; 00→01, 01→02 (3127), 03→04 (3180), 05→06 (3305) |
| | b7:3153 | `level_routine_02` | `inc`, 02→03 |
| | b7:3242 | `set_a_as_current_level_routine` `$CF27` | 0A (3224), 05 (3230; b3:1544), 08 (3239), 07 (3309) |
| | b7:3283 | `level_routine_05_exit` | 0 |
| | b7:3328 | `level_routine_06` | 0, CONTINUE |
| | b7:3401 | `level_routine_08` | `inc`, 08→09 |
| `$2D` | b7:3244, 3284 | as above | 0 |
| | b3:1314 | `set_delay_adv_routine` | `inc`, 0→1→2 |
| | b4:256, 368 | ending scenes | `inc`, only `$18`=06 |
| `$30` | b7:1134 | `set_next_demo_level` | 0-2, demo only |
| | b7:3265 | `level_routine_05` | `inc`, only if `$3B`≠0 |
| | b7:3272 | `level_routine_05` | 9 if ≥8 |
| | b4:135, 544 | ending | 8, 0 |
| `$3B` | b7:3070 | `level_routine_00` | 0 |
| | b7:3228 | `set_to_level_routine_05` | 0 |
| | b7:8389 | `level_boss_defeated` | 1 |
| | b3:1270, 1539 | end sequence | 81, 02 |

Banks 0, 1, 2, 5 and 6 have none. By number, the only literal direct store in `$18-$3F` is `$1E` (b7:3115, 3119).

## 1.4 Corrections and additions to section 4 of the old plan
- The `$3B` table omits the clears: b7:448 (reset) and b7:1208 with X from `$28` (`clear_memory_3`). Both write 0.
- `$2C`=08 with `$3B`=0 does advance. Routine 08 tests only `$2A` (b7:3374-3375), and it is 0 during play: `level_routine_02` goes on only when both `$2A` and `$2B` are 0 (b7:3134-3135, 900-908), and after that a level stores to them only at b7:8387, 8394 and 8396, all at a boss's end. So it moves on as soon as a player is in state 1.
- `$1C` 1→0 with a stale `$30` is not a hole: `$18`=05 is reached through `game_routine_04`, which runs `clear_memory_3` (b7:860, 1144), or through `game_end_routine_05`, which stores `$30`=0 one line earlier (b4:544-545).
- CONTINUE keeps `$30` (b7:3319-3328), as intended.
- If both players are game over, `$2C`=0A keeps running enemy logic for `$60` frames (b7:3417). The door can still die there, but b7:3228 zeroes `$3B` before routine 05. No skip.

# 2. Indexed stores

## 2.1 Indexed stores with a base in `$00-$3D`

| Store | Line | Index source | Bound | Certain? |
|---|---|---|---|---|
| `sta $04,x` | b7:975 | loop X=1..0 | 1 | yes |
| `sta $00,x` | b7:1208 | X from caller up to `$EF` | writes `$28-$EF` or `$40-$EF` | yes; callers b7:1120, 1144, 2025 (`$28`), 3257 (`$40`) |
| `sta $00,x`, `inc $01,x` | b7:2003, 2005 | constant X: 0 (b7:2304, 2352, 2399), `$6E` (2877), `$6C` (2880), `$43` (b4:515) | pointers at `$00`, `$43`, `$6C`, `$6E` | yes |
| `sta $00,x`, `dec $01,x` | b7:2015, 2017 | dead code | - | yes |
| `sta P1_NUM_LIVES,x` | b7:1174 | X=`PLAYER_MODE`..0 | 1 | yes, `$22` is only 0/1 (b7:1068 ff.) |
| `sta EXTRA_LIFE_SCORE_LOW,y`, `HIGH,y` (`$3C`,`$3D`) | b7:1295, 1305, 1308 | Y = 2 × player | 2 | yes, given player 0/1. Absolute,y (`99 3C 00` at `7:C4E8`), so it doesn't wrap inside zero page: no Y reaches a flag |
| `inc`/`sta P1_NUM_LIVES,x` | b7:1310, 1317 | X=`$02`= player | 1 | yes, see below |
| `sta P1_NUM_LIVES,y` | b7:4001 | Y = X eor 1, X in 0/1 | 1 | yes |
| `sta P1_GAME_OVER_STATUS,x` | b7:4004, 5160 | player loop | 1 | yes |
| `dec P1_NUM_LIVES,x` | b7:5155 | player loop | 1 | yes |

The player number in `add_player_score` comes from `$17` or X. `$17` is `PLAYER_BULLET_OWNER` (written by b6:628 from the player index `$11`, and set to 0 by `clear_bullet_values`, b6:1730) or the X of the collision loop (b7:6695, 1..0).

## 2.2 What a wrong index would do
These are the worst stores in the game if a bound ever failed:

| Store | Index | Effect |
|---|---|---|
| `inc $32,x` (b7:1310) | 9 | `$3B` becomes non-zero: **level end** |
| same | `$FE` | `inc $30` |
| `sta $38,x` with A=1 (b7:5160) | 3 | `$3B`=1: **level end** |
| `dec $32,x` (b7:5155) | `$FA` / `$FE` | `$2C` / `$30` minus 1 |

## 2.3 Bases that can wrap to `$18-$3B`
**Zero page bases `$40-$FF`** need an index of at least `$118 - base`, so `$19` (base `$FF`) to `$D8` (base `$40`).

| Group | Index | Lines |
|---|---|---|
| Player pairs `$90-$DB`, `$F1`, `$F5`, `$F9` | player loop, 0/1; `$11` or its copy in bank 6. At `7:D467 D480 D486 D48A` also `$FF`, if `player_state_routine_03` leaves its loop at the end (b7:3971-3973): that hits `$AD $AF $CD $D3`, no flag. It needs player state 3, which only the end of an indoor level sets (`3:BEE7`) | b7:1000-1002, 4003-4700, 5006-5381, 6818, 6832, 6920, 6945; b2:926-1383; b3:1356-1562; b6:332, 440, 464, 474, 625 |
| Demo `$5A-$5F`, `$F1`, `$F5` | X=1..0 | b5:130-171 |
| Level header `$40,x` | 0..`$1F`, `cpx #$20` | b7:3095 |
| Alternate palette `$49,x` | 0..`$0E` | b7:3480 |
| Boss pointers `$42,y` | 0..5, indoor levels only | b7:5807 |

All certain by reading. None in bank 0, 1 or 4.

**Absolute bases, through the RAM mirror (missing from the plan).** `$0800-$08FF` is zero page again, so base + `$FF` ≥ `$0818` can reach the flags. That means bases of `$0719` and up:

| Store | Index needed | Actual bound |
|---|---|---|
| `PALETTE_CPU_BUFFER,x` (`$07C0`), `load_palettes_color_to_cpu` b7:3492 ff. | `$58-$7B` | `$10` or `$20`. Exit is `cpx $02` **equality**, tested every 4 bytes; `$02` holds only those two constants |
| `PLAYER_1_SCORE_LOW/HIGH` (`$07E2/3`), b7:1154, 1260-1268 | `$36-$59` | 3 / 2 |
| `prg_rom_banks,y` (`$FFD0`), b7:475 | `$48-$6B`, wraps at 16 bits | 0-7, constants or a value read from `$8000` |

- The `$FFD0` case is harmless even if it wraps: it stores back the byte it just loaded from the same address (b7:474-475).
- `CPU_GRAPHICS_BUFFER,x` (`$0700`) stops at `$07FF`. The `+2,x` form reaches `$0801` at most, that is `$00/$01`. **It cannot reach the flags.**

## 2.4 The hopeless mass
| Rule | Covers | Why safe |
|---|---|---|
| Base + `$FF` < `$0800` and base ≥ `$0100` | sprites and OAM `$0200-$0367`, bullets `$0368-$04B7`, enemies `$04B8-$05F7`, super-tiles `$0600`, collision `$0680`, sound `$0100-$0185`, `$0193` | Absolute,x does not wrap within a page. Holds for **any** index, so no bound is needed |
| `$4000,x` and APU names | bank 1 | Reaches `$40FF` at most. For X=`$14`/`$16` it would hit OAMDMA/`$4016`; X is 0, 4, 8 or `$0C` |

Side effects that remain possible for a wild index: sound arrays reach the stack (`$0197-$01FF`); `$0680,y` reaches `$077F`.

# 3. The three `sta (zp),y`, the clears, the `$0700` buffer

## 3.1 The stores
| Line | Pointer | Range | Bounded? |
|---|---|---|---|
| b7:448 `clear_memory` `$C126` | `$01`=A, `$00`=0 | `$0000-$01BF`, then `$0200-$07DF` | yes, constants, reset only |
| b7:1223 | `$01`=3..6, `$00`=0 | `$0300-$06FF`, `cpx $01` with X=7 | yes |
| b7:2981 `animate_indoor_fence` | `$13`=7, `$12`=`$21`+5 | 64 bytes from `$0700+$12` | yes, and **indoor only**: `handle_scroll` b7:5588 sends outdoor levels elsewhere |

A lagging NMI cannot disturb these pointers: its code uses only `$E0-$EF` (5.3).

## 3.2 `$21` in level 1 play
- Each full NMI drains the buffer and zeroes `$21` before game logic (`@reset_graphics_buffer`, b7:2666 ff.). `write_0_to_cpu_graphics_buffer` appends the terminator at the frame's end.

| Writer, in frame order | Guard | Bytes |
|---|---|---|
| `load_column_of_tiles_to_cpu_buffer` b7:5902 | **none** | 33 |
| `write_col_attribute_to_cpu_memory` b7:6095 | **none** | 24 |
| `update_nametable_supertile` b7:1351 (all level 1 enemies) | `$21` < `$40` (1354) | 27, 33 with palette, 38 at most |
| `update_nametable_tiles` b7:1648 | `$21` < `$50` (1651) | 37 at most; not used by level 1's enemies |
| `set_alt_graphics_cpu_buffer` b7:2845 | `$21` < `$10` (2847) | 37 |
| `write_text_palette_to_mem` b7:2580 | **none** | string length |

- INFERENCE: level 1 scrolls 1 pixel per frame, so a frame has a column **or** attributes, never both (the reasons are in `second-reading.md`, section 2). `level_routine_03` draws both: `$39`.
- **INFERENCE (arithmetic):** the largest `$21` in play is `$3F`+38 = `$65`, plus the terminator, `$66`. Text screens stay below about `$48`.
- The guards return carry set, and callers retry next frame.

## 3.3 What lies behind
`$0750-$07BF` unused; `$07C0-$07DF` palettes; `$07E0-$07E5` scores; `$07EC` `PREVIOUS_ROM_BANK`; `$07ED` `PREVIOUS_ROM_BANK_1`; `$07F0-$07FF` marker. An overflow would need `$21` ≥ `$EC` to corrupt a bank variable, then wraps to `$0700`.

- **INFERENCE, worth a test:** b7:822 (demo over) sets the buffer mode to 0 without clearing `$0700`. If that frame wrote tile data, the next NMI parses it in text format, which ends only at `$FF`. That could loop with NMIs off. It hangs or draws garbage; it writes no RAM flag.

# 4. Dispatches

| Dispatch | Index | Entries | Values reached | Past the end |
|---|---|---|---|---|
| b7:701 game routines `$C24D` | `$18` | 7 | 0-6 | code of `game_routine_00` |
| b7:3036 level routines `$CE35` | `$2C` | 11 | 0-`$0A` | code of `level_routine_00` (`$CE4B`) |
| b7:4135 player state | `$90,x` | 4 | 0-2 in level 1 | `level_spawn_position_index` bytes: state 4 → `$0100` |
| b7:10089 bullet speed | `$06` and 7 | 9 | 0-7 | cannot |
| b3:1235 end sequence | `$2D` | 3 | 0-2 | code |
| b3:1329 end walk | `$30` | 8 | 0 | code |
| b2:1707 soldier generator | `$79` | 3 | 0-2, second `inc` guarded by `cmp #$02` | code of `soldier_generation_00` |
| b2:1291, 1368 indoor sprites | `$BC,x` | - | not level 1 | - |
| b6:385 fire weapon | weapon and `$0F` | 10 | 0-4 | code |
| b4:120, 212 ending | `$19`, `$2D` | 6, 3 | not level 1 | code |
| b1:543 `jmp ($E4)` | sound byte and `$30` | 4 | exactly 4 | cannot |
| b1:930 `jmp ($E4)` | sound slot | 7 | 0-5 | `sound_cmd_ptr_tbl` |
| b6:1299 `jmp ($0008)` | `$0388,x` and `$0F`, then `$0438,x` | 6 (12), then 3 | 1-5, then 0-2 | next bullet type's table |
| b7:7410 `jmp ($0004)` | `ENEMY_TYPE`, then `ENEMY_ROUTINE` | see below | see below | see below |

`run_routine_from_tbl_below` (`$C857`, b7:1918) does `asl` with no check, so an index with bit 7 set wraps.

**Enemy dispatch in level 1** (`exe_enemy_routine` `$E659`, b7:7390):
- Types `$00-$0F` use a 16-entry table. Types from `$10` use `($80),y`: level 1 has 3 entries at `$E6C8` (b7:7470).
- **Type `$13` in level 1 reads `$E6CE`, the level 2/4 table**: boss eye, whose routine 5 is `boss_defeated_routine` (b0:2671). Type `$13` or higher in a slot is therefore a second gate for Lemma A.
- Six more types end a boss in level 1 the same way: `$28` routine 6 and `$3C` routine 4 reach `$E740`; `$1F` routine 5 reaches `boss_gemini_routine_04`; `$2E` routine 12, `$34` routine 7 and `$45` routine 4 reach `level_boss_defeated`. Other types from `$13` up can hit such an address by accident, behind or outside a real table: `$46` routine 8 lands on `$EAEA` itself, because the pointer falls on the `jsr` at `$E745`. For types `$13-$7F`, 26 of the 109 table pointers lie in RAM.
- Pointers are stored minus 2, so routine 0 would read the word before the table. `exe_all_enemy_routine` skips routine 0.

| Type | Entries | Past the end |
|---|---|---|
| 00 item | 3 | code of `weapon_item_routine_00` |
| 01 bullet | 4 | code |
| 02 pill box | 11 | code |
| 03 capsule | 3 | code |
| 04 gun | 10 | code |
| 05 soldier | 11 | code |
| 06 sniper | 9 | code |
| 07 turret | 9 | code |
| 10 bomb turret | 6 | code |
| 11 door | 7 | code of `boss_wall_plated_door_routine_00` |
| 12 bridge | 5 | code |

I followed the level 1 routines to their ends: each ends in `remove_enemy` or loops back to a constant index. FACT by reading, not proven.

# 5. NMI

## 5.1 Full handler, `nmi_start` `$C060` (b7:294)
1. `php`, push A, X, Y; read `$2002` (clears the VBlank flag).
2. `$1B`≠0 → lag handler (5.3).
3. `clear_ppu` writes `$2000`=0, so **NMIs are off** until the end of step 4. OAM DMA.
4. Palettes, then the `$0700` buffer. Its exit writes the value of `$FF` (`PPUCTRL_SETTINGS`, `$B0` or `$B1`) to `$2000` (b7:2718-2719): NMIs on again.
5. `$2001`.
6. `set_ppu_addr_to_nametables` writes scroll and `$2000`.
7. `inc $1B` (b7:324).
8. Bank 1, sound; read pads twice; `exe_game_routine` (`inc $1A`, b7:690); bank 1, sprites; terminator.
9. `$1B`=0 (b7:338), pull Y, X, A, `plp`, `rti` (`$C0AF-$C0B5`).

`$1A` counts logic frames started, not lag frames.

## 5.2 The windows where a full handler can start again
- **Main window:** an NMI taken before any of the seven instructions `$C0AF-$C0B5` starts a full handler. The edges that lead there span 23 cycles: 3 for `sta $1B`, then 20 for `pla tay pla tax pla plp`. An edge during `rti` is taken after it and doesn't nest. INFERENCE (cycle count from the 6502 timing).
- **Before `inc $1B`:** between the `$2000` write in step 4 and b7:324. INFERENCE (cycle count): about 85 cycles. The flag was cleared in step 1, so an NMI needs steps 1-4 to last a whole frame. INFERENCE: only with a corrupt buffer.
- **`forever_loop`:** normal, not nested.

An NMI in the main window interrupts only register pulls. The nested handler may change all scratch, the bank and `$07EC`; the outer one uses none of them again. **So the nesting itself is harmless except for stack.**

## 5.3 Lag handler, `$C0B6` (b7:355)
- `$2001`, push the bank from `$8000`, sound in bank 1 unless `$1B` bit 7 is set, restore the bank, scroll and `$2000`, return.
- Changes: the sound arrays from `$0100` on, `$E0-$EF`, `$07ED`, and `$1B` with no net change (`play_sound` sets bit 7 and clears it). The arrays end at `$0185` by the code (base `$0180`, slots 0 to 5). With the game's own sound data they end at `$0181`: only `sound_cmd_routine_02`'s vibrato command writes to `$0180,x`, and it occurs only for slot 1, in level 1's music (3 times from `1:933C` on). It uses neither `$00-$17` nor `$F3`/`$F7` nor `$07EC`.
- Game code outside bank 1 writes nothing in `$E0-$EF`; `clear_memory` loops do, with 0. (`$F0` at b0:8367 is level 7.)
- `play_sound` guards itself: bit 7 is set before `load_bank_1` and cleared after the bank is restored (b7:515-524).

## 5.4 The unguarded race
`init_APU_channels` (`$C183`, b7:527) uses `load_bank_1`/`local_previous_1_bank` **without** setting bit 7.
- If a lag NMI lands after `$07ED` is written and its sound code plays percussion (`play_percussive_sound` b1:579 → `play_sound`), `$07ED` becomes 1. The interrupted code then returns with **bank 1 mapped instead of its own**.
- INFERENCE (cycle count): the window runs from the end of `sta $07ED` (`7:C152`) to the fourth store of the loop at b1:1439 (`1:8719`), which zeroes slot 3's sound code: 100 cycles.

| Caller in level 1 | Consequence |
|---|---|
| b7:279, reset | none: NMIs are off |
| b7:2024, 3056, 3323 | harmless: bank 7 code follows, or a bank is loaded explicitly |
| b7:3236 from `set_to_level_routine_05` (game over) | harmless: bank 7 code follows to the frame's end |
| **b7:3236 from b3:1542** (`3:BF81`, end sequence 02) | `set_graphics_zero_mode` ends in `jmp init_APU_channels`, so the `rts` goes to `3:BF84` with bank 1 mapped, into `$FF` fill (`$BDE5-$BFFF`). INFERENCE: a crash |
| **b7:7567, door destroyed** | the enemy loop goes on with bank 1 mapped; the next enemy's `($02),y` reads sound data and jumps through it |

Both harmful callers run **after** the door is destroyed (`3:BF81` needs `$2C`=09 and `$2D`=2), so this is a possible crash and not a skip by itself. The other callers (b7:5868, b0:6936, 7791, 10483, b4:425) belong to other levels and the ending.

## 5.5 Stack
This section was rewritten in the review. L is the number of bytes that suspended handlers have left on the stack when the next full handler starts.

- Per nesting: 3 bytes by hardware, 4 by the handler (b7:295-300). A handler suspended in its pull sequence leaves 7, 6, 6, 5, 5, 4 or 3 bytes, by which of `$C0AF-$C0B5` the NMI is taken before. The lag handler pushes 7+1 plus its calls.
- Reserved: `$0197-$01FF`, 105 bytes (`ram.asm:1320-1323`). Directly below: `$0196` soldiers generated, `$0195` the soldier screen, `$0194` players alive at level end, `$0190-$0193` end-of-level state and timers, then sound RAM.
- Ordinary depth: 33 bytes (TESTED, `reset-and-ram.md`: lowest push `$01DF` in 20,000 frames of random input). Static maximum 39 for a full handler, 63 with a lag handler on top (INFERENCE, `second-reading.md` 5.1).
- **No code bounds nesting.** Each further level needs a frame whose NMI is taken in the 23-cycle window (5.2), with `forever_loop` not reached in between.
- **Nestings chain, by buttons alone.** Depth 8, L=36 (TESTED on our core and `ratnes`, `NOTES.md`; `depth-8-bridge.pads` in `evidence/nesting/` on branch `nesting`). **Depth 10, L=45** (TESTED on our core; `depth-10-bridge.pads` there, SHA-256 `3488ee7e…`, frame 1793: S=`$CF` at `$C060`, 3 bytes below the handler's start). About 4.5 bytes a level. Both unwind without harm.

**Harm starts at 96 bytes.** In `level_routine_04` the way down to the soldier generator is fixed: NMI 3, registers 4, `jsr exe_game_routine` (`$C09D`) 2, `jsr load_bank_2_exe_soldier_generation` (`$CF00`, b7:3210) 2; the dispatches on the way pull their own return addresses (b7:1923-1925). So the return address `$CF02` lies at `$FF`-L-10 (low) and `$FF`-L-9 (high): at L=96 that is `$0195` and `$0196`. FACT by reading. `exe_soldier_generation` stores `$64` to `$0195` (`2:B52A`) and 0 to `$0196` (`2:B52F`) whenever `$0195` differs from `$64`, and may `inc $0196` later (`2:B72D`).

| L | What the two stores hit | TESTED once, as a what-if with S set (`reset-and-ram.md` 3.2) |
|---|---|---|
| up to 94 | nothing that is live. From 73 on the deepest ordinary push reaches `$0196` and changes the soldier counters only | harmless |
| 95 | the low byte: `$CF02` becomes `$CF00` | harmless by luck |
| **96** | both bytes: the `rts` goes to `$64`+1 in zero page | jam |
| 97 | the high byte, with `$64` | jam |
| 98, 99 | the return address of `jsr exe_game_routine`: both bytes, or the high one | jam |
| 100 to 103 | the saved Y, X, A, P | no harm in that test |
| 104 | the low byte of the interrupted PC | runs into the boot code |
| 105, 106 | the interrupted PC's high byte, at 105 the low one too | jam |

- So the exact sum counts, not only passing 96. It takes at least 14 levels at 7 bytes each, 24 at 4, about 22 at the depth-10 chain's average. With forced NMIs, chains are harmless to depth 17 and first jam at 18 (`NOTES.md`).
- **Status** (`NOTES.md`, 2026-12-25): what-ifs with made-up stacks, not a witness, not reviewed. One hit (105 bytes, screen `$0A`) was read completely and reached the normal level end with the door alive. 2,300 forced chains have not done it. Open: do it with buttons.
- INFERENCE by reading, untested: `level_routine_08` and `0a` reach the same stores through one more `jsr` (b7:3367, 3418), so their numbers are 2 lower. With `$64`=2 and L=96 the compare at `2:B525` matches the return address's low byte `$02`, and nothing is stored.
- The stack pointer itself can't leave page 1; it wraps to `$01FF`. But from 96 bytes on the CPU can run zero page and other RAM as code.

# 6. Enemy slots

## 6.1 Who writes the type
| Line | Value | In level 1 |
|---|---|---|
| b2:1583 | level data and `$3F` | yes |
| b2:1657 | indoor level data | no |
| b2:2046, 2109 | 5 | yes, slots 0-6 |
| b7:8354 ff. `create_explosion_sequence` | 2 | yes |
| b7:9942 (`7:F2EB`) | 1 | yes |
| b0:654 | 0 | yes, box or capsule becomes an item |
| b7:8528 `generate_enemy_at_pos`, 9795 | `$0A`, `$0B` | not by level 1's enemies |
| b0:2497, 2513, 4271, 4790, 6145, 8456 | other levels | no |
| b7:9147 `clear_enemy` | 0 | dead code |

INFERENCE (it takes the level data to be read in order): so level 1 produces only types `$00-$07`, `$10`, `$11`, `$12`. **`$11` comes from one data triple only**, `level_1_enemy_screen_0b` (`$B899`, b2:2333).

## 6.2 Who writes the routine
- `initialize_enemy` b7:9188: 1.
- `advance_enemy_routine` b7:7621-7624: `inc`, unless 0.
- `set_enemy_routine_to_a` b7:7733-7736: A, unless 0.
- `set_destroyed_enemy_routine` b7:8029-8058: table value if ≥ the current one. **It does not check for an empty slot.**
- `remove_enemy` b7:7712-7714: 0, and the sprite 0. The **type stays**.
- b7:8364 (explosion, 6 or 9) and b0:652 (item, 1).
- Also b7:7634 (`inc`) and b7:9149 (0), both in dead code (`bank_7_unused_label_01`, `clear_enemy`). Bank 0's stores at b0:4831 and b0:9505-10458 belong to levels 3 and 8.

## 6.3 The door
- **Creation:** triple `$B1,$11,$B0`. When screen `$64`=`$0B` and offset `$65` ≥ `$B0`, `load_screen_enemy_data` (b2:1517) takes the highest free slot from `$0F` down. X is odd, so with all slots full it takes a bullet's slot, or slot 0 (b2:1578; `find_bullet_slot` `$EDD9`, b7:9114). It is never dropped. The turrets and the sniper have even X and can be dropped.
- **Properties:** `$0C,$82,$20,$00` (b7:9269, `7:EEE3`, reached through `enemy_prop_00`): 32 HP.
- **Routines:** 1 siren, 2 scroll only, 3 `boss_defeated_routine`, 4 explosion, 5 clear sprite, 6-7 tunnel.
- **Ways from 2 to 3:**
  1. HP reaches 0 by bullets: `bullet_collision_logic` b7:7053.
  2. A player with the barrier touches it: b7:6862 ff. sets HP 0.
  3. The falcon item: `destroy_all_enemies` `$E9E5`, b7:8150; the door has a sprite and HP is not `$F0`, so it is included.
  4. Any stray `inc` with X = the door's slot.
- Way 2 needs item 5, way 3 item 6 or 7 (b7:6898-6901). Level 1's data (b2:2275-2341) has only items 0-4 (R, M, F, S, L), so neither occurs. **The plan should still say whether they would count as "destroyed".**
- INFERENCE: it comes to rest at about X=`$A1`, Y=`$B0`; the player stops at X=`$90` (b7, `@lvl_boss_max_x_scroll_tbl`), outside its collision box.
- After routine 3, a second hit can't restart it: 3 < 4 fails the test at b7:8029 ff.

## 6.4 Stale slot data
| Case | What happens |
|---|---|
| Player death, respawn | Only the player's variables reset (b7:5150, 5338). All 16 slots stay as they are |
| Game over, continue, level end | `$0300-$06FF` cleared |
| Scroll to a new screen | Only `$82`=0; slots stay |
| Enemy leaves the screen (X<8) | `remove_enemy`; type, HP and variables stay until `initialize_enemy` |
| Slot freed and reused in the same routine | INFERENCE: possible. `sniper_routine_02` (b0:1838) scrolls first, may free itself, then creates a bullet that can take **its own slot**. The code after it writes only `ENEMY_VAR_3`. The same for `play_explosion_sound` (b0:642), which then rewrites type and routine itself |
| Bullet test on a slot just freed | Prevented: the loop skips when the sprite is 0 |

INFERENCE: in every level 1 routine I read, code after a possible removal ends in a check for routine 0. I found no double advance like the dragon's.

## 6.5 Author's marks nearby
- `Bugs.md` 4, "Dragon Crash": one enemy increments another's routine unchecked (b0:4895), a level 3 enemy. The model for what to look for; no level 1 enemy writes another slot's routine.
- b0:7029: no sound code before `level_boss_defeated`, level 5.
- b7:4021 (2-player scroll), b7:4400 (velocity on scroll), b2:1813 (wrong player's Y), b7:9955 (speed 8).
- b7:256-258 "not sure if ever executed": it is, on RESET, when `$07F0-$07FF` still holds the marker. Then the high score survives.

# 7. Searching level 1

| What | Address |
|---|---|
| Player X / Y | `$0334,$0335` / `$031A,$031B` |
| Player state | `$90,$91`: 0 dropping in, 1 normal, 2 dead, 3 can't move |
| Jump / edge fall / water / hidden | `$A0` / `$A4` / `$B2` / `$BA` (+1 for player 2) |
| Velocity X, Y fast, Y fraction | `$98`, `$C6`, `$C4` |
| Lives / game over | `$32,$33` / `$38,$39`; continues `$3A` |
| Invincible: respawn / barrier | `$AE,$AF` / `$B0,$B1` |
| Weapon | `$AA,$AB`: 0 normal, 1 M, 2 F, 3 S, 4 L; bit 4 rapid |
| Screen / offset / camera X / pixels this frame | `$64` / `$65` / `$FD` / `$68` |
| Stop screen, reveal timer, reveal done | `$58`, `$75`, `$84` |
| Logic frames / unfinished frame / pause | `$1A` / `$1B` / `$25` |
| Random number | `$34`, advanced in `forever_loop`, so it depends on idle time |
| Pads: held / new / last good | `$F1,$F2` / `$F5,$F6` / `$F9,$FA` |
| Enemy slot s: routine, type, HP | `$04B8+s`, `$0528+s`, `$0578+s` |
| Enemy slot s: X, Y, sprite | `$033E+s`, `$0324+s`, `$030A+s` |
| Enemy slot s: flags, attributes, delay, attack delay | `$0598+s`, `$05A8+s`, `$0538+s`, `$0558+s` |
| Player bullets b=0-15: type+1, routine, X, Y | `$0388+b`, `$0438+b`, `$03C8+b`, `$03B8+b` |

- **Scroll stop:** when the player who drives the scroll moves at `$64`=`$0B`, `$65` ≥ `$A0` (`$58`=`$0B`, b2:1389 ff.; trigger `$A0` b7:6577), the game sets `$75`=`$60` and `$58`=`$FF` (b7:6552-6566). It then scrolls 96 more pixels by itself (INFERENCE: at one pixel a frame), to `$64`=`$0C`, `$65`=0, and sets `$84`=1 (b7:5610).
- **Scroll point:** X ≥ `$80` with one active player, `$B0` with two, and not while the other is left of `$21` (b7:5164 ff.).
- **Wall parts**, screen `$0B`: turret type `$10` HP `$10` at `$A8`; door type `$11` HP `$20`; sniper type `$06` HP 1 at `$B4`; turret type `$10` HP `$10` at `$C0`. **Find the door by type, not by slot.** Only the door matters for the flag.
- **Death** (`kill_player` `$D54A`, b7:4246) has two callers: Y ≥ `$E8` while not hidden (b7:4240), and touching an enemy or bullet in state 1 without either invincibility (b7:6862).
- **30 lives:** `konami_input_check` `$C331` (b7:930), called only in `game_routine_01`, the title. Progress `$3F`, any wrong button sets it to `$FF`. Success sets `$24`=1 (b7:948). `init_player_lives` (`$C461`, b7:1165) then gives `$1D`. `$24` survives game over and lasts until reset.

# 8. Ranked software routes
All INFERENCE. None is shown to be reachable.

| # | Route | Code path | What has to go wrong |
|---|---|---|---|
| 1 | **Stack runs down through nested NMIs** | b7:338-345 | Several frames in a row have their NMI taken in the 23-cycle window. Depth 10 by buttons is TESTED, 45 bytes. From 96 bytes, `exe_soldier_generation` (`2:B52A`, `2:B52F`) overwrites a return address and the CPU runs RAM (5.5). The only item with no bound in the code. Watch the stack pointer's minimum |
| 2 | **Wrong bank mapped, wild jump** | b7:527 race; also any path to a wrong `$07EC`/`$07ED` | Lag plus percussion inside the window. In level 1 the harmful callers are the door's own death (`7:E740`) and end sequence 02 (`3:BF81`), both after the destruction, so it needs a second cause to be a skip. The most concrete real bug I saw |
| 3 | **Another slot reaches `boss_defeated_routine`** | b7:7390-7410; b7:7621 | A slot with type ≥ `$13` at a routine that ends a boss (the seven of section 4, or by accident), or a stray advance with X = the door's slot. No writer in level 1 does it by reading. Tool check: every PC arrival at `$E740` with X's slot, type, HP |
| 4 | **Bad player index** | b7:1310 with X=9; b7:5160 with X=3 | `$02`, `$17` or a loop's X corrupted between store and use. One instruction then sets `$3B`. Needs an interrupt that changes `$00-$17`, and the lag handler doesn't |
| 5 | **Reset on consoles whose PPU isn't reset** (top loader) | b7:224-236 | NMIs still fire during the wait loops with old RAM and an old stack, and the old game plays on for 1 to 4 frames. Each RESET lowers the stack pointer by 3 to 12. TESTED on `ratnes` (`reset-and-ram.md` 3.2): 32 RESETs end in a jam, no skip. It shortens a nested chain (5.5) |
| 6 | **`$0700` overflow** | 3.2, 3.3 | Needs `$21` ≥ `$EC`; my bound is `$66`. Can't reach the flags directly |

Suggested order for tools: prove 2.1-2.4 mechanically first (small and closed by reading), then the bank claim for 5.4, then measure the stack and the window in 5.2 over long, laggy boss fights.

# Limits
- I could not run `tools/writers`, a build or a trace. I grouped the old plan's 229 zero page sites by name and literal and didn't count them. `second-reading.md` finds them: 222 `zp,x` and 7 `abs,y` with a zero page base.
- Bounds are by reading. They assume no earlier corruption, which is what the certificate has to show.
- Not read in full: bank 0's enemies of other levels, bank 2's sprite code, and bank 1's sound data.
- The review didn't check: that each level 1 routine stays in its table (section 4; `second-reading.md` 3.3 did, with a script), the reuse of the sniper's slot (6.4), and the full line ranges in 2.3.

# Corrected in the review
Each was checked against the ROM's bytes or the source before it went in. The TESTED numbers come from `NOTES.md` and `reset-and-ram.md`; only the depth-10 chain was replayed again.

| Section | What was wrong or missing |
|---|---|
| 1.2, 4, 8 | six more types than `$13` lead to a boss's end in level 1 |
| 1.3 | `$18` is also incremented by routine 00 |
| 1.4 | routine 08 tests only `$2A`; `$18`=05 is also reached from the ending |
| 2.1 | the writers of the bullet's owner; `$3C,y` and `$3D,y` can't wrap |
| 2.3 | the player index can be `$FF` at four places |
| 5.1 | where NMIs come on again; the value is that of zero page `$FF`; `$1A` counts frames started |
| 5.2 | the window is 23 cycles, over seven instructions |
| 5.3 | `$1B`; the end of the sound arrays (`$0185` by the code, `$0181` by the data) |
| 5.4, 8 | end sequence 02 is a second harmful caller; the window is 100 cycles |
| 5.5, 8 | rewritten: chains exist (depth 10, 45 bytes), harm begins at 96 bytes. "Seven nestings reach `$0196`" was a guess from too large a depth |
| 6.1, 6.2, 6.3 | two wrong lines; two dead stores left out; the falcon takes items 6 and 7 |
| 8 | RESET on a top loader has an effect |
| 3.2, 5.2, 6.1, 6.4, 7 | five statements now marked INFERENCE |