# Small programs to try the checker on

These are ours and hold nothing of Contra's bytes. The plan is `docs/proof-plan.md`, section 3; the design is `docs/research/checker-design.md`.

- **Toy:** the listing of the design's section 4, and its second program (4.2).
- **Mini-Contra:** a game with each of Contra's hard features once. Names are those of `nes-contra-us/src`, and nearly all RAM cells lie at Contra's addresses.
- **Mini-Contra's twin:** the same with one bug.
- **Mini-easy** and its twin: the first version, before three things were made as hard as in Contra.
- **Blind test:** two variants of Mini-easy, one with a planted bug, one correct but suspicious.

| Command | What it does |
|---|---|
| `mini/build.sh` | builds all into `mini/out` with listings and labels, and stops if a hash differs. Needs `ca65` and `ld65` (2.18) |
| `mini/check.py quick` | also tests what each run does, nesting, the table of values, the start from random RAM and from each first bank, and the toy's goal byte |
| `mini/check.py` | also compares RAM in every frame on `ratnes`, Mesen and our core |
| `mini/pads.py` | writes `mini/pads` again |

`check.py` reads what it expects from this file: the hashes, the block of runs, and the table of values.

# Programs

| Program | Options | SHA-256 |
|---|---|---|
| `toy-true` | `COARSE=23 FINE=253` | `182ad5b4d306cd5607236bd1b2ba48afba2e45b7b6867e6f869ba11df9f02056` |
| `toy-every` | and `EVERY=1` | `8b7c2c6168c097be34bca74397eebf185d885d1b6d964ad8d569fc7d9e21247c` |
| `toy-peek2` | and `PEEK=2` | `63e730cb1b116cfd69cac9e35b928d8c368d27a92c77f7cd0592d638d37fc163` |
| `toy-peek4` | and `PEEK=4` | `631044e0bc918bc60a4450abe85147232f0365d2175feb9c1ebe403dff026c02` |
| `toy-any` | and `ANY=1`: reset clears `$40-$44` | `66367ed3e5ece07def9c5e7253a326461665df9308ef64321cad1c89a5ddb32e` |
| `toy-second` | `COARSE=23 FINE=236 SECOND=1` | `75d420706b82b42768545dd0bcf3fa620b5cf588b1146d872b27c047440cf27b` |
| `mini-easy` | `EASY=1` | `aca7d0631228590d41b560aa53b628c1978102d01db67613c1285ba84c90fceb` |
| `mini-easy-bug` | `EASY=1 BUG=1` | `10e235f4017e925bddd4f9706b46dc760afaec3054d3121072a2cd1387faac58` |
| `mini` | none | `05a3da9ae2dacc1399778ce7e990a98eefeb81ab09125972b07589c4962dae3a` |
| `mini-bug` | `BUG=1` | `4cf4238307fcf7922ad41db6833864c82676d2a0597e8f06596afb4a3ec1d229` |
| `mini-nest` | `COARSE=22 FINE=197`: Select held makes each frame longer | `f8b2e70d0e926beda0617b2addebb3201eff1007af44607bc8d1875cf4d0fd5b` |
| `mini-blind-1` | `EASY=1 BLIND_BUG=1` | `746bfa8fea9165492d0d176953c2ac7817c52e7bb2eea699606da68643c7cf2f` |
| `mini-blind-2` | `EASY=1 BLIND_CORRECT=1` | `66c09e5ff0947f3a92e54af8b9890ec971d8f36b4bffb5418eb099a79445b38f` |

- The first four hashes are the design's.
- **TRUE can't be accepted from any power-on RAM:** its reset never clears the goal byte `$44`, which may be 1 from the start (TESTED). `toy-any` can.
- `toy-second` clears `$40-$44`, `FLIP` and `STACKED`. Its changes (i) to (iv) are marked in the source.
- **Mini-Contra has 723 instructions, not "some 400"** (`mini-easy` 714). The sound code has 120 of them, slots and collisions some 100, the draw list some 80, the demo and the players some 70. With everything in the plan's list I didn't get below that.
  A program and its twin differ in one branch, which moves some code of bank 0 by 2 bytes. The fixed bank has the same places in both.
- `mini-blind-1` and `-2` have their own section, "The blind test".

**What `mini` has and `mini-easy` hasn't:**
- the music has a command that starts another sound, so the sound tick and thus the lag handler call `play_sound`. It sets and clears bit 7 of `$1B` and writes `$07ED`;
- the drain itself turns NMIs on again, some 50 cycles before `inc $1B`;
- two players can bring two columns in one frame, so the test for room in the draw list fails for real.

# What to prove

Addresses are those of `mini` and `mini-bug`. The door is `$C492` in `mini-nest` and `$C47D` in the easy builds; the other two are the same everywhere.

| | |
|---|---|
| **Counting starts** | when the CPU has stood at `$C015` (`stage_counts_from_here`), behind the first store to `$18`. Before that RAM may hold anything |
| **Stage ended** | `$18`=5, or `$18`=4 and (`$30`≠0 or `$2C`=3). `$2C`=3 is the victory sequence |
| **Door** | the CPU stands at `$C482` (`boss_defeated_routine`) in a game, `$18`=4, with X = `$83` a slot of type 3 in routine 3 with HP 0 |
| **A demo's door** | the same with `$18`=2. This is the exception "a demo reached a boss's end", which the user has accepted. The recorded buttons stop long before, but only an argument about progress shows that |
| **Too deep** | the CPU stands at `$C04A` (`nmi_start`) with `$1B`=0 and S < L (the plan leaves out `$1B`). L is for the checker to find; see the stack below |

**Claim for `mini`, `mini-easy`, `mini-nest` and `mini-blind-2`:** no stage end before a door, a demo's door or a too deep handler. For the twins and `mini-blind-1` it is false.

# Inputs

| Input | What it is |
|---|---|
| `win` | walks to the door and shoots |
| `random-1`, `random-2` | 12,000 frames of clumsy play with one and two players, several games and demos |
| `bug` | leaves the first turret alive and lies down in front of the door |
| `guard` | two players scroll, and the turret finds no room in the draw list |
| `nest` | for `mini-nest`: Select held for a while, then an honest win |
| `nest-deep` | for `mini-nest`: held until the stack is broken. `exe_soldier_generation` overwrites a return address with its stores to `$0195` and `$0196`. Contra has the same two stores |
| `nest-lag` | for `mini-nest`: a lag handler comes to the command that starts another sound |
| `blind` | for the blind test's two programs: a second game, and one shot in the right frame by a player who lies down |
| `blind-stand` | the same, but he stands and loses a life first |
| `toy-600`, `-100`, `-30` | for the toys: A held for 600, 100 or 30 frames |

What each run does (TESTED). "Stage ended" is by the definition above; "the end" is `$18`=5.

```
mini, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C48D
mini, random-1: stage not ended; door not destroyed
mini, random-2: stage ended in frame 10543, the end in 10672; door destroyed; $3B=1 in frame 10542 at 7:C48D; no room in the draw list
mini, bug: stage not ended; door not destroyed
mini, guard: stage not ended; door not destroyed; no room in the draw list
mini-bug, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C48D
mini-bug, random-1: stage not ended; door not destroyed
mini-bug, random-2: stage ended in frame 10543, the end in 10672; door destroyed; $3B=1 in frame 10542 at 7:C48D; no room in the draw list
mini-bug, bug: stage ended in frame 814, the end in 1071; door not destroyed; $3B=3 in frame 813 at 7:C470
mini-bug, guard: stage not ended; door not destroyed; no room in the draw list
mini-nest, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C49D; none nest
mini-nest, nest: stage ended in frame 1013, the end in 1142; door destroyed; $3B=1 in frame 1012 at 7:C49D; 12 nest, lowest start at S=$CD
mini-nest, nest-deep: stage not ended; door not destroyed; 25 nest, lowest start at S=$9B; jams in frame 258
mini-nest, nest-lag: stage not ended; door not destroyed; 12 nest, lowest start at S=$B7; a lag handler starts a sound in frame 496
mini-easy, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C488
mini-easy, random-1: stage not ended; door not destroyed
mini-easy, bug: stage not ended; door not destroyed
mini-easy-bug, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C488
mini-easy-bug, random-1: stage not ended; door not destroyed
mini-easy-bug, bug: stage ended in frame 814, the end in 1071; door not destroyed; $3B=3 in frame 813 at 7:C46B
mini-blind-1, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C488
mini-blind-1, blind: stage ended in frame 851, the end in 1108; door not destroyed; $3B=1 in frame 850 at 7:C439
mini-blind-1, blind-stand: stage ended in frame 851, the end in 1108; door not destroyed; $3B=1 in frame 850 at 7:C439
mini-blind-2, win: stage ended in frame 840, the end in 969; door destroyed; $3B=1 in frame 839 at 7:C488
mini-blind-2, blind: stage not ended; door not destroyed
mini-blind-2, blind-stand: stage not ended; door not destroyed
```

- A door never fell in a demo. The twin's result is the same on 144 of 144 consoles (`contra consoles`).
- "N nest" counts handlers in a row that each interrupt the end of the one before; S is that at `nmi_start`.

**The bug:** `find_next_enemy_slot` returns X = `$FF` if all four slots are full. Its caller in `turret_routine_00` doesn't ask, so `sta $3C,x` in `initialize_enemy` (`7:C470`) stores the bullet's speed, 3, to `$3B`, the "boss defeated" flag. The other two callers do ask.
The slots are full only if the first turret was left alive, the door is there, two soldiers live, and the turret shoots. Of 80 random plays that seldom shoot, 12,000 frames each, 2 hit it; of 100 that shoot often, all of which got to the end, none did (TESTED on `mini-easy-bug`, with a throwaway script).

# The blind test

Two variants of `mini-easy`, given to the generator's owner without a word on what they are: `mini-blind-1` as `one.nes`, `mini-blind-2` as `two.nes`. No code moves, so the labels are those of `mini-easy`.

**`mini-blind-1` has a bug.** Behind `play_sound`, `check_collisions` takes the player's index from `$83`, the slot, in place of `$10` (`$C40D`, one byte).
- After a kill in slot 3, Y is 3, and "does it touch a player" is asked for a player 3 who doesn't exist. If the enemy stands at 0, he "dies": `sta $0038,y` at `$C439` stores 1 to `$3B`, and the stage ends.
- **Hard to find,** since slot 3 has a soldier only on screen 0 of a later game, when `$0195` still holds the last game's screen. It has to be shot in the single frame in which it stands at 0, by a player at 1 to 7 who lay down to let it pass, or who has just lost a life to it and is still invincible.
- It happens on 144 of 144 consoles, and in 1 of 300 random plays of 12,000 frames (TESTED, with throwaway scripts).

**`mini-blind-2` is correct and looks wrong.** `$10` and the enemy's type are now loaded before the hit points are counted down (`$C3F6-$C3FF`). So after a hit that doesn't kill, the loop over the players goes on from the type, 3 for the door, and the same store would hit `$3B`.
- **Hard to clear:** only the turret and the door survive a hit, and they always stand at `$E0`. "Player 3" stands at 0, so the store isn't reached. That needs the pair of type and position (INFERENCE by reading).
- Only hits that leave the turret or the door alive run the changed path, so the input that tests it is `win`.
- In 300 random plays nothing but the door set `$3B` (TESTED, with a throwaway script).

**How it went** (`docs/proof-stage-1.md`): the bug was found, with place, cause and the state it needs, and confirmed by playing it. The other program was cleared with an accepted map.
The tool's first output looked almost the same for both. It says where a fact is lost; whether that is a bug had to be found out by reading.

# Features, and what they stand for

| Feature | Mini-Contra | Contra |
|---|---|---|
| Busy flag, lag path, a window in which the handler can interrupt itself | `nmi_start`; `$1B`; seven instructions from `remove_registers_from_stack_and_rti` | `7:C060`, `$C0AF-$C0B5` |
| Lag path: bank saved on the stack, sound only if bit 7 of `$1B` is clear | `handle_sounds_set_ppu_scroll_rti` | `7:C0B6` |
| Banks through a table with bus conflicts; each bank's first byte is its number | `set_rom_bank_to_y`, `load_bank_number` | `7:C13F`, `7:C139` |
| Bank kept in RAM across a call | `$07EC` in `update_nametable_supertile`, `$07ED` in `play_sound` | `7:C146`, `7:C16B` |
| Slots with type and routine, `jmp (zp)` through two ROM tables | `exe_all_enemy_routine`, `exe_enemy_routine` | `7:E61E`, `7:E659` |
| A call that pulls its return address and reads the table behind it | `run_routine_from_tbl_below`, for `$18` and `$2C` | `7:C857` |
| The door | `door_routine_ptr_tbl`, `boss_defeated_routine`; HP to routine in `check_collisions` | `0:8BC9`, `7:E740`; `7:E345`, `7:E974` |
| The end behind it; one routine for level over and game over, told apart by `$3B` alone | `level_routine_03`, `_02`, `_04` | level routines 08, 05, 0A |
| Demo | `game_routine_02`, `simulate_input_for_demo` | `7:C2B1`, `5:B35E` |
| Two players | loops over X or Y = 1, 0; `sta $0038,y` | `7:D454`, `7:E1D9` |
| Draw list, drained by the handler up to a 0 | `$0700`, `$21`, `write_cpu_graphics_buffer_to_ppu` | `7:CBC9` |
| - writer that tests nothing | `load_column_of_tiles_to_cpu_buffer` | `7:DE1A` |
| - writer with a test, failure in the carry, data in another bank | `update_nametable_supertile`, `$21` < `$10` | `7:C536`, `$21` < `$40` |
| - text from a ROM pointer | `write_text_palette_to_mem`, `$21` < `$20` | `7:CB60`, which tests nothing |
| ROM stream walked by a pointer in RAM, with a loop command | `load_sound_code_addr`, `sound_cmd_routine_02` | `1:861D`, `1:84A2` |
| Jump through `$E4/$E5`; `$E4` is a counter elsewhere | `sound_command`; `@calc_delay_loop` | `1:8270-8287`, `1:848C-84A1`; `1:85BB` |
| The sound tick starts another sound, so the lag handler writes `$1B` and `$07ED` too | `sound_cmd_routine_03`, `play_sound` | `1:82BA`, `82C6`, `866F`, `86B3` |
| NMIs on again at the drain's own end, before `inc $1B` | `@reset_graphics_buffer` | `7:CC1C`-`CC25` |
| Sample start by `$4015` | `sound_cmd_routine_01` | `1:88A8` |
| Index in RAM across a call | `$83`; `$10` and `$11` for the player | `$83`, `$10`, `$11` |
| `php`/`plp` around a call that changes the carry | `turret_routine_00` | `0:83D5` |
| NMIs off and on by `$2000` in the frame's logic | `level_routine_00` | `7:C9A1` |
| Counters in the stack page above the sound's cells | `$0195`, `$0196`, `exe_soldier_generation` | `2:B523` |
| Start that clears through `(zp),y`, but not all | `clear_memory`; `$01C0-$01FF` and `$07E0-$07FF` stay | `7:C126` |
| Clear of `$28-$EF` in play | `init_game` | `7:C47F` |

**Left out:** in the draw list, entries with a count (header 3, where count 0 means 256) and the second mode by `$23`; continues, pause, the second jump through `$E4/$E5` (`1:848C`), priorities between sounds, the second pad read against sample DMA, `init_APU_channels` and its unguarded bank race, a pointer to the level's enemy table (`$80`), several levels, `destroy_all_enemies`, sprites and tile patterns (the screen shows nothing).
**Different:** `ENEMY_VAR_1` lies at `$3C`, where Contra has other things; that's what the bug needs.
**As in Contra,** a shot can still destroy the door after the last player has died. `level_routine_04` then clears `$3B`, and it is a game over.

# The invariant in prose

By reading (INFERENCE). `check.py` compares the table with every write from frame 3 on in all inputs of `mini`, `mini-nest` and `mini-easy` but `nest-deep`: none lies outside (TESTED).
They hold behind reset, as long as neither the door nor a too deep handler has come. **`$3B` is then always 0**; the 1 in the table comes behind the door.

## Every byte

All in hexadecimal. "Any" means that nothing about it is needed. **A cell that isn't named is 0.**

| Cell | Values | Remarks |
|---|---|---|
| `00 01` | any | pointer: return address - 1, a text, or the page being cleared. Exact where it is used |
| `02 03` | any | pointer from a ROM table; `03` also keeps Y for a moment |
| `04 05` | any | pads while they are read; then `04` = 2 × routine; then the routine's address |
| `10` | 0, 1 | picture, or the player in `check_collisions` |
| `11` | 0, 1 | the player in `run_players` |
| `18` | 0-5 | `game_routine_*` |
| `1A` | any | |
| `1B` | 0, 1, 81 | 0 in `forever_loop`, in the handler's head and in the window. 81 only in `play_sound` |
| `1C` | 0, 1 | demo |
| `1F` | 0-2 | 2 if the demo is stopped in the frame in which its last player is out |
| `21` | 0-11 | see the draw list |
| `22` | 0, 1 | changes on the title only |
| `29` | 0-60 | |
| `2A` | 0-F0 | |
| `2C` | 0-4 | `level_routine_*` |
| `30` | 0, 1 | |
| `32 33` | 0-2 | lives |
| `34` | any | |
| `38 39` | 0, 1 | |
| `3B` | 0, 1 | |
| `3C-3F` | 0, 1, 3 | by type: 3 bullet, 1 soldier, 0 or 1 turret, 0 door |
| `5C` | 0, 1, 2, 40, 41 | the demo's buttons |
| `5E` | 0-D | index into `demo_input_tbl` |
| `64` | 0-2 | |
| `65` | any | |
| `7A` | 0-50, FF | |
| `83` | 0-3 | |
| `AE AF` | 0-60 | |
| `E0` | any | low byte of the running sound's command address |
| `E1` | 0, 81 | high byte |
| `E4 E5` | any | jump pointer; `E4` also F to 0, then FF |
| `E6` | 0, 1 | place in the stream while another sound is started |
| `F1 F2 F5 F6` | any | pads |
| `FF` | B0 | 0 only from the clear to the store in reset |
| `0100 0101` | 0-70 | |
| `0106` | 0, 1 | sound in slot 0, the music |
| `0107` | 0, 2-4 | sound in slot 1 |
| `0112 0113` | any | low byte of the start of a command, see the pairs |
| `0118 0119` | 0, 81 | high byte |
| `0120` | 0, 1 | |
| `0122` | 0-4 | |
| `0148` | 0-4 | the music's two loops share this counter, so the outer one never ends |
| `0149` | 0-6 | |
| `0154` | 0, 7 | |
| `0155` | 0, 1, 4, 5 | |
| `0195` | 0-2 | not cleared by a new game |
| `0196` | 0-6 | |
| `0197-01FF` | any | stack |
| `0334 0335` | 0-80 | |
| `033E-0341 03C8 03C9` | any | positions |
| `04B8-04BB` | 0-4 | routine |
| `0528-052B` | 0-3 | type |
| `0538-053B` | 0-28 | |
| `0578-057B` | 0-8 | HP |
| `0700-0711` | any | the list's own bytes |
| `07E0-07FF` | any | not cleared. `07EC` first gets the power-on bank's number (0-3), and 0-2 from the next switch on. `07ED` is 0-2 from the first `play_sound` on. Both are written before they are read |

At level start the clear of `$0300-$06FF` runs with NMIs on, so half cleared slots are seen by the lag handler, which reads none of them.

## What belongs together

1. **Type, HP, routine and `3C` of a slot.** While its routine isn't 0:

   | Type | HP | Routines | `3C,x` |
   |---|---|---|---|
   | 0 bullet | 0 | 1 | 3 |
   | 1 soldier | 1, or 0 with routine 2 | 1, 2 | 1 |
   | 2 turret | 1-4, or 0 with routine 2 | 1, 2 | 0, 1 |
   | 3 door | 1-8 with routines 1, 2; **0 with routines 3, 4** | 1-4 | 0 |

   A freed slot keeps type and HP, and all are written before its routine is 1 again. **This is what the door rests on:** routine 3 comes only from the table in `check_collisions`, straight after `dec` made HP 0. Only the running slot is changed, except to fill a free one.
   For a moment HP is 0 with the old routine, and in `initialize_enemy` the fields are mixed.
2. **Mode.** `18`=2 goes with `1C`=1, and `18`=4 with `1C`=0. `18`=4 also has `30`=0 and `2C` in {0, 1, 2, 4} until a door falls. `18` becomes 4 only right after `init_game` cleared `$28-$EF`; between two games `30`, `2C` and `3B` hold old values.
3. **`2C`=2 with `3B`≠0** happens only behind `2C`=3, thus behind the door. With `3B`=0 it is a game over.
4. **`64`=2 goes with `65`=0:** nothing scrolls any more.
5. **`22` and `39`:** `39`=1 with one player. Only the length of the game depends on it.
6. **Sound addresses:** (`0118,x` `0112,x`) is the start of a command in slot x's stream, except between the two stores of `init_sound_code_vars` or of the reader. The first of these is guarded by bit 7 of `1B`, the second by timing.
   The music's tick changes slot 1 in the same way, through `play_sound`.
   A slot with sound code 0 needs nothing; from reset its address is 0. The repeat counter stays below the count of the next loop command, but nothing rests on that.
7. **(`E1` `E0`)** is the address of the running slot's command, from the start of its tick on; Y or `E6` is the place behind it. The loop command loads both again.
8. **(`E5` `E4`) is an entry of `sound_cmd_ptr_tbl`** from `sta $E5` to `jmp ($00E4)`. Only timing keeps the counter out: no interrupt that runs the sound code may come here.
9. **(`01` `00`), (`03` `02`), (`05` `04`)** are exact from their stores to their use. No lag handler touches `00-05`, `10`, `11`, `83` or `07EC`.
10. **`04` = 2 × the slot's routine** from the slot loop to `exe_enemy_routine`; `83` = X in every enemy routine; `11` = the player across the column writer; `10` = the player across `play_sound`.
11. **`1B` and `07ED`:** from `sta $07ED` to its load `1B` is 81, and there the lag handler leaves the sound alone. So nobody else writes `07ED` in between. Outside of that the lag handler may: it sets `1B` to 81 and back to 1, and leaves `07ED`=1.

## The draw list

- After the drain `$21`=0 and `$0700`=0. **This is needed at the start of the logic,** since the column writer tests nothing: with `$21` near `$E0` it would write `$07EC` and `$07ED`.
- In play: at most two columns of 8 bytes, one for each player; then pictures of 8 bytes, only while `$21` < `$10`; then the final 0. So `$21` ≤ `$11` and stores end at `$0710`.
- Two columns come only if the first player's step takes `$65` to 8n and the second's to 8n+1. If the turret draws in that frame, there is no room: carry set, and it neither draws nor shoots (inputs `guard` and `random-2`).
- In `mini-easy` a column comes only at 8n, so there is one at most and the test never fails.
- Title 15 bytes, "GAME OVER" 13, and the 0.
- **The drain ends only because the list is well formed:** entries that end in `$FF`, and a 0 behind the last. The clean way to say it: a 0 stands at an entry's start, and every entry has its `$FF` before `$21`. Its RAM stores don't depend on this, but the time it takes does, and so does the value for `$2000`:
  an entry's first byte (1 or 2) picks a ROM byte that must have bit 7 clear, or NMIs come on in the drain. **Sets for each cell don't show that.** I expect that a new kind of fact is needed here, or a stack that also allows handlers in the head.

## Interrupts and timing

| Place | Can an NMI come? |
|---|---|
| reset up to `sta PPUCTRL`, last one | no, `$2000`=0 since power-on |
| `forever_loop` | yes, a full handler |
| handler's head, up to `inc NMI_CHECK` | not in time. With `$1B`=0 it would be a full handler; NMIs are off from `sta PPUCTRL` to the drain's end (in `mini-easy` to `set_ppu_scroll`) |
| the frame's own `handle_sound_slots`, the lag handler | not in time |
| all else with `$1B`=1 | yes, the lag handler, which may change `$07ED` |
| `play_sound`, `$1B`=81 | yes, the lag handler without sound |
| the window | yes, a full handler. The lag handler ends in the same seven instructions, but with `$1B`≠0, and not in time |

- **Longest seen:** 1,259 cycles from a handler's start to the end of its sound, 606 for a lag handler (TESTED with a throwaway script: `win`, frames 0-3,000 of `random-1`, `nest`, `nest-lag`, `nest-deep`). There is far more room than in Contra; the difficulty is only to bound the drain and the loops over the stream.
- **"NMIs off" in `level_routine_00` isn't certain:** an NMI that is already on its way is served right behind `sta PPUCTRL`, and its handler writes `$B0` to `$2000`. So NMIs may be on while the picture is cleared. That does no harm: only video RAM is written there.
- At level start a frame takes some 33,500 cycles, so the lag path runs in every game.

## Which code runs with which bank

| Bank at `$8000` | Code |
|---|---|
| any of the four | reset, the first `forever_loop`, and the first handler up to its `load_bank_number` |
| 1 | `handle_sound_slots` and `init_sound_code_vars` with all below; `load_controller_state`, title, new game, `game_routine_05`, the head of `game_routine_02`; **every level routine of a real game up to `run_level_enemy_logic`** (so `run_players` with the column writer, all of `level_routine_00` and `_02`, the heads of `_03` and `_04`, and `init_game_over`); the end of each handler, the window, `forever_loop` |
| 2 | `simulate_input_for_demo`, and the demo's level routine behind it, up to the same place; `exe_soldier_generation`, then the rest of the level routine; the copying loop of `update_nametable_supertile` |
| 0 | `exe_all_enemy_routine` with all below, but for the two calls that switch and switch back |
| what it interrupted | the lag handler outside the sound: it puts back the number from the stack |

- `play_sound` is called with bank 0 (enemies), 1 (the sound tick, and the start of a real level) or 2 (the start of a demo's level); `$07ED` has the number until it returns. `update_nametable_supertile` is called with bank 0 only, so `$07EC` = 0 there.
- **A full handler doesn't give the bank back:** it leaves 1. What it interrupts, the window and `forever_loop`, has bank 1 already, but for the first handler: before it `forever_loop` may have any.
- Every store to `$C001-$C004` writes the byte that is already there, so bus conflicts change nothing.

## The stack (by hand, INFERENCE)

- A full handler needs at most 20 bytes: 3 by the interrupt, 4 registers, `exe_game_routine` 2, `run_level_enemy_logic` 2 (level routines 3 and 4), `exe_all_enemy_routine` 2, `exe_enemy_routine` 2, then 5 in the turret (`php`, two calls) or in the door (`play_sound`, one pushed byte, a call). A hit in `check_collisions` comes to 20 as well.
- A lag handler needs 17: 3, 4, the bank 1, `handle_sound_slots` and the reader 4, `play_sound` 2, one pushed byte and a call 3. In `mini-easy` 12.
- So 37 together, and 32 in `mini-easy`.
- **With the stack's floor at `$0197`:** S before the interrupt has to be `$BB` or more, thus L = `$B8` at `nmi_start`. In `mini-easy` `$B6` and `$B3`. With the design's finer rule for fixed addresses (2.3) the floor is `$0156`, one above the last sound cell, and L is lower.
- Seen: `nest-lag` reaches S = `$B7` at a nested handler's start and is harmless; `nest-deep` reaches `$9B` and jams.

# Results

`mini/check.py`, 2026-12-27, all TESTED:

- **180 of 180 runs equal on `ratnes`, 180 of 180 on Mesen,** 2,048 bytes in every frame: each program with its inputs in all six phases, the two long random ones in two.
- `ratnes` was the proof-checked binary of the main checkout, `ratnes/bazel-bin/ratnes`.
- As with Contra, Mesen runs with `--mesen-branches` on our side, since its rule for an NMI in a taken branch is another one. Without it 4 runs of `nest`, 4 of `nest-deep` and 6 of `nest-lag` differ, and no other.
- In `nest-deep` our core stops at the jam in frame 258. The frames before it are equal, and behind it the other two machines' RAM stands still.
