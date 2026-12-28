Reviewed by fable on 2026-12-26; read at contra `e039167`, nes-contra-us `687d651c`

# The title's demos of levels 2 and 3: three open hazards, and what else is new there

Read on 2026-12-26 from `nes-contra-us/baserom.nes` (SHA-256 `26541a55…`) with the addresses of `contra.dbg` (`e66a8329…`), disassembly at `687d651c`. It answers `docs/research/second-reading.md`, 7.4, 7.6 and the dragon's arm in 3.3.

| Hazard | Verdict |
|---|---|
| **1. `7:DDEC`** | **Bounded.** The index is `$08` to `$0B` of 13 entries for every `$30` ≤ 7 (`$08` or `$09` in the indoor levels). The bank race can't start there in a demo, and would do nothing if it did. No demo run got there |
| **2. Zero count at `7:C6F8`** | **Impossible from the bytes,** even if the enemy bytes that choose the entry are unknown |
| **3. The dragon's arm** | **A real bug of the game, but not seen in a demo:** no run came near the dragon. It hangs the game, or the game runs on while the arm rewrites bytes of other enemies. I found no way from it to a flag, but the second case isn't closed (4.3). For a map that has to cover the arm it is **open**: sets for single bytes don't close `0:9BA7` either |

**Two corrections to `second-reading.md`** (4.3 and 7.4): the demo of level 2 runs `2:B2A6`, but not `7:DDEC` and not `2:B301`. Both need the boss screen.

**One change of the plan's words** (section 5), which **needs the user's word**: the final theorem's exception "a demo reached a boss's *end*" becomes "a demo reached a boss's *screen*". That takes hazards 1 and 3 and the rows marked "Boss" in section 6 out of the map. It is a weaker theorem.

Labels: FACT = read from the bytes or computed from them by a script. TESTED = seen in runs of our core. INFERENCE = my reasoning. "Slot" is an enemy slot 0 to 15. Routine numbers are the values in `$04B8,x`, so 1 is the first entry of a table.
As in `second-reading.md`, everything here takes an intact stack (S) for granted.

# 1. How far a demo gets

**Length: FACT.** `5:B36C-B39D` reads a new pair (buttons, count) when `$5A,x` is 0, on odd `$1A` only, and ends at `$FF` for either player. `$5A-$5F` and `$1A` start at 0 (`7:C41C-C425`). So a count of n ≥ 1 lasts 2n logic frames, and 0 lasts 512. The five zeros (`5:B430 B432 B434 B4F8 B630`) are all in the longer table of their level, and the shorter of the two tables decides:

| Demo | Tables | Logic frames in play | Seen |
|---|---|---:|---:|
| Level 1 | `5:B3DE`, `B438` | 1,610 | 1,611 frames |
| Level 2 | `5:B48A`, `B4FC` | 1,616 | 1,617 |
| Level 3 | `5:B540`, `B5B2` | 1,644 | 1,655 (some logic frames overran) |

- **Buttons don't steer it (FACT).** `5:B3A1` and `B3A3` overwrite `$F5,x` and `$F1,x` for both players before the game reads them. Start or Select on pad 1 ends the demo (`5:B35E`, `7:C3BC`). It also ends when both players are out (`7:CF9A`).
- What is left to vary is time, by way of `$34`: it is set to 0 (`7:C427`), then the idle loop adds to it.

**Distance: TESTED.** Two sweeps:
- `contra consoles`, 144 consoles, 14,000 frames without buttons, which is each demo twice.
- 256 runs of each demo with `$34` set to each value once, on the third frame after the demo's start (one console).

| Demo | Farthest, of the 256 runs | The boss needs |
|---|---|---|
| Level 1 | `$64`=4, `$65`=`$70` | `$64`=`$0B` |
| Level 2 | `$64`=1 in all runs | `$64`=5 (`$58`, from `2:B339`) |
| Level 3 | `$64`=2, `$65`=`$53`: 563 pixels | `$64`=7, `$65`=`$A8`: 1,848 pixels (`2:B9A4`) |

- In all 912 runs `7:DDEC`, `2:B301`, `0:9941` (dragon's mouth) and `7:E740` never ran. The sweep of `$34` looked for the arm at `0:9A9C`, the consoles at `0:9AC5`: never either.
- This is no proof. Counting frames alone doesn't exclude level 3's boss: a vertical scroll can be 6 pixels a frame (`7:DA6A-DA87`, speed at least -5.94 from `7:D6E8`).

# 2. Hazard 1: `7:DDEC` and the index it hands over

**The way there (FACT).** `7:CEF7` → `7:C1E9` (bank 3) → `7:DC4B` → `7:DC56` (`$41`=0, `$40`≠0) → `7:DD5F` (`$37` bit 7) → `7:DD65` (`$61` bit 7) → `7:DDC3`. Then `$65` has to become 4 (`7:DDCD`) and `$64` has to become equal to `$58` (`7:DDE1`).

**The index (FACT).** `7:DDEF-DDF4`: A = (`$30` >> 1) or 8, handed to `7:C8C6`. It reads the pointer at `7:C8E3` + 2A, which has 13 entries.

| `$30` | A | List |
|---|---|---|
| 0, 1 | `$08` | `7:C93B`: `03 04 13 08 FF` |
| 2, 3 | `$09` | `7:C940`: `03 04 13 08 09 FF` |
| 4 to 7 | `$0A`, `$0B` | `7:C946`, `7:C948` |
| 8, 9 | `$0C` | `7:C94B` |
| `$0A` to `$0F` | `$0D` to `$0F` | no pointer: index `$0D` reads `$1303`, the first two bytes of a list |

- **Bad states:** only `$30` ≥ `$0A` with an index past 12. A wrong list picks a wrong bank and stream, and may not end.
- **Fact that excludes them:** the set `$30` ⊂ 0 to 7. No pair with `$40` is needed. In demos the set is 0 to 2 (`7:C42B-C433`).
- The streams of this list end, and none has a repeat count of 0 (decoded by script: all 27 codes of `7:C950`).

**The bank race** (`second-reading.md`, 4.3)

- **It can't start in a demo (FACT).** It needs `play_sound` called from inside a lag handler's sound tick: percussion in slot 3 (`1:82BA 82C6`), `$57` ending in slot 1 (`1:866F`) or `$4A` ending in noise (`1:86B3`).
  - `7:CE4B` empties all six slots when the demo's level begins. After that, slot 3 is only filled by songs: codes `$26 $29 $2A $2D $2E $31 $32 $35 $36 $39 $3A $3D $3E $41 $42 $45 $46 $49 $4A $4D $4E $51`, by the sound table `1:88E8` (code `$01` is handled apart).
  - The level's song is skipped if `$1C`≠0 (`7:CEB4-CEBB`). The remaining callers with such a code come later than `7:DDEC` (`7:DDF9` with `$42`, `7:D019`) or belong to the title, game over or the ending. `$57` is played at `7:E743` only, among the places a demo of level 2 has.
  - TESTED: `$0109` (slot 3) and `$0107` (slot 1) were 0 at the end of every frame of play in the 768 runs.
  - **Fact for a map:** `$0109`=0 and `$0107`≠`$57`, as sets, on the entries with `$1C`=1.
- **It would do no harm (FACT).** With `$07ED`=1, bank 1 stays mapped from `7:DDEF` on. All code up to `7:DE13` is in bank 7, and so are its tables: `7:C8C6` picks each bank itself (`7:C9C0`) and puts bank 1 back (`7:CA5B`); `7:D081` reads `7:D225` and the palettes behind it. Then `7:CEFA` → `7:C1C9` maps bank 0.

**Verdict: bounded, by the set of `$30`.**

# 3. Hazard 2: a count of 0 at `7:C6F8`

**Where the count comes from (FACT).** k = `$10` and `$7F`; Y = 5k, plus 1 if k ≥ `$40` (the carry of the second `asl` at `7:C706`); the byte is read at (`7:C79F` + 2 × `$30`) + Y, in bank 3. Bit 7 clear means 2 rows, set means the low 3 bits (`7:C71A-C721`).

**What a 0 would do (INFERENCE from the bytes).** `dec $14` runs from 0 through `$FF`, so 256 rows of 4 bytes: X goes around the page four times and all of `$0700-$07FF` is overwritten.
- No flag, but `$07EC` is among them, and `7:C1B6` restores the bank from it. The enemy code goes on in bank 0's address range with a wrong bank: a wild jump.
- The drain would then read counts that are tile numbers, which breaks assumption T.

**Which k can give 0 (FACT, all 128 tried)**

| `$30` | Table | k with bit 7 set and low bits 0 |
|---|---|---|
| 0 | `3:8001` | `$16 $23 $2B $33 $3B $3E $49 $56 $5E $66 $6E $71` |
| **1** | `3:86E1` | **`$31`, `$64`** (both read `3:87D6` = `$80`, tile data behind the table) |
| 2 | `3:8EF8` | none |

**Which k are handed over.** Six calls lie outside the enemies of levels 5 to 8, all in bank 0, all by way of `7:EBA4`, `7:EC08` or `7:EC0A`, in types `$13` and `$14` of level 2:

| Call | `$10` | Index byte |
|---|---|---|
| `0:90AF` | `$84` | - |
| `0:90D1` | `0:90EB` + Y: `85 88 89` | `$0568,x`, 0 to 2 (`0:90D6-90DE`) |
| `0:910A` | `$83` | - |
| `0:917F` | `$84` or `$80` | - |
| `0:91B7` | `0:91CC` + Y: `85 86 87` | `$0568,x`, 0 to 2 (`0:91BC-91C4`) |
| `0:920D` | `0:9233` + Y: eight codes, `81` to `8A` | `$05C8,x`, 0 to 3, plus 4 for a big core |

- So k is 0 to `$0A`. The eleven entries `3:86E1-3:8717` all begin with `$00`: always 2 rows.
- **It holds without the index bytes too (FACT):** for *every* Y from 0 to 255, none of `0:90EB+Y`, `0:91CC+Y`, `0:9233+Y` gives k = `$31` or `$64`. The most rows are then 5.
- `$05C8,x` in level 2: both kinds of core in its data (attributes 3 and `$0B`) start with 0 (`0:9163`). After the last step it is `$FF`, and the routine is 6; `7:E99A` never sets it back to 5.

**Facts for a map:** `$30`=1 when `7:C70A` runs, and nothing about the slots. Or the two index sets above, and nothing about `$30`: for k ≤ `$0A` no entry of the tables of levels 1 to 3 gives 0.

**Size of the buffer.** The other writers in demos use constant counts (`7:C599 C687 C841 CCEF CD78 DE2A DEC5 DF56 DF9D`; `7:C6CD` holds `02 01 01 02 02 02`).
- Level 2: fence 69 (`$45`), then one write of 17: `$56`. Or a write that starts at `$4F` at most: `$60`; or one of 38 that starts at `$3F` at most: `$65`.
- Level 3: at most 6 pixels a frame, so one row and one attribute row, 50 bytes; then guarded writes: `$65`.
- With the last 0: `$66`, as in level 1. These numbers use the index sets above. Without them a write can have 5 rows, 29 bytes, and end at `$6C`, which is still far from the page's end. TESTED: at most `$46` and `$54` at the end of a frame.

**Verdict: bounded by the bytes of the table.** So 7.6 is closed for levels 1 to 3, and with it the extra condition on T in 5.4 (given S).

# 4. Hazard 3: the dragon's arm

## 4.1 What the code does

Type `$15`, table `0:9A8C` (8 entries), destroyed → 5. An arm is a chain of five slots, linked by `$05D8,x` (next, away from the body) and `$05E8,x` (previous). The shoulder has previous `$FF`, the hand next `$FF`. Only the hand can be destroyed: HP `$10` (`0:9AF6`), all others `$F1`.

| Place | Follows | Does to the other slot |
|---|---|---|
| `0:9B0E-9B15` | next | routine + 1, on the frame in which the fifth orb is made |
| **`0:9BA7-9BB3`** | next, from the shoulder | **routine + 1 with no look at it** |
| `0:9B93-9BA0` | previous | sets `$05C8,y` to 1 and `$0538,y` to 0 |
| `0:9C91-9CAA` | next | sets the timer `$05C8,x` |
| `0:9CF2`, `0:9D08`, `9D11-9D21` | the hand, from `$0518` of the shoulder; then previous | reads |
| `7:F4D9` | next | reads |
| `0:9D28-9D4F`, `0:9D55-9D7C` | previous, then next | `$05B8,x` ± 1 |
| `0:9D90-9DA2` | next | timers and position index |
| `0:9E56-9E87` | next | `$0508 $0324 $033E,x` |
| `0:9EE4-9EED` | previous | `7:E974`: destroyed routine, only upwards |

## 4.2 The bug, step by step

The arm stretches out in routine 3. When the orb next to the shoulder has made its 16 steps, it advances the whole arm (`0:9BA7`).

1. Frame F: a bullet destroys the hand. Routine 3 → 5 (`7:E99F`), after the hand has had its turn.
2. The orb next to the shoulder advances the arm **before the hand's next turn**: the hand goes 5 → 6, the others 3 → 4. Slots run from 15 down, so this is frame F+1 if the orb's slot is above the hand's, and frame F if it is below. One frame is possible, no other.
3. The hand skips routine 5 (`0:9EDD`), which would have destroyed the others. It explodes (6, 7, 8) and its slot is freed. `$05D8` keeps `$FF`, so nothing goes wrong yet.
4. The arm's last orb still names the slot, and its walks go on writing there: first the explosion's bytes, then those of the empty slot.
5. A new enemy takes the slot. `7:EE40` sets its links to 0, so the chain goes on to slot 0. Now it depends on where the chain ends:
   - **Ring:** if slot 0 has link 0, it names itself. The next walk never ends.
   - **No ring:** if the chain gets to an orb of the *other* arm, it ends at that arm's `$FF`. The game runs on, and the walks rewrite bytes of all slots on the way.

**The ring: TESTED, in a made-up state.** In the demo of level 3 I put a shoulder into slot `$0D` by `--poke` at frame 5400, with `$84`=1. The game built the arm `$0D-$0F-$0E-$0C-$0B`. Its advance came in frame 5527. Setting the hand's routine to 5 and its HP to 0 before frame:

| Before frame | Hand | Rest |
|---|---|---|
| 5526 or 5528 | 5 → 6 by its own routine 5 | all destroyed, slots free |
| **5527** | **5 → 6 by `0:9BA7`**, 7, 8, free at 5565 | stay at 4 |

In the last case a new bullet took slot `$0B` in frame 5854. In frame 5855 `$1A` stood still, with the CPU in `0:9DBB` when the NMI came. Between the end of that frame and the end of frame 6400, only sound cells and stack bytes differ; `$18 $30 $2C $3B` stayed. The lowest push was `$01DD`: one lag handler at a time.

**No ring: TESTED, in a made-up state.** The same pokes, with a second shoulder in slot 0. The arms were `$0D-$0F-$0C-$0A-$08` and `0-$0E-$0B-9-7`. The hand in slot 8 was hit before frame 5527.
- It went 5 → 6 by `0:9BA7`, and its slot was free from frame 5565. The first arm's walks kept writing to it.
- In frame 5854 a bullet took slot 8. The chain now ran through slot 0 along the whole second arm. In the same frame `0:9E37` counted the bullet's `$05B8` from 4 to 3, and then on through 0 to `$3F`.
- **That byte is the bullet's index at `0:816E`** (6 entries at `0:81D8`). It fetched picture codes from beyond the table: `$79 $B0 $E7 $E8` and others.
- For `$E7` the pointer at `1:AEF2-AEF7` is `$FA01`, in bank 7, with a count of 255 tiles. For `$E8` it is `$32EE`, which is PPU registers: `1:AF29-AF63` read `$2004`, `$2007` and addresses where nothing answers.
- From about frame 5998 nearly every logic frame took 3 frames. The demo ended in frame 8868, and the title and the next demos ran.
- In 24,700 frames `$18 $2C $2D $30` were written only at their usual places, and `$1C`, `$3B` never changed. The lowest push was `$01DB`.

## 4.3 Which states are bad

| Kind | State | Result |
|---|---|---|
| **Endless loop** | a ring in the links that a walk enters | the logic frame never ends, `$1B` stays 1, lag handlers only. A hang, no skip |
| **Foreign bytes** | from the bad frame on, with or without a ring | `$0538 $05B8 $05C8 $0508 $0324 $033E` of the slots on the chain get the arm's values |
| **Store to a flag, directly** | none | FACT: the stores here with a link as index have bases `$0324` to `$05E8`. With **any** X or Y they end at `$06E7`: no flag, no draw buffer, no `$07EC` |
| **Store to a type** (`$0528-$0537`) | a link of `$20-$2F` at `0:9E6F`, or `$70-$7F` at `0:9BA7` or `0:9EEA` | then a wild dispatch |
| **Jump** | `0:9BA7` on a slot that is not in routine 3 or 5 of type `$15` | that slot's routine + 1, possibly past its table. A slot in routine 0 stays so (`7:E78E-E791`) |

**Can they come up?**
- **Bad links: no (FACT).** In level 3, `$05D8,x` is written by soldiers (0 to 2, `$FF` within a call), snipers (0 to 6: `0:8A80 8B2E`), the mouth (0 to 2), the arm (a slot number or `$FF`) and `7:EE40` (0). `$05E8,x` by soldiers (0 to 2), snipers (0 to 3; `$FF` within a call for attribute 0, which is all that level 3's data has: `0:89DD`, `0:8A8C`), the arm, and `7:EE43`. Any value can come from `7:ED76` (`$05D8`), `0:8025`, `0:8075` and `0:9035` (`$05E8`). The first three run only with `$40`≠0, the last is the grenade of level 2. The one copy, `0:9B51-9B5F`, takes `$05C8` of the shoulder, which holds a slot number in routine 2.
  - So both are in {0 to `$0F`, `$FF`}. A soldier's count of turns stops at 2, because both places that add to it test it first (`0:8740` and `0:87C2`, the test at `0:879E-87A3`).
- **Jump past the table: not by this bug (FACT, by reading).** `0:9BA7` runs once for an arm. A hand destroyed earlier has set all others to 5 (`0:9EE4`), so no orb is left in routine 3 to run it. In the one bad frame the hand goes to 6 of 8. No link is stale before that frame.
- **The ring, and the chain into the other arm: yes,** in level 3 with a dragon.

**What the foreign bytes can do.**
- **No dispatch reads them (FACT):** enemies are dispatched by type and routine (`7:E678`); `7:F3A9` is masked.
- **As a direct index (CHECKED by a script over bank 0 up to `0:9EF4` and bank 7: loads of these six bytes into X or Y, or into A and then moved there):** they pick table entries to *read*. The one that leads to a store is `0:9B51-9B5F`: `$05C8` of a shoulder in routine 2 becomes a link. That matters only if the second arm is still being made when the first one has gone bad.
- **A picture code can be anything,** as the test shows. `1:AE9D` then reads anywhere, registers too, but stores only to `$0200,x`, which stays in its page. One picture has at most 256 tiles.

**Open:**
- What the values do after a detour through the zero page (positions in `$08/$09`, aim in `$0A-$0C`, the bullet's kind from `0:8855`). I read these places but have no complete list.
- Any new enemy in the slot other than a bullet: a soldier, sniper, diver, mortar or rock wasn't tested.
- Assumptions S and T in these slow frames. In the one run the stack was no deeper than usual; nothing bounds it.
- So "no way to a flag" is what I found, not something that is shown.

## 4.4 Real?

- **In a normal game of level 3: yes.** `nes-contra-us/docs/Bugs.md`, 4, describes a two-player movie in which it happens; I didn't replay the movie. It is after stage 1, so it says nothing about our claim.
- **In a demo: not seen,** and not excluded by proof. The dragon would have to appear; section 1 has the distance.

## 4.5 What a map would need

- Stores: the sets above for the 32 link bytes, and for `0:9B54` that `$05C8` is a slot number *while the slot is of type `$15` in routine 2*. That is a statement about three bytes of one slot; other types keep positions there.
- `0:9BA7`: "whatever the link of an orb in routine 3 names is an orb in routine 3 or 5". The index is itself a RAM byte, so no set says this, and a pair (link of p, routine of c) needs one instance for each pair of slots, for as long as the arm stretches. After the bad frame it is false, and the later walks must not need it: for direct stores they don't, by the bases above.
- The sets that section 6.5 asks for, `$05B8` of a bullet for one, are false after the bad frame. What reads them has to be safe for any value.
- The walks need no bound on their number of rounds: a loop that never leaves is fine for the invariant.

**Verdict: open for a map that includes the dragon. No flag was hit in the two made-up runs. Not reached by a demo in any run.**

# 5. A cheaper exception

**Plan of record for T3, unless the user says no: it changes the theorem's words, so it needs his word.** For T1 and T2 the question doesn't arise: there the demos of levels 2 and 3 are stops themselves. The reasoning below is INFERENCE from the bytes.

Take the stop "in a demo, a boss's screen begins" in place of "a demo reaches a boss's end":
- outdoor levels: `7:E152` (stores `$FF` to `$58`) with `$1C`=1;
- level 2: `7:DDE5` (sets `$40` to `$80`) with `$1C`=1.

Hazard 1 and `2:B301` drop out. The dragon needs one more fact: type `$14` and `$15` appear at `$64`=7, `$65` ≥ `$A8` and `$C0` (`2:B445` drops bit 0 of `$C1`), but `7:E152` comes at `$65` ≥ `$C0`, and only when a player next rises above Y=`$50`. Until then the arm is only an idle shoulder: `0:9AC8` waits for `$84`≠0, which `7:DCE8` sets at the end of that scroll. So it also needs "`$84`=0 while `$58`≠`$FF`", a pair, or simply the set `$84`={0} before the stop.
The exception then reads "or a demo reached a boss's screen". It can't concern a game that somebody plays either.

# 6. What else is new in levels 2 and 3

"New" = a value or a table that level 1 never has. **Need:** what excludes a bad read. *none* = every value of the byte is safe, because it is masked, or only picks a number, a picture or a delay. "Boss" = only on a boss's screen, not reached by any demo run.

## 6.1 Dispatches

| Place | Value | Entries | Need |
|---|---|---|---|
| `2:B2A6` indoor player | `$BC,x`: 0 to 3, 5; 6 when dead | 8 | set for `$BC,x`. Written at `7:D66D` (3), `D6AF` (2), `D70B` (0 to 2), `D73B` and `D841` (5), `D832` (1), `D88E` (0); dead: from `7:D5E8` = `04 04 06`. TESTED: 0, 1, 2, 3, 5, 6 |
| `2:B301` indoor boss, Boss | `$BC,x`: 0 to 4 | 5 | **pair.** 5 would jump to `$D8B5`, 6 to `$3F29`. 5 comes from `7:D841` if `$D0,x`≠0. So: `$40`=`$80` and `$D0,x`≠0 only with `$CA,x`≠0. Holds: `7:DDD1` and `DDD3` raise both `$CA` when the screen begins, and `7:D66F-D677` clears both before `$D0` is read; `7:DB19 DB1F` clear both for a new life |
| `6:B43E` fire | `$08` + 5: 5 to 9 | 10 | set `$AA,x` and `$0F` ≤ 4 |
| `6:B989` bullet | (`$0388,x` and `$0F`) + 6: 7 to `$0B`; `$0438,x` 0 to 2 | 12; 3 | as in level 1. All indoor tables have 3 entries (`6:B9C2-B9DF`), so a bullet that lives through a change of `$40` is safe |
| `7:F3A9` bullet speed | 4 to 7 | 9 | none, masked |
| `7:E678` enemies | below | below | routine by type, as in level 1 |

**Enemy tables (FACT, by reading them; `second-reading.md`, 3.3, ran the same types by script).** `$80/$81` = `$E6CE` in level 2, `$E6F0` in level 3.

| Type | Table | Entries | Destroyed → | | Type | Table | Entries | Destroyed → |
|---|---|---:|---:|---|---|---|---:|---:|
| **Level 2** | | | | | **Level 3** | | | |
| `$11` roller | `0:8F82` | 5 | 3 | | `$10` rock | `0:97E5` | 2 | 2 |
| `$12` grenade | `0:8FC9` | 6 | 4 | | `$11` flame | `0:983C` | 2 | 2 |
| `$13` wall turret | `0:908C` | 8 | 5 | | `$12` rock cave | `0:9857` | 3 | 2 |
| `$14` core | `0:9110` | 10 | 5 | | `$13` falling rock | `0:987D` | 6 | 4 |
| `$15` soldier | `0:92BA` | 7 | 3 | | `$14` mouth, Boss | `0:9918` | 9 | 6 |
| `$16` jumping | `0:9370` | 8 | 3 | | `$15` arm, Boss | `0:9A8C` | 8 | 5 |
| `$17` launcher | `0:945A` | 7 | 3 | | `$0B` mortar | `7:F1C4` | 9 | 4 |
| `$18` group of 4 | `0:9531` | 8 | 4 | | `$0C` diver | `7:F13B` | 6 | 4 |
| `$19` soldier maker | `0:8D19` | 3 | 3 | | | | | |
| `$1A` roller maker | `0:95C2` | 3 | 3 | | | | | |
| `$10` eye, Boss | `0:8E67` | 7 | 4 | | | | | |
| `$1B` ring, Boss | `0:8F35` | 5 | 3 | | | | | |
| `$08` cannon, Boss | `7:EFB7` | 8 | 5 | | | | | |
| `$0A` plating, Boss | `7:F077` | 7 | 4 | | | | | |

- Types in slots, from the data (`2:B8B6-B90C`, `2:B921-B9AE`) and the code that makes enemies (`0:8D8C-8D94 8DB6 95CD-9620 970E 9754`, `0:9878`, `7:F1A6 F27C`): the ones above, 0 to 2, and in level 3 also 3 to 7. `$1C` to `$20` are never made in level 2.
- **`$14` at routine 6 and `$10` of level 2 at routine 5 lead to `7:E740`** (`0:9922`, `0:8E6F`). These are the two boss ends.
- Double advances in one call are safe: grenade `0:9086-9089` 3 to 5 of 6; plated core `0:9193-919D` 2 to 4 of 10 (level 2 has no plated core).
- **Soldiers fire in level 3 only:** routine 4 (`0:8803`) needs attribute bits 2 or 3. Level 1's data and its generator (`2:B7CB`, row 0 of `2:B80F`) give 0 there.

## 6.2 The one store that could reach a flag

| Place | Address | Need |
|---|---|---|
| **`7:CDA8`** fence of level 2 | `$0700` + `$21` + 5 + (0 to `$3F`), by `($12),y` | `$21` < `$A8` at `7:CD71`. From `$A8` it overwrites `$07EC`, from `$BC` the mirror of `$00-$11`, from `$CE` its own pointer `$12`, and from `$D1` a flag, `$1C` (by a script over all 256 values and five offsets). The set is {0}: the drain has just cleared it, and nothing before `7:CEF7` writes the buffer |

Level 1 never runs it. `second-reading.md`, 1.2, has it too.

## 6.3 Tables by level or screen

| Place | Index | Size | Need |
|---|---|---|---|
| `5:B380 B385` demo input | 4 × `$30` + 2 × player: 0 to `$0A` | 12 bytes | **`$30` ≤ 2 in a demo.** With 3 the pointers are `$2100` and `$0301`: it would read PPU registers. That needs a boss's end in a demo (`7:CF4D`), where K has stopped |
| `5:B38C B395` | `$5E,x`: even, up to `$80` | ends at `$FF` | none: any byte is a button value or a count |
| `7:DDAA`, `7:E169` → `7:E174` screens of level 2 | 0; then 4 × `$64` + 1 + `$65`: 1 to `$14` | 24 pointers at `2:8206` | sets `$64` ≤ 4, `$65` ≤ 3. Boss: 0 of 2 at `2:9013` |
| `7:DD31`, `7:DC38` → `7:E174` screens of level 3 | `$64` + 1 ≤ 9 | 10 at `2:84CE` | set `$64` ≤ 8. It becomes 8 at the end of the boss's scroll, `$65` ≤ `$15` |
| `7:E181-E1D7` unpacking | - | `$38` or `$40` bytes | none for flags: `$0600,x` stays in its page. FACT: every screen of both levels ends exactly at its size |
| `2:B42B` enemy data | 2 × `$64` | 6 (`2:B8AA`), 10 (`2:B90D`) | `$64` ≤ 5, ≤ 8 |
| `0:8D3B` soldier maker | attribute × 2, bit 7 drops out: 0 | 2 pointers | attribute 0 of type `$19`, from the data (type and attribute of a slot) |
| **`0:8D49`** its screens | 2 × `$64`: 0 to 8 | 5 pointers at `0:8DD3` | **pair:** no type `$19` lives when `$64` becomes 5. Otherwise the pointer is `$3042`, PPU registers. Holds: the last core destroys it (`0:9244`; its HP is `$F1`, not `$F0`) before `$37` lets the screen move |
| `0:8D55` its list | `$05B8,x`, back to 0 at an entry with bit 7 | 4 to 16 bytes | a wrong value makes one of types `$15` to `$18` with any attribute. Type `$18` × 4 at most: harmless |
| **`0:95E7`** roller maker | 2 × (attribute and 7): 0 | 2 pointers | attribute 0, from the data. With 2 or more the pointer comes from data; `00 00` makes it `$0000`, and `0:95F1-9626` could loop for ever |
| `0:95F4` its list | `$05B8,x`, 0 to `$38`, ends at `$FF` | `0:9634` | even values inside the list |
| `2:B54B` generator time | `$30` | 8 | level 2 has 0: no generated soldiers |
| `2:B6B4` its screens | `$64` - 1: 0 to 7 | 9 at `2:B7D7` | `$64` ≤ 9 |
| `2:B709` attributes | 4 × (0 or 1) + (0 to 3) | 28 | the screen's byte |
| `7:CCC5` other tiles | 5 × `$30`; level 3: `$5D` blocks of 32 bytes | 8 × 5 | `$30` ≤ 7. Level 2 has 0 blocks |
| `7:D074` palettes | 15 × `$30` | 9 × 15 | `$30` ≤ 8 |
| `7:D11D D127 D174` | `$72`: 0 to 2 in level 3, 0 to 3 else | 4; Boss: 8 at `7:D18A` | none: a palette number |
| `7:C54E` | 4 × (`$30`, or 8 if `$40` has bit 7) | 9 | `$30` ≤ 7; the pointer is only read |
| `7:C70E` | 2 × `$30` | 9 at `7:C79F`, the last never used | `$30` ≤ 7; hazard 2 |
| `7:E68D E981 EE63` | 2 × `$30` | 8 or 9 | `$30` ≤ 7 |
| `7:D4A5`, `7:D62C` | `$30` | 8 | same |

## 6.4 Tables by player state

| Place | New value | Size | Need |
|---|---|---|---|
| `7:D599 D5A9 D586 D621 D650 D8F2` | Y = 1 (Boss), 2 (level 2), from `7:D773` | 3 each | none: Y is made on the spot |
| `7:D4CD D4D3` start position | `$08` + 4 × player: 1, 2 (3: Boss) | 8 | none |
| `7:D934` aim | row 2 or 3: up to `$3F`, Boss | 64 | none, masked |
| **Aim `$0A`**, Boss | row 3 has it at `7:D96E` (only down pressed). The row depends on `$A0` of **player 1** for both players (`7:D914`, not indexed) | | |
| → `6:B5E0` | 2 × `$0A`, when player 2 stands and player 1 jumps | 10 at `6:B626`, then `6:B63A` | none: reads `00 F0` of the next table |
| → `6:B6C5 B7EE B86E BA0A` | `$0A` | 12 each | none: entry exists |
| → `2:B088` | `$0A` with `$BC`=3 | 10 | not together: only "down" gives `$0A`, and then `$BC`=2 (`7:D700`). Otherwise a wrong picture; `$0200,x` keeps the sprite code in its page |
| `2:B095` walking picture | 4, recoil in level 2 | 5 | set |
| `2:B0A2` | `$A6,x`; `2:B2E0` counts it up without a limit while walking to the back | 6 | none: a wrong picture. `7:D6E3` sets it to 0 before it is used |
| `6:B548` laser | Y = 4 to 7 | 8 | set |
| `6:BC51-BC7A` flame bullet | 0 to 3; 0, 4, 8; masked | 4; 12; 16 | set: loop from constants |
| `6:BCC5` spread bullet | 2 × (`$04A8,x` + 0 or 5) ≤ `$12` | 20 | none: a wrong shift of the bullet |
| `6:BCF2 BCFA` laser picture | 8 to 0 | 9 | set: loop |
| `7:DE66` onwards, `7:E067` collision | level 3: `$12` = 4 × (`$60` >> 1) + (0 to 3) ≤ `$3B` | store to `$0680,y` | **`$60` ≤ `$1D`** (`7:DBCE`, `7:DD27-DD36`). With `$60` ≥ `$40` it could reach the draw buffer, never a flag |

## 6.5 Tables by enemy state

| Place | Index | Size | Need |
|---|---|---|---|
| `0:909F` turret | attribute: 0 | 4 | data; a delay |
| `0:90CE 91B4 920A` | hazard 2 | 3, 3, 8 | none |
| `0:913B 9141` core | attribute bits 2, 3: 0, 2 | 4 | none, masked |
| `0:9156` | attribute and 3 | 4 | none, masked |
| `0:9259 925F 9265 927A 927F` back wall | `$05D8,x`: 3 to 0 | 4 | set for the slot in routine 9; else a wrong picture and explosion |
| `0:9404` jump | `$05B8,x`: 0 to `$13` | 20 | a speed |
| `0:9565 95A0` group of 4 | 4 × `$05C8,x` + `$05B8,x` ≤ `$0B` | 12 | a delay |
| `0:9616`, `0:971C 975D 97AD`, `7:EDA5` | 0 to 6, from `7:ED4E`, or the high half of a byte of `0:9634` | 7 | none: `7:ED4E` can give nothing else |
| `0:9681`, `7:ED50` | 6 to 0 | 7 | loops from constants. `7:F531`, `0:9519`: Y = 0 or 1 |
| `0:8F99`, `0:8FED-902A` roller, grenade | 3 to 0; 2 to 0; `$0568,x` below `0:904B` + Y | 3; 3; 8 or 16 | set: tested just before (`0:9001`) |
| `0:97EE 97FA` rock, flame | 2 × attribute: 0, 1; 2, 3 | 4 | data. After the falcon's bit 7 the routine doesn't run again; level 3 has no falcon |
| `0:98C2`, `0:8F75` | `$1A` >> 2, and 3 | 4 | none, masked |
| `0:8152 816E 8174` bullet | `$05B8,x`: 3 in level 2; 2 and 4 Boss | 6 | set for type 1 |
| `7:F1FC` mortar | 4 × (attribute 1 to 3; for attribute 0, `$05B8,x` + 3, or 0 if that is 0) | 8 rows of 4 | `$05B8,x` ≤ 4 for type `$0B`; it starts at 0 (`7:EE3A`). A speed |
| `0:87E7` soldier's shots | (`$34` and 3) + (`$2F` and 2) × 2 ≤ 7 | 8 | none, masked |
| `0:8835 883A` | 0 or 2, plus 1 if `$05C8,x`≠0 | 4 | none |
| `0:8855` | `$05C8,x` | 2 | ≤ 1 for type 5; else a wrong kind of bullet |
| `0:8139`, `7:E303` item 5 | level 3 has a barrier (`2:B954`, attribute 5) | 7 | none, masked. `$B0,x`≠0 then lets a touch destroy enemies (`7:E2D6-E2E8`): the same routines as by bullet |
| **`7:E405`** hit sound | `$0548,x`: 4 plated core (not in level 2); 1 ring, 2 mouth: Boss | 5 | set **for slots with bit 2 of `$0598,x` and HP below `$F0`**. Other types use `$0548` as a counter (soldiers, the shoulder), but fail one of the two tests. A wrong value would be a wrong sound code |
| `7:E42D-E444` hit box | low half of `$0588,x`: new are 3, 4, 6, `$0B $0D $0E` | 15 entries in each of 5 tables | none: 0 to `$0E` exist, `$0F` branches away (`7:E427`) |
| `7:F58F` | `$0F`=2, the arm, Boss | 3 | set |
| `0:9BC7 9C34 9C39 9C43 9C48 9C96 9C9B 9CB5 9E73 9E7C` arm, Boss | side 0 or 1; 0 to 3; 0 to `$3F` | 2 each; 4; 80 bytes | none, masked (`and #$01`, `#$03`, `#$3F`) |
| `0:8EC8 8EF1`, `0:9983 9A06 9A36`, `7:F017 F021`: Boss | ≤ 7, 3; 2, 2, `$0D`; 2 | 8, 4; 3, 3, 14; 3 | sets of the own slot |

## 6.6 Other differences

- **Standing on an enemy:** the rock of level 3 has bit 6 of `$0598` (`7:EF2F` = `C0 04 F0 00`), so `7:E265` runs, and `$D4,x` changes the player's speed. No index depends on it. Vertical scroll comes from `$C6,x` only.
- **`$68` up to 6** in level 3 (`7:DA87`), 0 or 1 in level 1. The loop `7:DCF0-DD4E` runs that often.
- **Indoor levels keep `$65` as a counter 0 to 3,** and compare by equality: `7:DD87-DD8F` (`$64`=`$48`, `$65`=3), `7:DDCD`, `7:DDE1`. A value that jumped past them would go on past the tables of 6.3. Each is raised by 1 at a time.
- **The demo's end with tile data in the buffer** (7.7): not seen. In all 768 runs of the sweep the title came back 7 frames after the demo's end. In level 2 the fence can't be the last write (FACT): it is written when `$1A` is a multiple of 4, and the demo ends on an odd `$1A`. For columns and rows of levels 1 and 3 it stays open.

# 7. Not covered

- Level 2 and 3 were not played with other RAM than zero at power-on, apart from `$34`, and from `$22`=1 during the demos (two runs). `$0195`, `$0196` keep their old values into a demo; they only steer soldiers.
- The bounds "holds" in section 6 come from reading, not from a value run over the routines. The pairs `2:B301`, `0:8D49` and the link facts in 4.3 deserve a second reader first.
- The nesting depth in levels 2 and 3.
- The dragon after the bad frame: the open points at the end of 4.3.
- Of 7.8 in `second-reading.md`, `0:9C03-9E6F` is read here (4.1, 4.3); `0:BCB4-BCE7` of level 8 is not.

**To check the runs:** `contra replay` on 14,000 lines `00 00`; the demos of levels 1, 2 and 3 play in frames 709-2320, 3014-4631 and 5320-6975.
For 4.2 add `--poke 5400:ADDR=VALUE` for `0535=15 04C5=01 05B5=01 0331=50 034B=C0 0317=01 84=01`, then `--poke 5527:04C3=05 --poke 5527:0583=00`, and `--watch 04B8-04C7`. I ran it from a state saved after frame 5279.
For the case without a ring add to the first group `0528=15 04B8=01 05A8=00 0324=50 033E=40 030A=01`, and use `--poke 5527:04C0=05 --poke 5527:0580=00` for the hit. Watch `05C0` and `0312`.

# 8. What changed after the review

Each point was checked against the bytes before it went in.

| Section | Change |
|---|---|
| Summary, 2 | the index is `$08` to `$0B`, not only `$08` and `$09`; all 27 graphics codes decoded |
| 1 | a count of 0 lasts 512 logic frames; a demo also ends when both players are out |
| 3 | what the buffer needs if the index sets are not used |
| 4.1 | three more places that follow a link, one of them a store |
| **4.2, 4.3** | **"Only a hang" was wrong.** The chain may end in the other arm. Tested since: the game runs on with rewritten bytes, and draws pictures with codes from beyond the table. What is open is listed |
| 4.3 | who writes `$05E8`: the sniper's `$FF`, and three places with any value |
| 5 | now the plan of record for T3; `$C0`, not `$C1` |
| 6.2 | the fence's bound is `$A8`, not `$D4` |
| 6.3, 6.5 | the indexes at `7:C70E`, `0:8835`, `0:8855`, `7:F1FC`; the barrier is at `2:B954`; the arm's tables added |

Not recomputed by the reviewer: the sweeps of section 1, the percussion part of the bank race, most of 6.4, and 6.6. The tests without a ring and the script of 4.3 came after the review.
