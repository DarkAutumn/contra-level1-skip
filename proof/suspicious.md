# The suspicious places in Contra's code

Every place that any of us stopped at while mapping stage 1, sorted by how near it comes to ending the stage. **None of them ends the stage up to the first stop.** That is what the accepted map shows; the reasons in the tables are ours. The last column of each table says what that rests on.

**Labels:** a piece's name means CHECKED-BY-TOOL: the piece closed, and `spancheck --piece` accepted it for the conditions at its entry. Since 2026-12-28 all pieces are joined, nothing is assumed any more, and the proved checker accepted the whole map from power-on. So what a piece's name stands for here holds for each game **from power-on to the first stop**: the first demo, two-player game, door destroyed, or NMI with S below `BD`. RESET is left out. READ means that somebody read the code. Nobody has reviewed this list.
**Pieces:** `flow load title nmi player`, `draw-*` (`write scroll drain`), `enemy-*` (`loop types makers`), `start heads engine` for the sound.

**What ends the stage:** `$3B` not 0 while `$2C`=04 (`7:CF25` then stores 8 to `$2C`), or `$2C`=08, `$18`=06, `$30`+1 by themselves. `$3B` is stored by the game in one place of stage 1: `7:EAF3`, behind `7:E740`.

# 1. One wrong byte, and the stage is over

| Place | What would go wrong | Could hit | Why it doesn't | Rests on |
|---|---|---|---|---|
| `7:C502` `inc $32,x`, the extra life | the points of "player 9" would count up `$3B` instead of the lives | **`$3B`** | X comes from `$02`, that from the bullet's owner `0448`, and both are 0 with one player | `player`, `enemy-loop` (`0448`=0) |
| `7:DA08` `sta $38,x` with 1, the last life lost | "player 3" would set `$3B` to 1 | **`$3B`** | the player loop only runs X=0, since `$DF`=0 | `player` |
| `7:DA03` `dec $32,x`, a life lost | X=`FA` or `FE` counts down `$2C` or `$30` | **`$2C`, `$30`** | the same X | `player` |
| `7:E30D`, `7:E9E5`, the falcon item | it destroys all enemies at once, and sets the door to its last routine **with hit points left** | **`7:E740`** | stage 1's boxes and capsules hold items 0 to 4 only, no falcon (6, 7) and no barrier (5). Only a bullet that takes the last hit point sets the door to routine 3 | `enemy-loop`, `enemy-types`, `enemy-makers` on branch `t2`: no row at `7:E30D`, and `0578`=0 at `7:E740`. The accepted map of T1 still allows it; the joined map of T2 isn't there yet |
| `2:B473-B478`, the door appears and no slot is free | the door is put over an enemy that still lives. For six instructions the slot says "door" with the old enemy's routine, and "door, routine 3" is the end of the stage | **`7:E740`** | `7:EE49` sets routine 1 before the enemies run again. An NMI in between only plays the sound | `enemy-makers`, `heads` |
| `7:E678`, the jump to an enemy's routine | a type of 13 or more reads another level's table: `13 28 3C` lead to `7:E740`, `1F 2E 34 45` to other bosses' ends, `46` by accident; so do types `09` and `0D` with routine 10 | **`7:E740`, `$3B`** | types come from the level's data and from five stores of a constant: only 00-07, 10, 11, 12. At each jump type and routine are a pair that the type's table has | `enemy-types`, `enemy-makers` |
| `2:B46A-B478`, the level's list of enemies is read | read with a wrong screen or offset, any byte could become a type | **`7:E740`** | the offset `$82` always belongs to the screen `$64`. In the few instructions where it doesn't (`7:DC7C-DC8D`) nobody reads the list | `enemy-makers`, `flow`, `draw-scroll` |
| `7:D0AE`, `7:D0B8` `sta $07C0,x`, colours | the loop ends only if X **equals** `$02`. If it missed that, X=58 to 7B reaches `$0818-$083B`, which is `$18-$3B` again | **all flags** | `$02` is 10 or 20, and X is compared at multiples of 4 | `load` |
| `7:C4B2 C4BE C4C1`, points | the same mirror, from Y=35 on | **all flags** | Y is twice the player, 0 | `player`, `enemy-loop` |
| `7:CF25`, `7:CF4D` | with `$3B` not 0 the game goes to the end of the level, and a game over counts up `$30` | **`$2C`, `$30`** | `$3B` is 0 at both | `flow`; the table (`$3B`=0) |

# 2. A wild jump or a broken stack

From here the CPU would run bytes that aren't code, or not the right code. That could do anything, the end of the stage among it.

| Place | What would go wrong | Could hit | Why it doesn't | Rests on |
|---|---|---|---|---|
| **`7:C0AF-C0B5`, the end of a frame's work** | `$1B` is 0 again, but four bytes still lie on the stack. An NMI here runs a whole frame on top, and that one's end can be hit again. From 96 bytes on, `2:B52A` and `2:B52F` write over a return address | **the stack, a jump** | **Nothing in the code prevents it. The claim stops where S falls below `BD`**, so it isn't covered. Ten deep by buttons is TESTED, without harm | the stop `C060` with S below `BD`; above it `nmi` |
| `0:8D0E`, the bridge's last part | the bridge gets routine 6 for a few instructions. Its table has 5. A jump in that moment would run data at `0:A720` | **a jump** | it is set to 2 in the same call (`7:E81F`) | `enemy-types` |
| `7:C183`, all sound off | an NMI in it may leave bank 1 mapped. Code from any other bank that is called next would be sound data | **a jump** | its callers go on in bank 7 and map a bank themselves. Those that don't, the destroyed door and the walk at the level's end, lie behind the first stop | `flow`, `title`: they close with "any bank" behind it |
| `7:C149 C1A3 CA5B E198 E1A3`, the bank before | the bank is kept in `07EC`, right behind the draw list and the scores. A list too long would change it | **a jump** | the list ends at `$0765` at the latest | `draw-write`, `draw-scroll`, `load` |
| `7:C24A`, `7:CE32`, `7:D4B0` | jump tables without a check of the number: `$18`, `$2C`, the player's state | **a jump** | the numbers only take values that the tables have. `7:D511` and `7:D568` count the state up, each in one state only | `flow`, `player` |
| `6:B989`, `6:BA42`, a player's bullet | a bullet's routine 3 lies behind its table; bit 7 in its kind too (`6:B68A`) | **a jump** | counted up from routine 0 only; `6:B68A` is for indoor levels | `player` |
| `6:B529-B54B`, the laser | takes four slots, even if other bullets are in them: kind and routine might not fit for a moment | **a jump** | each slot is cleared before its kind is set | `player` |
| `7:E33E`, a weapon is picked up | old weapon and new one are put together with OR: two weapons could make a third that doesn't exist, 05 or more | **a jump** at `6:B43E` | only "rapid" keeps the old number, and it has none itself | `enemy-loop`; `player` for the jump |
| `2:B534`, the maker of soldiers | a state `$79` above 2 lies behind the table | **a jump** | stays 0 to 2 | `enemy-makers` |
| `1:8285`, `1:849F`, the sound's jumps | a second NMI between the store of the address and the jump would play sound itself and leave another address | **a jump** | the sound is done long before the next NMI, and `$1B` keeps the inner one quiet | `engine`, `nmi` (time) |
| `1:862D/8633`, `1:845C/8463`, the next note | the place in the sound's data is stored in two halves. In slot 3 a new low half with the old page would, two bytes on, lead to `$0384`, into RAM | the sound's cells, then anything | nobody reads it between the halves: the slot in work is known (`0120`) | `engine`; the table (`unless`) |
| `1:80DC` with `$0120` | it numbers the sound's slots; the stores from `0100,x` on would reach the stack with a wrong number | **the stack** | 0 to 5 | `engine`; the table |
| `1:8546` `sta $011E,x` | in slot 5 it would store to `$0123` | the sound's channel | slot 5 never gets there: its sounds are all effects | `engine` |
| `7:C0D3`, end of an unfinished frame's NMI | the bank comes from the stack | **a jump** | the handler pushed it itself | `heads`, `title-sound` |

# 3. The draw list at `$0700`

It is written during a frame and drawn by the next NMI. Too long, it reaches the bank bytes `07EC 07ED`. Badly formed, it is drawn too slowly, and a second NMI comes too early.

| Place | What would go wrong | Could hit | Why it doesn't | Rests on |
|---|---|---|---|---|
| all writers, `7:C591-C6B4 CB0D CB8C-CBBF CD0A DE85-DEA9 DF6B-DF7B` | from length `EC` on: the bank bytes | **a jump** | at most 65 bytes and the last 0: the writers look at the length first, and scroll and text are only used on an empty list, or a known one | `draw-write`, `draw-scroll`, `nmi-parts` |
| `7:CBC9-CC3E`, the drain | a wrong count makes it run longer than a frame; the next NMI then finds `$1B`=0 and runs a whole frame on top (TESTED, with a made-up list) | the stack | one of 119 known lists; 1,600 cycles at most | `draw-drain`, `nmi` |
| `7:EA93`, `inc` at `7:EAA0`, the ground under the bridge | at 32 other heights a bridge at the right edge would clear two bits of the list's first byte | `$0700`: a wrong list | both bridges stand at height 80, by the level's data. The highest byte is `$06E4` | `enemy-types`, `enemy-makers` |
| `7:DF48` with `$60`=20 | six groups behind a header that says seven | a wrong list | `$60` is below 20 there | `draw-scroll` |
| `7:CF1F`, a game over | sets the drain to text, though the list may be one of play | a wrong list | it stores 0 as the list's first byte: the drain ends at once | `flow`, `draw-drain` |
| `7:C2C3`, a demo ends by its time | the same without that 0. The drain might run for ever | a hang | **not covered:** it lies behind the stop `7:C2B1` | the stop. It writes only `$08` and `$09` (READ) |

# 4. The scroll to the wall

| Place | What would go wrong | Could hit | Why it doesn't | Rests on |
|---|---|---|---|---|
| `7:E14E`, the picture scrolls by itself | it has to begin at pixel A0 of screen 0B exactly. Else it ends beside the screen's edge, and the next screen is wrong | the list of enemies, thus types | a player can't get beyond A0 before it begins | `flow`, `player`, `draw-scroll` |
| the last life lost while it scrolls | the picture goes on behind the wall while `$29` counts down | screen 0D, which has no data | it moves at most 96 pixels, less than a screen. It can't happen anyway, by 3 frames (READ) | `flow`, `draw-scroll`: it's allowed there |
| `7:DCAE`, the screen after the next | from screen 0C it reads behind the table of screens | `0600-06FF`, the picture | only at pixel 80 of screen 0C; 60 is the most | `draw-scroll` |
| `7:DA4A` `sta $68`, pixels to scroll | anything but 0 and 1 breaks list and screen count | the list, the screen | the speed is 0 or 1; the extra speed `$D4` needs an enemy to stand on | `player`; the table |
| `7:D612 D646 D7DB`, the walk behind the level's end | begins by bit 7 of `$3B` | the player's place | `$3B` is 0 | `player` |

# 5. Would do little

| Place | What would go wrong | Why it doesn't, or doesn't matter | Rests on |
|---|---|---|---|
| `7:EDCE`, no free slot: X=`FF` | a new enemy or bullet would be stored behind its arrays | each caller looks at the flag, or takes an occupied slot | `enemy-types`, `enemy-makers` |
| `6:B569-B57B`, the search for a bullet's slot | behind a failed search X is one slot too far: another array | all callers look at the flag | `player` |
| `7:E3BB-E3C5`, the laser's first part | the loop ends by equality only | it starts at or below the part that hit, which ends it | `enemy-loop` |
| `7:E401`, the sound of a hit | a soldier counts the byte up that picks the sound: behind a table of five | a soldier makes no such sound; a new enemy's byte is cleared first | `enemy-loop`; the table (`0548` with `0598`) |
| `7:D0AE` with `$36` at a later title | the first NMI loads as many colours as `$36` says; with many it takes too long | 0, 10 or 20 | E, the condition of `begin` (READ, TESTED) |
| `7:CFE1`, Start after the last game over | the title comes while the game over sound still plays | an ordinary state in the map from power-on. The second beginning leaves it out | `flow`; `pieces/flow.md` |
| `7:E1D7`, a branch meant to be always taken | with Y=0 it would fall into the players' collisions | never runs in level 1 | `draw-scroll` |
| `7:CE6D`, the level's header | with another level's number it would copy other bytes | `$30`=0 | `flow` |
| `1:AED9-B025`, the sprites' buffer | with an offset that is no multiple of 4 it writes up to `$0302` | only numbers of pictures lie there. The map allows it | `nmi-parts` |
| `2:B0A2`, the picture of a step | its number has no bound in the map | only a byte of ROM is read | `player` |
| `7:C12C`, RESET | clears the pointer that it uses itself | with the same 0 | `nmi` |

# 6. Every risky store, jump and bank switch has a piece

`risky.tsv` lists 715. Each was looked up in the pieces' maps of 2026-12-28 (TESTED by a script: does a contract that isn't assumed have a row there?).

- **All 87 places with a local reason are in a piece.** No hole.
- **Three others are in none:** `1:8307`, `1:859E`, `7:E1CC`. All three carry commands that stage 1's data doesn't have: two of the sound, one of the packed screens. Pieces that closed (`engine`, `draw-scroll`) go through their routines and never get there.
- For `enemy-types` its map wasn't at hand; its places were looked up in the enemies' map from before they were cut in three.

| Piece | Local places |
|---|---|
| `player` | `6:B54B B58F B59C B5A1 B5E5 B5EE B6C7 B6CD B6D3 B6D9 B7F1 B7FB B810 B87D B882 B888 B88D B989 BA42`, `7:D511` |
| `player` and `enemy-loop` | `7:C4B2 C4BE C4C1 C4E8 C4FA C4FD C502 C50C D568 E3CF E3D4` |
| `enemy-loop` | `7:E33E` |
| `enemy-types` | `7:E678 E793 E81F EAE4 F30C` |
| `enemy-makers` | `2:B478 B4A4 B725 B784`, `7:EE10 EE19 EE34 EE75` |
| `draw-write` | `7:C1A3 C591 C599 C59D C5A5 C5AB C5B1 C699 C69F C6A6 C6B4 CAB7 CB0D CB8C CB97 CBBF CD0A` |
| `draw-scroll` | `7:DE85 DE92 DE9C DEA9 DF6B DF71 DF7B E198 E1A3` |
| `load` | `7:C9C0 CA5B D0AE D0B8`; with `draw-*` `7:C149` |
| `flow` | `7:C494 CE6D` |
| `nmi` | `7:C12C` |
| `start`, `heads`, `engine` | `7:C0D3 C164 C173 C179 C18D`; `1:8285 849F 8546` |

**Where it comes from:** `risky.tsv`; `pieces/enemy.md`, `player.md`, `draw.md`, `nmi.md`, `flow.md`; `docs/research/second-reading.md` and `survey-risky-code.md`, two readings from before the map.
