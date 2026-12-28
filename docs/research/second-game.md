Reviewed by fable on 2026-12-27, corrected afterwards (last: 1.1, the sound at a title without a continue left, not reviewed); read at contra `36f7915` (branch `second`), nes-contra-us `687d651c`

# What a game leaves behind for the next one

Written 2026-12-27 on branch `second`, from `a2d22a2`; nes-contra-us `687d651c`. TESTED = seen in runs; "core" is our core, "`ratnes`" the proof-checked binary. READ = read in the source or the bytes. INFERENCE = my conclusion.
Places are `bank:address`. "Title" is the moment just before the NMI whose logic frame sets the title up (`$18`=0, `$1B`=0).

**Summary**
1. **After END, eight things of the last game can reach the next one:** the frame counter `$1A`, the last screen `$0195`, `$0196` if that screen was 0, the players `$22` (and with it `$1D`), the code for 30 lives `$24`, the high score,
   `$20` for one frame, and time: where the CPU, the PPU and the sample timer stand (section 1).
2. **All else is dead.** With 2,018 of the 2,048 bytes of RAM made up at the title, the next games are the same in every frame (TESTED on `ratnes`, 8 titles; on the core also with made-up video memory and sprites).
3. Nothing adds up over a string of games but `$1A` and the high score. S is `$FF` at every title.
4. **None of the eight is a way to `$3B`** (INFERENCE): they give a second game other random numbers and other timing, not a state that a first game can't have.
5. **From the two capsules' creation to 170 frames later:** 14,250 plays, no flag changed, no wild place, and no logic frame longer than 26,300 cycles, so no NMI came into one (TESTED on the core).
6. This doesn't say what happened in the recording. It says which start states its fourth game can have.

# 1. The title after END, against the title after power-on

460 titles after power-on, 572 after END, made by random play with one and two players, the code, pauses and all six phases. The sets are what was seen; "possible" says what the code allows.

## 1.1 What is read before it is written

| Byte | Power-on | After END: seen | In the recording's game 4 | Read by | What it does |
|---|---|---|---|---|---|
| `$1A` frame counter | 0 | any | any | `7:C23B` | never set anew but by a demo. Its lowest bit decides when `$28` counts, so play can begin a frame earlier or later. Then soldiers, the random number |
| `$0195` last screen | 0 | 0 to 9; `$0C` after the boss | **`$0C`** (game 3 ended at the boss) | `2:B525`, first frame of play | if it isn't 0, `$0195` and `$0196` are set to 0. That frame is some 10 cycles longer. **Every value but 0 does the same** (TESTED: 4, 6, `$0C`) |
| `$0196` soldiers made there | 0 | 0 to `$34` | dead, since `$0195` isn't 0 | `2:B619` | only after a game that ended on screen 0: the count goes on. From `$1E` on, soldiers may come from the left (READ) |
| `$22`, `$1D` players | 0, 0 | 0 and 1; 1 and 7 | 0, 1 | `7:C28C`, `7:C378` | the choice on the title. `$1D`=0 and 1 do the same (TESTED) |
| `$24` 30 lives | 0 | 0, 1 | 0 (three lives) | `7:C463` | survives until RESET |
| `$07E0/1` high score | `$C8`, 0 | `$C8` or more | his best, or `$C8` | `7:CAC6`, `7:CACB` | the time that drawing it takes |
| `$20` picture's delay | 5 | 0 to 3 | 0, unless END came within 5 frames | `7:C080` | the picture is off in that frame; 1 cycle or a few |
| `$FE` picture's switches | 0 | `$1E` | `$1E` | `7:C07E` | none seen (TESTED) |
| `$F9` buttons before | 0 | `$10` | `$10`, Start held | `7:C389` | whether Start counts as pressed anew |
| `$34` random number | 1 | any | any | the idle loop, only if the NMI falls between its load and its store | cleared at the title and again as the game starts (`7:C483`) |

The same as after power-on, and read: `$18 $1B $23 $25 $26 $36 $FA $FC $FD` = 0, `$FF`=`$B0`, `$0106-$010B` (sound codes) = 0, `$012F` (pause, for the sound) = 0, `$0700` = 0. (`$FA` is pad 2's.)

> **Correction, 2026-12-27, from fable's review of `begin`; tested on the core:** the sound codes are not 0 at every title. After a game over **with no continue left** (`$2C`=7) Start leads to the title at once (`7:CFE1-CFE5`, `7:CFDC`), without the `7:C183` that END runs at `7:CFA3`.
> The game over sound `$4E` was started by `7:CF86` and may still play: it holds `$0106-$0109` for 344 frames (`$0109` for 302), with the percussion `$02` in `$010B` now and then. The first tick of the title's frame (`7:C097`) still plays it, and `7:C8A8` stops it in the same frame.
> Seen in play: the corpus's `c33`, title in frame 16,543, codes `4E 4E 4E 4E 00 02`; `c34`, frame 17,247, `4E 4E 4E 4E 00 00`. If nobody presses Start for 344 frames they are 0 there as well. The 572 titles of this file were all reached by END, so they didn't show it.
> Of games 2 to 4 in the recording the video shows END, so for them the codes were 0. The statement that nothing else of the last game matters stands: the sound ends in the title's first frame, before anything reads what it leaves.
`$36`, the number of colours to load, lies in the range that the title clears, but the NMI reads it before that (`7:CC81`). It is 0 then, since each NMI that loads colours sets it to 0.
`$04` and `$05` are read by `rol` at `7:C3AB` and `7:C3B6`, which shifts the old bits out: dead.

**Two corrections.** `reset-and-ram.md` 1.2 says that a new game doesn't clear `$34`. It does, twice: `$34` lies in `$28-$EF` (READ; TESTED, 8 clears in 4 games). And the first progress note called `$34` a carried byte: only the idle loop's A can carry it over.

## 1.2 What is dead

| Range | What is left there | Who ends it |
|---|---|---|
| `$00-$17` | scratch | written before each use, **but for `$06`**: `create_default_soldiers` does `inc $06` without setting it (`bank2.asm:2103`), and its bit 1 becomes the soldier's. In play that is what other code left there last. Nothing of the last game: loading the title's and the level's graphics writes it first (`bank7.asm:2052`) |
| `$19 $1C $27` | 0 | `7:C30B` and `7:C8B7`, both at the title; `$27` as the game starts. A demo reads `$27` first |
| `$F0 $FB` | 0 | never used in level 1; `$F0` is level 7's |
| `$1E $1F $21 $F1-$F8` | | `7:CE87`, before its use; `7:C309`; the buffer's drain; the pads |
| `$28-$EF`, `$0300-$06FF` | the game over screen | `clear_memory_3`, `7:C483` and `7:C494`, at the title and as the game starts |
| `$0100-$0105`, `$010C-$012E`, `$0130-$0181` | addresses, lengths and volumes of the last sounds. After the boss also `$016A`=`$80`, `$0170`=`$8D`: the siren's way back | read only for a slot whose code isn't 0. All codes are 0, and starting a sound writes a slot's cells first (`1:881B-8865`) |
| `$0182-$018F` | 0 | never read: the sound's last array ends at `$0181` |
| `$0190-$0193` | `$0191` after a finished level | read in the sequence after a level only, which sets them first |
| `$0194` | 0 | `7:CE67` |
| `$0197-$01F6` | bytes below S: `$01DA` was the lowest | pushes come before pulls |
| `$01F7-$01FF` | the last frame's return addresses, and what the NMI pushed | S is `$FF`, so the next NMI and its calls write them first |
| `$0200-$02FF`, `$07C0-$07DF` | the last sprites and colours | go to the PPU once, then written anew |
| `$0701-$07BF` | the last text, or tiles of the last level, up to `$0759` | `$0700`=0 ends the list at once; a new list writes all that it is read for |
| `$07E2-$07E5` | the last scores | `7:C44B` |
| `$07E6-$07EB`, `$07EE $07EF` | as at power-on | no code uses them |
| `$07EC $07ED` | 1 | written before each use |
| `$07F0-$07FF` | the marker `$F0-$FF` | read by the boot code only (`7:C02C`), so after RESET |

Made-up values at the title, the same buttons, compared in every frame with the run without them:

| Where | Titles | Runs each | Result |
|---|---:|---:|---|
| `ratnes`, `evidence/second-game/title.py` | 8 (two strings of four games) | 1 | the same in all bytes of RAM, 73,216 frames together |
| core, the same strings and the corpus's `c18` to `c21`, with CHR and video memory, sprite memory, length counters, X and Y made up too | 19 | 16 | the same in RAM and in the cycle at which each frame ends |

The core's free set was found by a probe that decodes each instruction and notes whether a byte is read or written first. The review did the same with its own scripts on the input rebuilt from the recording (`game4.pads`, branch `video`): six fillings of the 2,018 bytes, and every pixel of 3,100 frames stayed the same.

By script this holds for the runs that were made; by reading (the last column) for all. In the core's runs of `string-1` the length counters were left alone. A first run of `string-6`, title 4, failed in all 16 tries: A was made up while the CPU stood at `7:C059`, between the loop's load and its store, and `$34` differed. That is the leak named in 1.1; since then A is only made up where the loop doesn't need it.

## 1.3 The console outside RAM

| | Power-on | After END: seen | Matters? |
|---|---|---|---|
| S, X, Y | `$FF`, 0, `$FF` | the same | |
| A, carry, place in the idle loop | `$01`, `7:C05D` | A any; one of four places | the place: some cycles of when the frame begins, and A and carry for `$34` |
| V and the other flags | | any | no |
| Bank | 0 | 1 | no |
| CPU against PPU, get and put | 3 x 2 phases | the same 6. Whether this frame's first cycle is a get: both | time |
| Odd or even picture | odd | both | time: one dot |
| Sample timer | period 428, 95 or 96 cycles to the tick, 7 bits left | **period 54, 1 to 54 cycles to the tick, 1 to 8 bits left** | time: how long the first samples hold the CPU |
| Sample channel | silent, buffer empty | the same. `$4012/$4013` from the last sample | the last two: written before use |
| Video, sprite and colour memory, scroll | 0 | the last screen | no: Contra never reads them |
| Pulse, triangle, noise | silent | muted by `7:C183` | no: `$4015` is never read |

**What a small change does** (TESTED on the core, title 4 of `string-6`, one thing changed at a time): `$1A`, `$20`, `$22`'s `$1D`=7, the high score, the sample timer by 2 cycles or a bit, or `$0195`=0 for `$0C`. Each gives another `$34`,
the first sprites or enemies that differ come 81 to 362 frames into play, for `$1A` with another lowest bit at once. The PPU a dot on changed nothing in that run.

**So for the search in the recording:** the start states of game 4 are `$1A` (256) x the timer (at most 432 places) x the phase x a few cycles of the idle loop. No other byte has to be guessed, if the high score is known (`$24`=0, `$22`=0 and `$0195`=`$0C` are).

# 2. Is the second title another one?

No (READ, TESTED). From `$18`=1 on, the only things read that differ are `$1A`, `$22`, `$1D`, `$F9`, `$0195`, `$0196` and the idle loop's A.
- A quick END or Start leaves no sound at work: `7:CFA3` and `7:C8A8` empty the six slots, and in all 572 titles they were empty. (Not so after a game over with no continue left: see the correction in 1.1.)
- The first Start stops the scroll, the second starts the game, which waits until `$28` and `$2A` are 0. `$2A $2B $19 $1F $3F` are set in both titles before use.
- The code for 30 lives can be entered again; `$3F` is 0 at each title.

# 3. The other ways to a first frame of play

| Way | Against a fresh game |
|---|---|
| A demo first | `$1A`, `$34` start at 0 with the demo; `$0195` up to 4; sound cells and stack bytes, dead as above. At a title after a demo also `$1C`=1 (the title sets it to 1 anyway), `$1D`=7 (the pads aren't merged, so pad 2 can't play for player 1 on the title) and `$27`=1 to 3 (the next demo's level; a new game sets it to 0). Not the recording's case: no demo ran there |
| CONTINUE | as END, but `$3A` is one less and the title is left out, so scratch and `$35` hold more values. All written before read, but `$35` (`1:AE9D`): where the sprite list begins, so which sprites flicker |
| RESET, front loader | next table |

**RESET as the former event** (TESTED on `ratnes`, 5 moments: play, the boss, the game over screen; `/RST` low for 1 and for 200,000 cycles, the same). At the title RAM is that of power-on but for:

| Bytes | Matters? |
|---|---|
| `$01DD-$01F7` in parts: old stack bytes | no |
| `$07E2-$07E5`: the last scores | drawn by a demo; a game clears them |
| `$07E0/1`: the high score stays | time, as above |
| `$07EC/$07ED` | no |
| `$1A`, `$22`, `$24`, `$0195`, `$0196` | **0 again**, unlike after END |
| S | `$FF` |
| The sample timer and the phase | start anew; a front loader draws its phase again (`reset-and-ram.md`, 2) |

A console whose PPU keeps running (NES-101): `reset-and-ram.md`, 3. Its old frames run before the clearing, so the title is the same.

**For a first game** the start states are therefore those of power-on or RESET, whichever came before.

# 4. The rebuilt strings

`evidence/second-game/`, each: three deaths at the first turret behind the bridges; a game over on screen 6 (`string-6`) or 5 (`string-1`); a game that reaches the boss with the spread gun, hits the door, dies, and dies twice more without a shot; and a game with the
spread guns of screens 4 and 8 that stands on a ledge as the two capsules come, then 200 frames without a button. Between them END and Start before the demo.

| | Frames | Phase | SHA-1 | `ratnes` |
|---|---:|---|---|---|
| `string-6.pads` | 14,121 | 0/0 | `e3186b5d…` | equal to the core in every frame |
| `string-1.pads` | 13,922 | 1/1 | `3f92b362…` | the same |

- **They are not the recording's inputs,** only its story. `$3B` stays 0. Mesen and `ckrun` haven't run them.
- S in the idle loop is `$FF` throughout. The lowest push was `$01DD`.
- They aren't in `crates/corpus`, since that would change the counts of all five comparisons.

# 5. From the two capsules to the glitch

**The entry** (READ, `2:B88D`): `10 43 40 B4`, screen 9. Both are made in the frame in which `$65` becomes `$10`, in the two highest free slots, usually `$0F` and `$0E`. A frame later routine 1 puts them at X=`$10`, 32 lower, and from the next on they fly right at 1.5 pixels a frame.
- `$08`, `$0C`, `$0E`, `$0F`, `$0A/$0B` and `$09` belong to this routine alone while it runs. `initialize_enemy` uses `$8C/$8D` and saves Y on the stack. The lag handler touches none of them.
- With no free slot, X=`$10` is even, so the capsule is left out (`bcc` past `find_bullet_slot`), and `$82` goes on to the end of the entry all the same.
- **The next entry is the red turret at `$65`=`$E0`.** That is 208 pixels on, so at least 208 frames: it doesn't come within 100 frames, and nothing but the soldier generator and the enemies themselves makes anything in that time.

**Every set of slots, as a what-if** (TESTED on the core): in the frame before, each of the 65,536 sets of used slots, filled with made-up bullets, soldiers, snipers, items and explosions, then 13 frames; and 65,536 runs with at most 3 slots free.

| | Any set | At most 3 free |
|---|---:|---:|
| Capsules made: 0, 1, 2 | 0, 3, 65,533 | 15,625, 17,315, 32,596 |
| Entry not read to its end | 0 | 0 |
| Flags changed, wild places, jams | 0 | 0 |
| Longest logic frame | 33,937 cycles | 33,522 |
| Logic frames with an NMI in them | 67 | 405 |

A first try gave frames of 57,000 cycles. The cause was mine: a sniper in routine 4 with picture 0, which the game never has. It reads a sprite code from behind its table.

**Plays with buttons** (TESTED on the core): 95 different ways from the second spread gun to the capsules, from both strings, 150 ways on from each. No shot after they came. Standing, jumping to the next ledge, falling, or any buttons but B, Start and Select, up to 170 frames.

| | |
|---|---|
| Plays, frames | 14,250; 1,783,247. 6,711 plays land after the capsules came |
| Writes to `$18 $1C $2C $2D $30 $3B` that change them | 0 |
| Places outside the ROM, opcodes that aren't official, jams | 0 |
| S at the NMI from the idle loop | always `$FF`. Lowest push `$01E1` |
| Indexed stores that ran | 329 places. Enemy and bullet arrays: index at most `$0F`; player pairs: at most 1; `$0700`: at most `$21` |

Cycles from the NMI to the store that ends the logic frame. A frame has 29,780:

| Frames after the creation | Logic frames | Median | 99% | Most |
|---|---:|---:|---:|---:|
| 0 | 13,939 | 15,349 and 15,642 | 18,571 and 18,058 | 20,423 |
| 1 to 2 | 27,877 | 15,269 to 15,759 | 19,016 to 20,342 | 20,372 |
| 3 to 30 | 386,679 | 13,713 to 15,336 | 18,370 to 19,711 | 22,885 |
| 31 to 100 | 778,672 | 12,041 to 12,540 | 17,067 to 17,786 | 25,431 |
| 101 to 170 | 508,296 | 11,949 and 11,954 | 17,423 and 17,692 | 26,300 |

(Two numbers are the two strings', or the range over both and the finer rows.)
- **The frame of the capsules isn't long.** It takes some 2,000 cycles more than the one before it, and two thirds of a frame at most.
- No NMI came into a logic frame in any play. So there was no lag handler, no nested frame, and the bank race and the stack are out of reach there. INFERENCE for his play: the same, as his screen had no more on it.

# 6. Not done

- **The large hunt over random second games,** dropped by the user. What was run: section 5, and some 570 whole games after END in random play, without a wild place.
- The pass over the capsules' frames is by script and by reading of the entry, the slot search, `initialize_enemy` and the capsule's routines. **I didn't read the landing code or the soldier generator again instruction by instruction**; `second-reading.md` 1 to 3 has their stores.
- 10 and 20 rounds in a row. Section 1.2 makes them needless: what a round leaves is dead, whatever it is (INFERENCE).
- Section 5 on `ratnes`: only the two strings.
- The recording's exact slots and buttons. `VideoReplay` has them to find.

# 7. To do it again

- `evidence/second-game/title.py --root FOLDER`: sections 1.2 and 3 on `ratnes`, 5 minutes.
- The probe, the searches and the what-ifs are a throwaway program, not reviewed and not in this repository: `wt/drafts/second-game-tool/` (`title`, `dead`, `effect`, `capsules`, `fill`, `his`). Its table of all bytes is `title-160.txt` there.
