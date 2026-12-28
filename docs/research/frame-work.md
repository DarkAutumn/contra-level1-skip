Reviewed by fable on 2026-12-25; read at contra `ea84504`, nes-contra-us `687d651c`

# What a logic frame of level 1 costs, and how buttons move it

`baserom.nes` SHA-256 `26541a55…`. What the review changed is in section 9. **Work** = cycles from the NMI edge to the end of `sta $1B` (`7:C0AD`). A frame is 29,780.5.

## Summary
1. An empty two-player screen costs 10,271 cycles. Add music (520 to 4,900), 2,130 to 2,772 for each walking soldier (2,254 on flat ground), 282 to 359 for each player bullet as the mean of two frames, about 800 for each enemy bullet. Six soldiers and 8 bullets come within 2,400 of a whole frame; the music has to fill the rest.
2. **In the model the two pads add up exactly:** 120 of 120 random pairs with both players standing, 113 of 120 in four heavy scenes. The exceptions are two spread guns that want the same slot (6) and one of 23 cycles. With a sample playing, sums are off by a few cycles on the machine.
3. **Control comes from the ground.** For two standing players with fresh A and B, the sums reach 2,344 of 2,794 possible positions of a 23-cycle window in the same frame. For two jumping players it is 390 to 480. A dead one has no choice at all.
4. On the ground each d-pad choice costs something else (-280 to +816). In the air there are four values: 0, L, L+R, R. Small steps: tables 2.1 to 2.4.
5. Most d-pad choices leave nothing behind apart from `$34` (see 2.6); walking left, jumping and shots that find a free slot do.
6. **The music's state is a fixed timetable** by handler calls since the song began: 5 calls of 520 to 1,215 cycles with no player effect, then one of 650 to 4,900. Buttons change its cycles only through effects in slots 4 and 5 (4.1).
7. While a drum sample plays, a pad's new input is sometimes dropped for a frame, and 0 to about 280 cycles a frame are stolen (for a bound see 4.3).
8. Pause, death, game over and level set-up don't help a chain: short, or without control.
9. Lag handler: 174 + the sound work; seen 967 to 4,702, median 1,759.
10. The model behind the numbers was 1 cycle high in the two measured frames without a sample. With one it was 210 to 358 low where the path was the same. **It knows neither stolen cycles nor dropped inputs.**

## 0. Method, and what the labels mean
- **READ**: from the source, with its line. **MODEL**: a small 6502 model run over the ROM's bytes, from a RAM image of a real frame's end. It counts opcodes, page crossings, taken branches and sprite DMA (513 or 514, but not by the machine's parity, hence an error of 1). **It has no sample DMA:** wherever a number says MODEL, the machine is 0 to about 280 a frame higher while a sample runs, which is in nearly half of all frames (4.3). **MEASURED**: `contra instructions`. INFERENCE is marked.
- Check of the model: 442 of 452 logic frames (h-bridge 1720-1900, h-start 1000-1120, h-wall 4100-4250, w1 2000-2100) end with the same RAM as the core. `val.py` leaves out the stack (`$0190-$01FF`) and prints `$34` as different in every frame, because the idle loop isn't modelled. Of the 10 others, 8 are the dropped input of 4.3. The other two (h-wall 4114, 4210) come from `$34`: the trace is cut one turn of the idle loop too early, and a bomb turret (b0:2121) picks its shot's speed by it.
- Pads files have A=01 B=02 Select=04 Start=08 Up=10 Down=20 Left=40 Right=80; the game's RAM has the bits reversed. `--frames N` starts with the NMI that reads line N, and the RAM trace's record N-1 is the state just before it.
- Inputs `h-*.pads` and `w1.pads` are in `wt/share/`; `h-*` has two players, `w1` one.
- "Seen" ranges in section 1 are from 736 frames sampled at even distances over the six inputs. They are **not bounds**.
- **The scripts are in the folder `workmodel/` beside this file.** Run them from there, `python3 NAME.py`; the first line of each says what it makes. RAM traces are made when missing (`contra replay NAME.pads --trace NAME.ram`) and kept in `wt/workmodel`; `CONTRA`, `CONTRA_PADS` and `CONTRA_TRACES` change the places. `gather.py` (40 s) must run once before `an.py`, `ev.py` and `snd.py`.

| Section | Command |
|---|---|
| 0, 7 | `val.py h-start 1000-1120`; `cmp.py h-bridge 1901 1701` |
| 1.1 | `ledger.py`; ranges: `gather.py`, `an.py`, `ev.py` |
| 1.2, 1.3 | `loo.py`, `an.py`, `loops.py`; `unit.py` |
| 2.1 to 2.4 | `lab.py`, `states.py`, `fin.py`, `ledger.py`, `misc.py`; any real frame: `btn.py h-bridge 1705` |
| 2.6, 2.7 | `later.py`, `fin.py`; `add.py`, `cover.py` |
| 3 | `scene.py`, `an.py`, `ev.py` |
| 4 | `song.py`, `heavy.py`, `snd.py` |
| 5, 6 | `special.py`, `pause.py`; `an.py`, `misc.py` |

- `b7:294` means `nes-contra-us/src/bank7.asm:294`.

## 1. The stages in order

### 1.1 Ledger (MODEL, no sample DMA)
Example: h-bridge frame 1705 (6 enemies, 2 of them soldiers, 8 bullets), 24,699 cycles. MEASURED: 24,924, because a sample steals 225 in 59 places.

| Stage | Place | Fixed | Each unit | What decides it | Seen: low, median, high | Example |
|---|---|---|---|---|---|---|
| Interrupt, handler's own code, two bank loads, sprite DMA | b7:294 | 7 + 57 + 2 × 29 + DMA 513/514 | | | same | 636 |
| `clear_ppu` | b7 | 30 | | | 30 | 30 |
| Palettes to PPU | b7:2786 | 18 | 289 more for 16 colours | the palette stage of the frame before set `NUM_PALETTES_TO_LOAD` | 18, 18, 307 | 18 |
| `$0700` buffer to PPU | b7:2666 | 52 | column +489, attributes +354, super-tile up to +549 | what the frame before queued | 52, 52, 601 | 52 |
| Scroll registers | b7 | 53 | | | 53 | 53 |
| Sound slots | b1:170 | 252 with all six silent | a playing slot adds 66 to 1,043 | timetable (4.1) and effects | 453, 1,153, 4,903 for one call | 1,283 |
| Pads, read twice | b7:961 | 866; 874 with one player | | no branch depends on the buttons | same | 866 |
| Dispatch, pause check, bank loads | b7:689, 3184, 3425 | about 220 | | | | 223 |
| Player logic, both | b7:3920, 4123 | see 2 | | state, buttons, walls | 968, 3,620, 16,561 | 4,483 with its frame |
| Player bullets: move | b6:1251 | 271 | normal 219; S 258 | bullets in flight, weapon | 271, 2,027, 4,831 | 2,027 |
| Player bullets: copy to sprites | b7, `draw_player_bullet_sprites` | 471 | | always 8 | 471 | 471 |
| Scroll | b7:5588 | 81 | pixel +40; attributes +550; column +1,470; column that starts a new screen +2,500 | `$65`: column at 8n, attributes at 16n+3 | 81, 81, 2,629 | 81 |
| Enemies | b7:7345 | 247 | see 1.2 | | 247, 6,032, 17,812 | 6,891 |
| Level data | b2:1517 | 111 | a spawn about 230 to 420 | next entry's scroll position | 111, 111, 530 | 111 |
| Soldier generator | b2:1697 | 134 or 138 | place search about 480 to 1,900; three soldiers up to 3,300 | every 65 to 72 frames | 134, 134, 3,462 | 134 |
| Palette cycle | b7:3600 | 36 | +619 when `$1A`&7=5 | `$1A` | 36, 36, 659 | 36 |
| Alternate tiles | b2 | 52 | up to +722 | only near the wall | 52, 52, 774 | 52 |
| `draw_sprites` | b1:3998 | about 2,600 + HUD 440 | see 1.3 | sprite tiles | 3,103, 7,020, 13,858 | 7,217 |
| Terminator, `lda`, `sta $1B` | b7 | 35 | | | 35 | 35 |

All frames sampled (MODEL, no sample DMA): 8,490 to 45,967; medians by input 24,224 to 29,455 (two players), 16,541 (one player).

### 1.2 An enemy, all in
Its cost is routine + about 33 of loop + collision with players + bullet loop + sprite tiles.

**Whole cost of one, found by taking it out of real frames** (MODEL; type and `ENEMY_ROUTINE` in hex as in RAM; n = cases):

| Enemy | n | Low, median, high | Its routine alone |
|---|---|---|---|
| 05/03 soldier walking | 96 | 2,130, 2,458, 2,772 | 896 (683 near the edges, 513 at least; jump, shot or turn up to 2,862) |
| 05/02 soldier waiting | 5 | 191, 208, 208 | 88 to 105; 426 when it starts |
| 05/06, 05/08 soldier dying, exploding | 9 | 915, 1,223, 1,300 | 295; 138 |
| 01/02 enemy bullet | 69 | 635, 791, 837 | 255 |
| 06/03 sniper | 20 | 1,521, 1,872, 2,105 | 186; shot up to 1,526 |
| 00/03 weapon item on the ground | 15 | 1,357, 1,382, 1,437 | 488 |
| 03/02 flying capsule | 5 | 1,225, 1,253, 1,555 | 337 |
| 02/07 pill box exploding | 8 | 504, 515, 1,208 | 139 |
| 04/04 rotating gun | 6 | 616, 812, 1,069 | 158; aim or shot up to 1,265 |
| 07/04 red turret | 4 | 1,282, 1,583, 1,613 | 742 to 829; shot 1,918 |
| 10/02 bomb turret | 20 | 584, 920, 1,004 | 126; shot 2,152 |
| 11/02 plated door | 10 | 794, 1,282, 1,377 | 104 |
| 12/01 bridge | 4 | 308, 312, 312 | 205; an exploding part (12/02) up to 2,833 |

**The collision loops** (MODEL, with the branches from the source):

| Loop | Step | Cycles |
|---|---|---|
| Player bullets, b7:6954, 16 slots for each hittable enemy | empty slot | 12 |
| | bullet that has hit (routine 2) | 20 |
| | misses in Y | 40 (+28 over empty) |
| | right in Y, misses in X | 51 (+11) |
| | fixed, 16 empty slots | 328 |
| Players, b7:6695, for each enemy and living player | in the air, misses in Y | 174 |
| | prone | 184 (+10) |
| | standing or walking | 185 (+11) |
| | right in Y, misses in X | about 11 more |
| | in water with Down held | skipped, 135 less than in water without |
| | dead or gone | skipped |

So a player's stance is worth 10 or 11 cycles **for each enemy**, and a bullet that crosses an enemy's height 11.

### 1.3 Sprites
- A tile costs about 140 to load (READ b1:4059; MODEL), and 32 less filling of unused entries: **108 net.** Mirrored +9 a tile, mirrored and upside down +18.
- A tile clipped at the screen's side costs 28 less, but its entry is then filled.
- A one-tile sprite costs 131, so 125 net with its loop. After the 64th entry the rest is dropped (`$07`): then more sprites cost nothing.
- A life in the HUD (up to 4 shown for each player) is 43.

| Sprite | Tiles | Cycles right / left |
|---|---|---|
| Walking `$02-$06` | 5 | 788-827 / 835-872 |
| Shooting forward or standing `$0D-$0F` | 6 | 962-966 / 1,020-1,022 |
| Aiming up while walking `$10-$12` | 5 | 823-827 / 872 |
| Aiming down while walking `$13-$15` | 6 | 962-966 / 1,018-1,020 |
| Looking up `$16` | 6 | 982 / 1,038 |
| Prone `$17` | 4 | 649 / 685 |
| Jumping `$08`, `$0A` / `$09` | 4 / 3 | 649-651 / 510 (upside down 721 / 564) |
| Soldier `$3B-$3F` | 4 | 649-687 / 685-723 |
| Explosion `$35`, `$39`, `$3A` | 8 | 1,209 / 1,281 |

## 2. What the buttons change

### 2.1 On the ground, same frame (MODEL)
Outdoors, away from walls and scrolling, normal gun, no enemies, A and B up in the frame before. Difference to no buttons. L+R counts as R.

| D-pad | alone | + A | + B, slot free | + B, 4 bullets up | + A + B, slot free |
|---|---|---|---|---|---|
| D | -260 (prone) | +866 (drops through) | +1,234 | -46 | +2,352 |
| D+U | -223 | +912 | +1,275 | -9 | +2,402 |
| none | 0 | -205 (jump) | +1,488 | +214 | +1,287 |
| U | +23 | -205 | +1,511 | +237 | +1,287 |
| L | +651 | -169 | +2,299 | +865 | +1,329 |
| R | +666 | -205 | +2,297 | +880 | +1,287 |
| L+U | +680 | -169 | +2,170 | +894 | +1,329 |
| R+U | +695 | -205 | +2,179 | +909 | +1,287 |
| L+D | +796 | -169 | +2,290 | +1,010 | +1,329 |
| R+D | +802 | -205 | +2,292 | +1,016 | +1,289 |

- Where it comes from (READ b7:4560, 4373, 5390; b2:864): walking = a wall test of about 600 and another sprite; prone = two tiles fewer; jump = two tiles fewer.
- **It varies with the state before.** After prone, L is +518 and R +533, all other walking values shift alike. When the player faces left, D is -280 and walking +608 to +759. A shot is 125 cheaper when `$1A`'s parity hides the new bullet (only slots of one parity are drawn in a frame): +1,488 or +1,363.
- A+B with 4 bullets up: D +1,080, D+U +1,126, none and R +9, L +45.
- **Small steps:** 2, 5, 6, 7, 9, 12, 14, 15, 18 between choices with a free slot; 1, 3, 6, 9, 14, 15, 18 with 4 bullets up; 6, 14, 15 with d-pad only.
- With enemies: jump instead of standing also -11 for each enemy, prone -1 for each (MODEL: -282 and -267 with 7 soldiers, -205 and -260 without).
- At the left edge (X below `$1A`) L is -52. When R scrolls it is +795 to +800; +1,305 if attributes are due, +3,271 if a column is, and then the **next** frame pays +354 or +489.

### 2.2 In the air
| State | L | L+R | R | D, U, A |
|---|---|---|---|---|
| Jump without drift, or dropping in after a new life | +722 to +857 | one more | +795 to +929 | 0 |
| Already drifting | +16 on -57..0 | one more | +16 or +89; +110 to +115 at the left edge | 0 |
| Falling off a ledge or through a floor | +46 | 0 | 0 | 0 |

- Without a button the drift goes on (bits 5 and 6 of `$A0,x`, b7:4785 ff.), so "none" in the air isn't "stands still".
- A shot into a free slot +1,378 to +1,507; with 4 bullets up +221 to +223, by aim direction 1 to 3 different.
- A flat jump lasts 60 frames.

### 2.3 In water, dead, new
| State | Buttons |
|---|---|
| In water | D (dives) -43, and -135 for each enemy (-988 with 7 soldiers). U +7. L +723, R +765 |
| Dead | nothing has any effect, 100 frames from a death on flat ground to the new life, 108 after a fall into a pit |
| First frame of a new life | nothing has any effect |
| Dropping in, 32 frames | as in the air |
| Game over, other player alive | only A: +99 (tries to take a life, b7:3960) |

### 2.4 Weapons
| Weapon | A shot, by slots in use | Each bullet in flight, mean of two frames | When |
|---|---|---|---|
| Normal | 1,378 to 1,519; none free +213 | 282 | new press of B, 4 slots |
| M | about 1,343 to 1,544; +164 while B is held between shots | 282 | B held: every 8th frame |
| F | 1,444 to 1,585; none free +213 | 359 | new press, 4 slots |
| S | 7,000 (5 bullets), 6,118, 4,634, 3,259, 1,743 with 6, 7, 8, 9 slots in use; none free +314 | 321 | new press, 10 slots |
| L | 4,515 to 5,641 | 282 | new press at any time; held when its 4 slots are empty |

- **In one frame** a bullet costs its move (normal 219, S 258) plus 125 if `$1A`'s parity draws its slot (b7:3890 ff.): a normal one 219 or 344.
- READ b6:290-720. Slots 0-9 belong to player 1 and 6-15 to player 2 for S, so two S guns take slots 6 to 9 from each other. In h-spread8 3309 only slot 8 is free, and both players' shots count it: that is why they don't add up there.
- A bullet also costs +28 or +39 for each hittable enemy (1.2). Its hit costs about +1,000 to +1,300 more in that frame, depending on type and sound (leave-one-out, MODEL).

### 2.5 No effect on the work
Select. A in the air. B held with normal, F or S guns. Start pauses, so leave it out.

### 2.6 Later frames (MODEL)
One frame of another choice, then the same input as before. Difference to the unchanged run, frame by frame:

| Choice | Same frame | After |
|---|---|---|
| Standing: D, U, D+U, R, R+U for one frame | as 2.1 | 0 |
| Standing: L for one frame | +651 | +58 (facing left: 6 tiles mirrored) until the player faces right again; +2 and +58 by turns with enemies |
| Drifting jump: none, D, U, L | 0 or +16 | 0 |
| Drifting jump: against the drift | +89 to +110 | drift and place change: steps of 13, 25, 26, 62 to 95 for many frames |
| B not pressed where the run has it | -223 | +223, because the next frame's B is now a new press; then 0 |
| B pressed, slots full | +213 | 0 |
| B pressed, slot free | +1,488 | +350 to +1,230 while the sound (about 66 to 560) and the bullet (282 and more) last |
| A pressed on the ground | -205 | -48 to -396 for about 60 frames, and no ground control |

So D, U and D+U on the ground, and L (with the drift) in the air, are free one-frame knobs.

**This is with `$34` held fixed.** On the machine it is true only inside a chain of nestings (6). Otherwise the idle loop runs from the handler's end to the next NMI and changes `$34` in every turn of 12 cycles (b7:285-288). So 12 cycles more or less of work surely change `$34`, fewer sometimes, and with it later soldiers (b2:1803, 1870, 2015 ff.) and shots (at the wall b0:2121). READ; its size wasn't measured.

### 2.7 Independence and reach
**MODEL:** effect(p1, p2) = effect(p1) + effect(p2), to the cycle, in

| Scene | Stance of players 1 and 2 | Exact pairs |
|---|---|---|
| Both standing on flat ground, slots free | standing, standing | 60 of 60 |
| The same, 4 bullets up each | standing, standing | 60 of 60 |
| h-bridge 1705 | both in a jump | 30 of 30 |
| h-screen3 1902 | in a jump; in water | 30 of 30 |
| h-wall 5002 | in a jump; standing | 29 of 30 (23 cycles off) |
| h-spread8 3309 | in a jump; prone | 24 of 30 (-1,455 to -1,525; both fire S) |

The first two rows draw from all 64 pads of each player, the others from 36 (no L+R, U+D or three directions).
Reason (READ): the players' code runs one after the other, and each touches its own state. What they share: slots 6 to 9 with two S guns, the 64 sprite entries, scrolling, and who is hit first.

So 64 + 64 frames of simulation give the 4,096 pairs, **except** where one of these acts; such pairs must be simulated. On the machine sums are also not exact while a sample plays, because each 432 cycles more work lose up to 4 more to DMA, and because an input can be dropped (4.3).

**Reach** = how many positions of a 23-cycle window some sum hits. MODEL for each player's 64 effects, taken in one common state; the pairs are their sums. For the first four rows 20 to 40 simulated pairs each were equal to the sum.

| Player 1 + player 2 (flat ground, no enemies) | Different sums | Reach | Span | From, to |
|---|---|---|---|---|
| Both standing, slots free | 666 | 3,445 | 5,096 | -520, +4,553 |
| Both standing, S guns, slots free | 699 | 3,835 | 16,120 | -520, +15,577 |
| Both standing, S guns, slots full | 580 | 2,769 | 2,996 | -520, +2,453 |
| **Both standing, 4 bullets up** | 577 | 2,344 | 2,794 | -520, +2,251 |
| Standing + walking before, 4 bullets up | 602 | 2,361 | 2,778 | -520, +2,235 |
| Both standing, B held before | 160 | 1,321 | 2,367 | -520, +1,824 |
| Both standing, A and B held before | 78 | 754 | 2,145 | -520, +1,602 |
| Standing + jumping without drift, 4 bullets up | 238 | 1,646 | 2,553 | -260, +2,270 |
| Standing + drifting jump, 4 bullets up | 239 | 1,313 | 1,697 | -311, +1,363 |
| Both jumping, 4 bullets up: without drift; drifting | 59; 64 | 481; 391 | 2,318; 606 | |
| Standing + dead | 28 | 472 | 1,409 | -260, +1,126 |
| Both falling through a floor | 12 | 210 | 542 | 0, +519 |

**What follows for a chain** (INFERENCE):
- Both players on the ground, neither A nor B held in the frame before. Prefer d-pad and B; A costs 60 frames of control.
- Then the work without buttons may lie anywhere from about 2,250 below the target to 500 above it, and the window is hit in roughly four of five places.
- B works as a new press only in every second frame. In the frames between, the reach is 1,321, or 754 without A.
- These deltas are for one state each. In a real scene take the 64 + 64 values fresh; walls, enemies and hits change them.

## 3. Heavy scenes

### 3.1 Sums (MODEL, made-up scenes on screen 0's ground, no music)
| Scene | Cycles |
|---|---|
| Two standing players, nothing else | 10,271 |
| + 1, 2, 4, 7 walking soldiers | 12,527; 14,777; 19,285; 26,053 |
| + 1, 8, 16 normal bullets | 10,615; 12,523; 14,783 (16 of S: 15,407) |
| 7 soldiers, 8 bullets | 29,873 |
| 7 soldiers, 16 bullets | 33,701 |
| 7 soldiers, 16 bullets, 9 enemy bullets | 40,909 (S 41,533) |

Rule: **10,271 + music + soldiers × (2,254 + 28 × bullets) + bullets × 282 + enemy bullets × 800 + others by 1.2.** The 282 is a mean of two frames (2.4). Six soldiers and 8 bullets give 27,395, so a whole frame only in calls where the music costs about 2,390 or more.

One player instead of two: 1,975 less without enemies (8,290), and 185 less for each enemy.

### 3.2 What the level offers (READ)
- **Soldiers** come from the generator, into slots 0-6 only: at most 7, besides those of the level data on screen 0. Timer 144 less 5 × weapon strength (S 3, F 1, M and L 2; b2:1697-1780, b7 `weapon_strength`), -2 a frame, -1 in odd frames that scroll: one about every 65 to 72 frames, sometimes three at once while the screen scrolls.
- No generator soldiers on screen 0, or on screens 11 and 12 (`soldier_level_attributes_00`, b2:2212, values `$FF`).
- The first 30 on a screen come from the right edge (X is forced to `$FC`, b2:1869-1885), and only while no living player stands at X `$C0` or more. Later ones come from either side and don't care.
- Odd frames of `$1A` make none on screens 1 to 7 and 10, three of four frames none on screens 8 and 9 (bits 7 and 6, b2:2212); the try is then lost.
- None while no living player can be hit (`ENEMY_ATTACK_FLAG`), so not during the 128 frames after a new life of the only player.
- Everything else is level data (b2:2275-2341): at most six a screen. They stay while they aren't scrolled off, so stopping keeps them.
- Destroyed pill boxes, weapon items left lying and dying soldiers cost too.

Seen: up to 14 enemies at once, 7 soldiers in 37 of 96 frames of h-screen3. The next table is MODEL, no sample DMA.

| Soldiers alive | 0 | 2 | 4 | 6 | 7 |
|---|---|---|---|---|---|
| Mean work, h-bridge | 19,948 | 24,822 | 31,813 | 36,511 | 38,783 |
| h-screen3 | | 22,001 | 28,248 | 30,633 | 33,999 |
| h-spread8 | 20,023 | 26,481 | 27,875 | 36,184 | |

### 3.3 Recipes
**Heaviest steady scene:** screen 8, both with S, 6 to 7 soldiers left alive, scroll stopped, all 16 slots kept full by pressing B every second frame. h-spread8: best 100 frames in a row 39,640 on average, up to 50,001 (`wt/share/heavy.txt`, from the core, samples included). Highest in my sample (MODEL): frame 3357, 45,967 = sound 3,606 in two calls, players 10,267 (one S shot), bullets 4,009, enemies 16,773, sprites 10,117.

**Work near a whole frame** (from the core where `heavy.txt` is named, otherwise MODEL without sample DMA):

| Scene | Work | Why it stays there |
|---|---|---|
| Bridge or screen 3, normal guns, 8 bullets in flight, 5 to 6 soldiers | 27,400 to 30,100 with quiet music | rule above; soldiers come and go, ±2,500 each |
| The wall, turrets, sniper and door alive, both with S | best 100 in a row 30,274 on average (`heavy.txt`) | **no generator:** the wall's parts don't walk away. Between shots 24,500 to 29,500, a shot +7,000 |
| Screens 0 to 1, normal guns | best 100 in a row 30,444 (`heavy.txt`) | |

INFERENCE: the wall is the best place for a long chain. Nothing in it runs out, the players needn't walk (but they must dodge bombs and shots, which costs choices), and the shares that vary (turret bombs, sniper, S shots, music) follow few timers. For the missing part, keep bullets in flight instead of soldiers; S bullets that hit nothing need 321 each.

## 4. Sound

### 4.1 The music's timetable
- `handle_sound_slots` runs once in each handler: full, lag or nested (b7:330, 369). Exception: a lag NMI during `play_sound` (bit 7 of `$1B`) skips it.
- **The music's state and its sample starts are a fixed timetable by handler calls** (MODEL: after 155 of 155 calls the bytes of slots 0-3 are the same with and without effects).
- **Its cycles are not.** An effect in slot 4 makes slot 0 skip its register writes: 5 to 15 less (66 of 155 calls; b1:1264-1289). The drum's tick goes into slot 5; if an effect holds that slot, the tick is refused and slot 3 costs 161 less (36 of 155). Otherwise the tick itself runs in slot 5 and adds up to about 356.
- So the sound cost of a call follows from the call number **and from what is in slots 4 and 5**, that is, from earlier shots. My first comparison (h-bridge against h-screen3, 86 of 86 equal) missed that: in all 155 of these h-bridge calls both slots were busy.
- In all `h-*` inputs the song is loaded in frame 548, so frame 549 makes call 0. Call n is frame 549 + n only while nothing pauses and no lag NMI falls into `play_sound`. The song repeats from call 3,073 on as from 97: a loop of 2,976 calls.
- Notes start only every 6th call. Cycles of the calls of the loop, with no effect of a player:

| Call mod 6 | Slots 4 and 5 | Low | 10% | Median | 90% | High |
|---|---|---|---|---|---|---|
| 0 | either | 653 | 1,427 | 2,423 | 3,593 | 4,903 |
| 1 to 5 | drum tick left in slot 5, as in the game | 522 | 663 | 839 | 1,112 | 1,215 |
| 1 to 5 | emptied before each call (no real state) | 522 | 658 | 789 | 859 | 901 |

- Calls above 1,700: 413 in the loop; the next one follows after 6 calls (342 times, the loop's end included), 12 (61), 18 (8) or 24 (2).
- **Longest quiet stretches** (length from call; no player effect; the lists for 1,300 and 1,700 are the same with the tick, but for 1,000 only the one from 2,845 stays): nothing above 1,300: 23 from 2,839. Nothing above 1,700: 23 from 2,953 and 2,839; 17 from 2,977, 2,929, 2,881, 829, 811, 637, 445, 253. Nothing above 1,000: 11 from 2,845, 2,383, 2,287, 2,191, 2,095, 2,071, 2,047.
- INFERENCE: a chain can be placed on such a stretch, by arriving at the scene at the right call. **A pause does not move the scene against the timetable** (corrected on 2026-12-28): the scene and the song both stand still. MODEL, `w1` from frame 2422: after pauses of 2, 3 and 9 frames the music's bytes are the same as without a pause after the same number of play frames.

### 4.2 Effects
`play_sound` costs 246 to 757, by the number of slots it takes and by whether something of higher number plays there (b1:1513): shot 751, or 427 if it is refused. Landing 427, pause 542, death 751, drum 246. After that the effect costs 66 to 560 a call until it ends.

### 4.3 Drum samples
- READ b1:1764: rate `$0F`, one byte each 432 cycles, 81 bytes (1.2 frames) or 593 bytes (8.6 frames).
- INFERENCE: about 4 cycles a byte and 69 bytes a frame, so about 276. **The bound to use is E3's in `docs/plan.md`:** 4 for each instruction that starts a sample and at most 305 more in a frame. MEASURED: 210 to 264 in 56 to 68 places in work of about one frame, 358 in work of 1.37 frames.
- **How often** (MODEL): the loop starts 262 short and 112 long samples; one is running at the start of 1,313 of its 2,976 calls. The longest stretch without is 33 calls from 2,847, then 22 from 3,002, 2,978, 2,954, 2,930 and 2,906. In the quiet stretch from 2,839 a sample still runs in the first 8 calls.
- **A dropped input.** The game reads each pad twice and keeps the old value if the two differ (b7:961 ff.). A sample's DMA can spoil a read, so a **changed** input is then ignored for that frame. MEASURED, the path parts at `7:C371`, the branch that loads the old value: h-bridge 1737; h-start 1006, 1013, 1030, 1053; h-wall 4132, 4168, 4186: 8 of the 452 frames of section 0. Also h-wall 5002. A model without sample DMA gets such a frame wrong by the whole effect of the input: up to 1,358 cycles with normal guns, 8,285 with a lost S shot. So check every step of a chain in the full core.
- A refused or repeated input isn't lost: it is a new press one frame later.

## 5. Other frames
MODEL, no sample DMA. Pause, death and game over are from one scene (h-bridge 1901 on), set-up and level end from `w1`; none is a bound.

| Frame | Work (MODEL) | Use for a chain |
|---|---|---|
| Pause begins (h-bridge, 14 enemies) | 15,053 | ends it: too short |
| Paused | 14,736 to 15,424 | none; sprites still drawn, no enemies, no player logic |
| Pause ends | the whole play frame again, 39,335 here | back at once |
| Player dies | that frame +600 to +850 (`kill_player`) | then 100 to 108 frames without control of that pad; the scene gets up to 7,000 lighter |
| Both game over, first frame | 15,760 | |
| `$2C=0A`, 96 frames | 21,003 to 29,351 in that scene | enemies still run, but **the pads do nothing** |
| `$2C=05`, 06, 07 | 157,299 to 183,649, once; then about 8,000 | NMIs are off in most of it |
| `$2C=00` of a level | 29,133 (level 1, one player), 30,510 (level 2) | near a whole frame, but single, without control, and its neighbours take about 7,000 |
| `$2C=01` | 6,887 | |
| `$2C=02` | 6,497 to 9,730; the load at its end 257,629 to 308,230 | |
| `$2C=03`, 47 or 48 frames | 8,214 to 12,487 (column and attributes in each) | |
| Title and demo screens | 4,805 to 8,870 | |
| Door destroyed, end walk (`$2C=08`, 09) | 7,182 to 17,669 | |

INFERENCE: pause is useful **before** a chain: it keeps the scene, while `$1A` and `$34` go on. That gives many different sequels from one scene. **What follows from the correction in 4.1:**
- A pause can't bring a scene to a quieter part of the music. Only play frames move the music on, so the time to choose its place is before the scene is built.
- What a pause does choose: `$1A`, and with it the palette's frame (`$1A`&7=5), the drawn half of the bullets and the generator's frames; and `$34`.
- The pause's own sound plays on in slots 4 and 5 for a while after it. For that time those slots, and so the music's cycles (4.1), differ from a run without a pause.

## 6. The lag handler
Place b7:355-376. READ and MODEL:
- **174 + `handle_sound_slots`**, interrupt and `rti` included. If bit 7 of `$1B` is set, no sound: 152 (MODEL).
- 162 seen: 967 (low), 1,249 (10%), 1,409 (25%), 1,759 (median), 2,092 (75%), 3,372 (90%), 4,702 (high). The spread is the timetable of 4.1 plus effects.
- Work above 29,780 includes it. So for a frame with one lag NMI, the program's own work must be 59,561 - 174 - sound for the window, less what samples steal, and up to the parity of sprite DMA. Both sound costs are known once the contents of slots 4 and 5 are (4.1).
- `$34` (random number) is only changed in the idle loop (b7:287), at resets (b7:1125) and by the boss of level 4 (b0:5543), which doesn't concern level 1. INFERENCE: during a chain of nestings it stands still, so soldiers and shots become easier to foresee.

## 7. Model against measured frames
| Frame | Model | Measured | Off | Remark |
|---|---|---|---|---|
| h-bridge 1901 | 40,754 | 40,753 | -1 | one lag NMI; sprite DMA parity |
| h-start 1501 | 27,066 | 27,065 | -1 | |
| h-bridge 1705 | 24,699 | 24,924 | +225 | sample |
| h-wall 5002 | 29,471 | 29,525 | +54 | sample ends in this frame, and player 1's release of B is dropped (+9 for that path) |
| h-bridge 1701 | 26,407 | 26,617 | +210 | sample starts |
| h-wall 5007 | 25,287 | 25,506 | +219 | sample |
| h-start 2001 | 29,287 | 29,540 | +253 | sample |
| h-spread8 3309 | 40,554 | 40,912 | +358 | sample over two frames, one lag NMI |

Sample DMA explains all of it but the parity of sprite DMA and, in h-wall 5002, a dropped input. The start of the handler jitters by the instruction that the NMI interrupts; measured values count from 7 cycles before its first instruction.

## 8. What is open
- "High" values are the highest seen, not bounds. B4 needs the worst paths: 16 enemies that all shoot, a spawn of three soldiers, a column, two S shots.
- The deltas in 2.1 to 2.4 were taken on one flat place. The wall test's length depends on the tiles, so walking values differ elsewhere.
- Not measured: how much `$34` changes a scene later, whether it really stands still in a chain, and whether a scene at the wall can be held within a pad's reach for 18 frames.
- No run here was replayed on `ratnes`.
- The review didn't check: the tables of 1.2, 1.3 and 2.1 to 2.4 value by value, the 736-frame sample, section 5, and the times of a jump, a death and a new life.

## 9. What the review corrected
Each point was checked again against the source or with the scripts.

| Where | Before | Now |
|---|---|---|
| 4.1, summary 6 | effects don't change the music's cycles | they do: slot 0 by 5 to 15, slot 3 by 161, the drum tick up to 356; only its state is fixed. Table with the tick, and for the loop alone |
| 2.6, summary 5 | one-frame choices leave nothing behind | true only while `$34` stands still |
| 2.7 | pads add up everywhere | scope given; the case both standing tested (120 of 120); shared slot, not sprite entries, explains the S pairs |
| 2.7, reach | player 1's effects added to themselves (293 sums, 2,324) | each player's own (577, 2,344); case "B held before" added |
| 0, 1.1, 3, 5, 6 | sample DMA mentioned only in places | said at each table |
| 4.3 | "at most 276" | an estimate; the bound is E3's in the plan |
| 0, 4.3, 7 | 6 dropped inputs, 4 frames not examined; h-wall 5002 only stolen cycles | 8 dropped inputs, 2 from `$34`; h-wall 5002 is one more dropped input |
| 1.1 | 129 cycles of glue counted twice in part | 57 + 2 × 29; the example adds up to 24,699 |
| 2.4, summary 1 | bullet cost without saying it is a mean; six soldiers "make" a frame | both said exactly |
| 3.2 | soldiers of a screen's first 30 from both sides | from the right only; skipped frames added |
| 4.1, 6 | lines 326 and 370; writers of `$34` incomplete | 330 and 369; b0:5543 added |

**After the review, 2026-12-28:** 4.1 said that a pause moves the scene against the music. It doesn't; section 5 says what follows.

Three details differ from the review's text, each by definition: 342 gaps of 6 calls, not 341, because the last gap crosses the loop's end; 1,313 calls with a sample, not 1,359, because only calls at whose start one runs are counted; 262 short and 112 long samples in the loop, by the length written to `$4013` (`$05` and `$25`).
