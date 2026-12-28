# Nested logic frames: how near, how deep, and by which buttons

Steps B1, B2 and B3 of `docs/plan.md`. ROM: `baserom.nes`, SHA-256 `26541a55…`. "Our core" is `crates/core` with the probe `Nesting`; "`ratnes`" is the proof-checked build.
Numbers are TESTED on our core unless they say otherwise. None is a bound. INFERENCE marks what nothing tests.

## Answer to Gate 1

**A chain grows, and one of 105 bytes leads out of level 1 while the door has never existed** (section 5). Logic frames of level 1 play are often longer than a frame, for up to 131 in a row in the inputs we have, and both players' buttons can end one after the other in the window. The chains, with the
unchanged ROM, RAM zero at power-on and nothing but buttons, are in `evidence/nesting/records.md`, each confirmed on `ratnes` from its own stack bytes, and those that lead out in `evidence/skip/`.

Both outcomes that would have ended the search, "play stays well below a frame" and "no chain grows", are refuted.

## 1. The window (B2)

From the code at `7:C0AB`: `LDA #0; STA $1B; PLA; TAY; PLA; TAX; PLA; PLP; RTI`. The CPU looks for an NMI before the last cycle of each instruction. So the window is 23 cycles long.
**Slack** is the cycle of the next NMI's edge minus the cycle of the write to `$1B`.

| Slack | The NMI comes before | Registers left | Bytes that stay |
|---|---|---|---|
| to -4 | the write | | a lag NMI, nothing stays |
| -3 to -1 | `$C0AF` PLA | P A X Y | 7 |
| 0 to 3 | `$C0B0` TAY | P A X | 6 |
| 4 to 5 | `$C0B1` PLA | P A X | 6 |
| 6 to 9 | `$C0B2` TAX | P A | 5 |
| 10 to 11 | `$C0B3` PLA | P A | 5 |
| 12 to 15 | `$C0B4` PLP | P | 4 |
| 16 to 19 | `$C0B5` RTI | | 3 |
| from 20 | whatever was interrupted | | nothing |

- Checked by **forced** NMIs (the PPU's beam is moved, a test only) in each cycle, on Contra (`core/tests/contra.rs`, `forced_nmis_in_every_cycle_of_the_window`) and on a synthetic program. INFERENCE: a sample's DMA inside the window makes it up to 4 cycles longer.
- The bytes, from the top: return address high, low, P (from the interrupt), then what is left of P, A, X, Y (from the handler). With every cycle as likely as the next, a nesting leaves 5.0 bytes.
- **With d handlers suspended the chain goes on in a wider window:** a logic frame that ends earlier returns into the pulls of the one below, and an NMI there finds the flag clear as well. That adds up to 26 cycles for each. The depth then stays or falls, but the chain lives.
- A second place where the flag is clear while a handler works, from the start of the handler to `inc $1B` (`$C09F`), was not hit in any of the 478,045 logic
  frames of section 2: all but one interrupted the idle loop, and that one the pulls at `$C0B0`.

**What lies at each address** (`ram.asm`; bytes = sum of the table above over the chain)

| Bytes in use | Next handler's top | What the frames on top of that push over | Who else uses it |
|---|---|---|---|
| 0 | `$01FF` | down to about `$01DB`: a logic frame needs up to `$24` bytes with a lag NMI in it | reserved, `$0197-$01FF` |
| from about 68 | `$01BB` | `$0196`, `$0195` | `exe_soldier_generation` writes the screen's number to `$0195` when it differs from `$64`, and 0 to `$0196`; so it does in every logic frame once a push has changed them |
| from about 70 | | `$0194`, `$0190-$0193` | end of the level only, written before they are read |
| 73 to 90 | | `$0182-$018F` | nothing |
| from about 90 | `$01A5` | `$0181` and below | the sound's variables, written in every logic frame and every lag NMI |
| 103 to 106 | `$0198-$0195` | live return addresses at `$0195/$0196` | see section 5 |

## 2. How long the logic frames are (B1)

`contra nesting corpus` measures every logic frame of an input. These are the 44 corpus inputs `c01` to `c44`, 478,045 logic frames. Later inputs of the corpus are not in the tables. Work is the time from the NMI's edge to the write to `$1B`, lag NMIs and DMA included. A frame is 29,780.5 cycles.

| Kind | Logic frames | Median | 99% | Most | With a lag NMI | Least slack |
|---|---|---|---|---|---|---|
| Title | 15,709 | 8,814 | 12,260 | 198,478 | 53 | 9,987 |
| Demo | 7,977 | 8,205 | 22,872 | 303,187 | 7 | 584 |
| Level set-up (`$2C` 0-3) | 26,347 | 8,662 | 12,487 | 254,868 | 107 | 644 |
| **Play** (`$2C` 4) | 400,415 | 15,136 | 24,271 | 39,434 | 194 | **3** |
| Paused | 12,586 | 7,809 | 11,648 | 20,236 | 0 | 9,545 |
| Score after the last life (`$2C` 0A) | 6,684 | 8,649 | 15,622 | 19,402 | 0 | 10,379 |
| Reset (`$2C` 5) | 68 | 181,523 | 181,815 | 181,815 | 66 | 253 |
| Game over screen | 8,259 | 9,925 | 14,727 | 15,285 | 0 | 14,496 |

The long ones outside play load graphics with NMIs off, so they take one lag NMI at most.

Work in play, by players:

| Cycles up to | 10,000 | 15,000 | 20,000 | 22,500 | 25,000 | 27,500 | 28,500 | 29,500 | 29,780 | 32,500 | 35,000 | 37,500 | more |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| One player | 13,077 | 129,295 | 61,062 | 4,318 | 1,136 | 265 | 20 | 11 | 1 | 4 | 0 | 0 | 0 |
| Two players | 728 | 50,643 | 107,643 | 22,940 | 6,946 | 1,757 | 211 | 133 | 35 | 53 | 94 | 38 | 5 |

Median / most (logic frames), by enemy slots and player bullets in use:

| Players | Enemies | 0-2 bullets | 3-5 | 6-8 | 9-16 |
|---|---|---|---|---|---|
| 1 | 0-3 | 11,070 / 21,398 (44,587) | 13,208 / 23,231 (98,172) | 14,072 / 21,432 (1,232) | 14,467 / 22,105 (383) |
| 1 | 4-6 | 13,952 / 23,212 (8,168) | 16,205 / 26,421 (48,592) | 18,040 / 25,964 (705) | |
| 1 | 7-9 | 17,964 / 26,841 (942) | 19,615 / 29,744 (5,719) | 20,718 / 26,417 (136) | |
| 1 | 10-16 | 23,967 / 28,894 (71) | 23,659 / 32,164 (479) | 25,071 / 25,653 (3) | |
| 2 | 0-3 | 13,271 / 23,005 (19,241) | 14,660 / 26,207 (29,261) | 16,691 / 31,399 (89,491) | 17,945 / 28,361 (2,894) |
| 2 | 4-6 | 16,543 / 26,025 (1,551) | 18,072 / 29,367 (11,092) | 20,158 / 33,324 (31,519) | 20,575 / 29,754 (670) |
| 2 | 7-9 | 18,185 / 28,807 (215) | 20,897 / 37,670 (1,225) | 23,268 / 39,434 (3,897) | 25,814 / 31,910 (101) |
| 2 | 10-16 | 26,340 (2) | 24,265 / 25,059 (6) | 29,007 / 38,936 (60) | 29,602 (1) |

- **Scroll:** median 14,201 in 248,765 frames without, 16,556 in 151,650 with one pixel.
- **Heaviest:** 39,434, c41 frame 7915 (screen 6, two players, 8 enemies, 8 bullets). Next c34 19095, 19107, 19119.
- **Least slack:** 3 cycles, c41 frame 8030, and the only NMI of the corpus in the window: depth 1 at `$C0B0`. `ratnes` has `C0 B0` at `$01F9/$01F8` in frame 8031. Next: 20 (c35 3043), 22 (c41 8035), 26 (c43 6955), 28 (c06 7583).
- **Longest runs of frames longer than a frame:** 77 (c41, to 7971), 48 (c34, to 19151). In `crates/corpus/hbridge.pads`, made for it: 131, with up to 44,541 cycles; another of that kind, not kept here, 171, up to 50,001.
- One player alone got over a frame 4 times in these 209,189. Section 4 has 217,195, with `w1` and `p1`.

## 3. What moves the work (B3)

`contra nesting spread` tries every pair of buttons for one logic frame. With opposite directions, 4,096 pairs, they give in c41 7971-8060 3 to 502 different ends for each frame, over 1,000 to 4,000 cycles, and 14 of 85 frames have a choice that hits the window.
What costs how much is in `docs/research/frame-work.md`, confirmed here where the search relies on it:
- The two players' effects add up nearly always, so 64 + 64 runs tell which of the 4,096 pairs to try, or 36 + 36 which of 1,296.
- A player who stands, with A and B up in the frame before, has the most choices. One in the air has almost none.
- The music is a timetable by the number of NMIs, and every sixth step can cost 2,000 to 4,000 cycles more. **Without that in the search, no chain got past such a step; with it, chains grew from 56 to 89 bytes in the first run.**

## 4. The search

`contra nesting beam PADS[,PADS…] DIR --frames A-B --beam N --seed N --jobs J` (`cli/src/beam.rs`) goes on frame by frame with many states at once. Every logic frame that begins in A to B may begin a chain. Files that it wrote can be its
input again: then it goes on from their chains. **It gives the same files for the same options on any number of threads** (`a_beam_is_the_same_on_any_number_of_threads`). `--seconds` cuts it off after some frame and says so.
- **One state:** each player's choices are run alone, 36 without two opposite directions. The effects add up, so their sums tell which of the 1,296 pairs end in the window, and only those are run. In 40 states, with all pairs run as well, no way
  to go on was missed.
- **States that differ only in what is left on the stack** have the same choices with the same ends. They are tried together: up to 72 runs for the first plus the pairs that should hit, and only such pairs for each other one. The search reckons
  with 80 and 10. That was the largest step forward: 40,000 states in a frame for what 5,000 cost before.
- **Which states are kept:** those with the most bytes, if a run without buttons ends 600 to 1,800 cycles before the NMI and the sound of the next frames fits. A family (all that were one state 3, 6 or 12 logic frames ago) and a level (6 bytes) get
  a limited part. Without those limits whole beams died in one frame.
- **With 94 to 98 and with 101 bytes** every state is tried, as far as the runs suffice, since each has other registers on its stack. With 105 every pair of buttons is tried if the bytes for the known way out are there (section 5), else 60. States with
  104 bytes and more come last, since their handler returns into RAM. Jams are counted by place. What leaves level 1 is played on for 1,200 frames and written.
- Runs leave out the picture (`Nesting::quick`), which is exact for Contra's RAM and times, also on the way out (`the_quick_way_is_exact_for_contra`, `buttons_alone_lead_out_of_level_1`). A run that reads `$2004` or `$2007` is dropped and
  counted. A read of `$2002` whose bits 5 and 6 are used is not guarded; Contra uses only bit 7. `.state` files made by the search have a PPU that hasn't fetched; replay the `.pads` for a full state.

**What a scene needs:** seven soldiers for the whole time, the players far apart, one near each side, and quiet music. The music's loud steps cost 2,000 to 4,000 cycles more. They come every sixth frame, but hardly from 3388 to 3428, if the song began
in frame 549. In scenes with the players close together a state had a third as many ways to go on.

**One player,** before any chain was searched for. What the 217,195 logic frames of one-player play in `c01` to `c44`, `w1` and `p1` say:
- Four got over a frame, all in `c03` within 31 frames, at the bridge of screen 4 while it scrolls and explodes:

| Frame | Work | Sound call | Enemy slots | Bullets | Scroll |
|---|---|---|---|---|---|
| 5403 | 31,933 | 2,981 | 11 | 4 | 1 |
| 5427 | 32,164 | 3,007 | 12 | 3 | 1 |
| 5431 | 32,087 | 988 | 12 | 3 | 1 |
| 5433 | 31,386 | 3,554 | 12 | 4 | 1 |

- In the slots: five soldiers, type `$06`, type `$04`, the bridge (`$12`) and three of type `$02`, for some of the time an enemy bullet. The gun is the first one, without rapid fire.
- **Around them play stays near a frame by itself:** 38 logic frames in a row from 5402 have at least 25,000 cycles, 25 from 5412 at least 26,000, 7 from 5419 at least 27,000. At most 2 in a row (5422, 5423) are over or within 1,000 of a frame.
- **Without the loud sound calls** (less than 1,300 cycles) the greatest is 32,087 (`c03` 5431), then 29,744 (`c05` 2414, screen 3, 9 slots), 29,422 and 28,901 (`c03` 5422, 5423).
- **Controller 2** (one-off runs, no command here repeats them): the game takes both pads together, `$04` = pad 1 or pad 2 (`load_controller_state`). The same buttons on pad 2, on both, or divided between them gave the same cycles and, but for the cells of the pads, the same RAM in `w1` from frame 701 to
  876. In 877 a sample's DMA fell into the reading, which changes the two pads differently. So pad 2 gives no choices of its own but in such frames. But two normal pads can press left and right, or up and down, at once: 64 choices instead of 36.
- INFERENCE: what is missing is the number of choices. In the scene of `skip-2` all 4,096 pairs of buttons lead to 323 to 354 different states in a frame, and 0 to 24 pairs end in the window (`contra nesting spread`, frames 3388 to 3393). One player's 64
  would give about 18 different states. A chain of 15 to 21 logic frames needs about one deeper state after each state.

### One player: where the search stopped, 2026-12-28

Fable reviewed the search's code, held the beams' and what-ifs' figures against their logs, and the least chain against T3 (2026-12-28). The last measurements of lag handlers, made after that, are not reviewed. The target: one player, controller 1 alone, a normal pad (never two opposite directions), pad 2 at 00 from power-on.

**Best: four links, 27 bytes.** `evidence/one-player/lag-27.pads`, phase 2/1, all RAM equal on the proof-checked `ratnes` and our core. Two numbers, kept apart:

| Lowest S at `7:C060` | Reached | To get below `BD`, the exception of T1 and T2 |
|---|---|---|
| a new logic frame (`$1B`=0) | `E1`, frame 3396 | 64 bytes of chain |
| a lag handler (`$1B`=1), on top of the same chain | `D6`, frame 3397 | **47 to 51 bytes** if the NMI comes where all seen ones came; **29 to 31 on paper**, if it came at the deepest call |

**For T3, the claim that counts now** (`../proof/README.md`), it takes 64 bytes for a new logic frame, 56 for a lag handler (S below `A7`; 27 bytes of the logic frame's own calls while `$1B` is 1, and the interrupt's 3) and 62 for one inside of the sound's code. So 56 bytes, 8 links, at least.

The known way out needs 105 bytes. **How deep it can go is open: a search that finds no more proves nothing.** The user decided on 2026-12-28 to leave it there, without a bound.

**The lag handler on top** (TESTED on the inputs named, no bound):
- **5,170 lag handlers in 24 inputs** began 7 to 17 bytes below their logic frame's own S, mostly 11 (`lagrel.txt`; frames 500 to 5999 at most; many inputs share their beginning, so the same handlers count more than once).
  - One player, 11 inputs (`u1` to `u4`, `p1`, `w1`, `lag-25`, `long-28`, `one-pad-2`, `one-pad-4`, `q4-1`): 2,382, at most 13. That gives 51.
  - Two players, 10 inputs (`b1`, `hbridge`, `hstart`, `hthree`, `hten`, `hwall`, `p2`, `p3`, `qthree`, `w2`): 2,316, at most 17, in `hten` and `hwall`. That gives 47.
  - The rest: the game's own demos, at most 15, and the two chains with a second pad, at most 13.
- **On paper:** a logic frame's own calls hold up to 30 bytes in `long-28` and `q4-1`, 32 in `u3`, `x2`, `x4` and `p2` (two players). With the interrupt's 3 that gives 31 and 29 (`lagdeep.txt`).
- **A lag NMI can come in the middle of the enemies' part, where the deep calls are,** with one normal pad: `evidence/one-player/lag-enemies.pads`, phase 0/0, frame 3332, and `q4-1` frames 3308 and 3392, 29,780 cycles after the logic frame began (`q4-1-lag-in-enemies.txt`). The calls were
  shallow at those moments, S=`EF`, `EF` and `F1`.
- **How late that part ends at the latest**, counted from the logic frame's begin, where no NMI came before (`parts.txt`): one player 29,417 (`q4-1`), 27,767 (`u3`), 26,747 (`long-28`), 25,714 (`x2`), 23,733 (`x4`); two players 28,121 at the wall (`p2`). So 360 to 6,000 cycles are missing in one
  player's other frames, 1,700 in two players', and none in the three above.
- The last instruction 20 bytes down was at 17,728 with one player (`long-28`, `q4-1`) and at 23,533 with two (`p2`; `tail.txt`). INFERENCE: an enemy that fires or is hit later in that part would call as deep there. So for 29 to 31 bytes no cycles are missing, only the right moment.
- A lag handler itself uses at most 17 bytes below its S (1,109 of them in six inputs, `lagdeep.txt`).

**What was tried.** Phase 2/1, screens 4 to 6. "Deeper" = different states one link deeper, for each state tried with 0 / 1 / 2 / 3 links.

| Run | Scene | Beam | States tried with 0 / 1 / 2 / 3 / 4 links | Best | Deeper |
|---|---|---|---|---|---|
| `G1` | `x2`, `u3`, `x4` together | 10,000, the cheaper kind | 660,300 / 109,100 / 17,485 / 3,809 / 229 | **27** | 0.33 / 0.29 / 0.43 / 0.07 |
| `A1` | the same | 3,000 | 205,654 / 41,316 / 5,844 / 770 / 149 | 25 | 0.29 / 0.19 / 0.18 / 0.12 |
| `v2` | `u3`: dry, platform at Y=$44 on screen 5, spread gun, soldiers below him | 2,500 | not kept: stopped in frame 3400 | 26 | |
| `y-x2`, `z-x2` | `x2`: the same platform, M gun, 13 enemies | 300 | 10,605 / 1,282 / 157 / 9 / 1; 7,828 / 1,640 / 179 / 24 | 18, 18 | 0.22 / 0.23 / 0.06; with prediction 0.48 / 0.15 / 0.16 |
| `y-x4`, `z-x4` | `x4`: screen 6, dry, M | 300 | 10,871 / 651 / 45; 9,158 / 797 / 77 / 4 | 14, 17 | 0.15 / 0.12 / 0; 0.15 / 0.13 / 0.13 |
| `y-x3`, `z-x3`, `y-x1` | `x3`, `x1`: the platform, M; too light by 1,000 cycles and more in most frames | 300 | | 11, 11, 7 | 0.11 / 0.01; 0.12 / 0.02; 0.03 |

- **Why chains die:** fewer than one deeper state follows a state. In `G1` the states tried fell to 1/6, 1/6, 1/4.6 and 1/17 from one link to the next. Three times as many states as in `A1` gave two bytes more and no fifth link. Two players had about one deeper state. INFERENCE: with fewer than one, a wider beam
  adds a link or so, and no more.
- **What would be needed** (INFERENCE, from one small run each) is finer control, not longer frames. WHAT-IFS with a beam of 300 through the quiet music, from one input of `A1`, made with `contra-17`, which is older than this commit's code. No pad can do this:

| Made up | Most links | Most bytes | Deeper after 0 / 1 / 2 links |
|---|---|---|---|
| nothing | 3 | 21 | 0.15 / 0.14 / 0.09 |
| each logic frame 250 cycles longer | 4 | 21 | 0.21 / 0.20 / 0.31 |
| 500 | 4 | 22 | 0.26 / 0.19 / 0.13 |
| 1,000 | 4 | 19 | 0.38 / 0.36 / 0.11 |
| each choice with 1 more end | 4 | 24 | 0.25 / 0.32 / 0.21 |
| 2 more | 4 | 26 | 0.40 / 0.53 / 0.41 |
| 4 more | 7 | 37 | 0.68 / 0.81 / 0.95 |
| 8 more | 8 | 44 | 1.42 / 1.64 / 1.91 |

- **What one normal pad can do in a frame:** 13 to 23 different ends, which hit 161 to 233 places of the NMI by the cycle; in the air 6 and 65. With the M gun on dry ground the beams' states had 340 to 410 (counted from states, not with the same script).
- **Most chains go on** if the next logic frame ends within 300 cycles of the NMI without any button. A scene that is 1,000 off gives nothing.
- **Music:** quiet from frame 3390 to 3412 in phase 2/1, 3404 to 3426 in 0/0 (call n is frame 565 + n in phase 0/0 with one player).
- **Long frames exist with one normal pad:** `evidence/one-player/long-28.pads`: 28 logic frames in a row over 29,780 cycles, 47 over 28,000.
- **On other consoles** (`one-pad-4.pads`, our core): the same RAM with `--keep-late-byte`; other RAM with early chip or slow load, in the five other phases, and with each of 16 other first sample ticks. The full 144 weren't run, and nothing of this for `lag-27`.

**The cheaper beam:** for one player it runs only the buttons that should hit, by what they did before in such a stance: some 3 runs a state instead of 27. One state in 16, and each with 15 bytes or more, still gets all 36. What the prediction misses isn't counted. In the outputs of `f1` and `G1` "always end too early", "too late", "never in time" and the lines "dry, ahead" are mostly predictions; since then the tool counts only measured ones there.

**Not tried:** scenes made for the quiet frames, `WorkModel`'s crowds at the second bridge, and heavier frames made on purpose on top of a chain, for a lag handler deep in the enemies' part.

**Where things are:** scenes, chains, scripts and the output of the runs in `wt/share/depth-pause/`, those of the last day in `after-pause/` there (not in git). The `.txt` files named above are there too, with the scripts that made them. `contra-19` there made `G1` and is the code of `742343b`; `contra-17` made the what-ifs.

**The core:** `crates/core/src` is that of `7f76370` but for a comment in `test_roms.rs` and the probe `nesting.rs`, which now also keeps a lag handler's S and can make a logic frame longer for the what-ifs. Without `--made-up` and `--knobs` that does nothing.

## 5. The way out

`evidence/skip/skip-2.pads`: 4,645 frames, two players, phase 0/0 (PPU lead 6, first sample tick 1024, late chip), RAM zero, nothing but buttons, and never two opposite directions. Our core and the proof-checked `ratnes` have the same RAM
in every frame. Stock Mesen, started in the same phase, plays level 2 as well: `evidence/skip/check.py` checks
that. The test `buttons_alone_lead_out_of_level_1` runs it on our core.

| Frame | What happens |
|---|---|
| to 3443 | A chain of nested logic frames on screen 3 (`$64` = 03) grows to 105 bytes. At the loud call in 3429 it falls back and climbs again |
| 3443 | It ends. The last handler's RTI goes to `$0003`: BRK, BRK, `SLO $B320` at `$0007`, RTS at `$000A` |
| 3444 | An NMI has come right after the RTS, and its logic frame runs. Then the RTS's address follows, `1:A5B6`, data in bank 1. There `DEC $38,X` at `1:A5B9`, with X = 3, makes `BOSS_DEFEATED_FLAG` (`$3B`) FF. The rest unwinds and the game goes on |
| 3445 to 4121 | `$2C` = 08, 09: the players walk off to the right, as after a victory. No button is pressed any more |
| 4122 | `$30` = 01 |
| 4365 | Level 2 is played |

- **The door:** no enemy slot has type `$11` and a routine in any frame of level 1. `7:E740` (`boss_defeated_routine`) and `7:EAEA` (`level_boss_defeated`) never run.
- **What it needs** at the end of the last logic frame:
  - `$0195/$0196` = 03/00, the soldiers' counters, as the return address: 105 bytes.
  - An instruction of three bytes at `$0007`, so that `$08/$09` are only its operand, and 60, the RTS, at `$000A`, as on screen 3. `$07` is 63 less the tiles drawn: 0F in `skip-2` (48 tiles), 19 in `skip-1` (38).
  - B5 A5 B0 at `$0197`: the interrupt at 101 bytes came at `$C0B0` with P = 85, which it saves twice. And the step from 101 to 105 bytes, for then X is `$64`, the screen's number.
- Six opcodes that aren't official run in `skip-2`: the SLO, and five after the decisive store (`1:A5BB` and following). `ratnes` and Mesen have them as we do.
- **One phase:** it holds in this phase with this first sample tick, and there with 6 of the 8 settings of the CPU's and the chip's switches (`contra consoles evidence/skip/skip-2.pads`: 6 of 144). With early chip and
  slow load together the RAM differs from frame 1637 on. Another phase or first sample tick needs a chain of its own.
- `skip-2-quiet.pads` is the same without the 3,375 presses of 9,032 after which the whole machine is soon as it was (`contra quiet`).

**`skip-1.pads`, the first one found:** 4,601 frames, out in 3400, level 2 played from 4319. In 444 of its pads, all from frame 3363 on, two opposite directions are pressed, which a normal pad can't do. With them each player had 64 choices instead of
36 in a frame, and a state had 1.5 to 2 deeper states after it instead of about 1. In that run 56 of 4,920 tries at 105 bytes led out, 4,412 jammed and 452 were harmless.

**How they were found.** Both runs came before the search was the same on any number of threads.
- `skip-1`: `contra nesting beam` at commit `0d4e40d` plus changes that were never committed (`--aim`, `finish()`), on `crates/corpus/qthree.pads`, `--frames 3290-3400 --seconds 900 --jobs 20 --seed 1 --width 600 --aim 66,3B`, out after 412 s. It
  can't be repeated exactly.
- `skip-2`: binary of the tree between `51f245d` and `118e0c9` (same search as `118e0c9`, not byte for byte the same source), on `p3-00-h501`, `p3-00-0348-a701` and `p3-00-0348-a703` in `evidence/nesting/scenes/`,
  `--frames 3372-3425 --seconds 2100 --jobs 20 --seed 101 --width 8000`, out after 1,556 s: 12 states with 105 bytes had the way out open, and 96 of their pairs of buttons lead into level 2. It can't be repeated exactly either.

## 6. Forced nestings (a test only)

`contra nesting forced` puts the NMIs into the window by moving the beam, 1 to 40 times in a row. From 296 states of `hbridge` 1800-2300, 24 runs for each depth, seed 1: all unwind harmlessly up to depth 17; at 18 2 of 24 jam, at 21 10, from 23 on
20 and more; from 24 on some end with other values in `$18` or `$2C`. None got past level 1 in these 960 runs.

**Lead 2, `init_APU_channels` when the door goes** (`w1.pads`, frame 3967): in a one-off run an NMI was forced 2 to 419 cycles after the `jsr` at `7:E740`, one cycle after the other. As the input is, none jammed within 5 frames. With a note of
sound slot 3 made to end in that NMI (`$0103` poked), all 98 cycles from 29 to 126 crash the game in the next frame, and no others: `$07ED` is 1, and the enemy loop goes on with bank 1. The test `a_forced_nmi_while_the_door_goes` keeps 8 of these
cycles, the edges included. INFERENCE: the stretch ends at 126 because slot 3 is cleared then; `$07ED` stays exposed longer. **This call needs the destroyed door, so it is no way past it.** The routine has more callers; none was forced here.
BY READING, the others in level 1 run in its set-up and its end, not in play (`docs/research/second-reading.md`, 4.3).

**One NMI more before every instruction,** wherever NMIs are on, from all states of the library: `contra forced`. What it found is in `docs/research/forced-nmis.md`.

## 7. Commands

```sh
C=crates/target/release/contra
$C corpus crates/corpus/seeds.tsv DIR; $C nesting corpus crates/corpus/seeds.tsv DIR table.tsv       # section 2, c01 to c44
$C nesting spread DIR/c41.pads --dot-offset 1 --get-first 1 --frames 7970-8060                       # section 3
$C nesting steer crates/corpus/hbridge.pads --frames 1772-1860                                       # reach and sound of each frame
S=evidence/nesting/scenes; $C nesting beam $S/p3-00-h501.pads,$S/p3-00-0348-a701.pads,$S/p3-00-0348-a703.pads DIR \
    --frames 3372-3425 --beam 8000 --jobs 20 --seed 101                                              # section 4, about half an hour
$C nesting beam x2.pads,u3.pads,x4.pads DIR --frames 3347-3402 --beam 10000 --jobs 4 --dot-offset 2 --get-first 1   # `G1`, 81 minutes on a loaded machine
$C nesting beam SCENE.pads DIR --frames A-B --beam 300 --knobs 4                                     # a what-if, writes nothing
scripts/one_player.py evidence/one-player/lag-27.pads 2/1                                            # every handler's S, on ratnes too
$C replay evidence/skip/skip-2.pads --watch 3B-3B --reach 7:E740,7:EAEA                              # section 5
$C nesting forced crates/corpus/hbridge.pads --frames 1800-2300 --ticks 24 --seed 1                  # section 6
D=wt/states; $C states crates/corpus/states.tsv $D; $C forced crates/corpus/states.tsv $D OUT         # section 6, an hour or two
scripts/chain.py evidence/nesting/bytes-089-bridge.pads 0/0 6                                        # ratnes's stack
```
