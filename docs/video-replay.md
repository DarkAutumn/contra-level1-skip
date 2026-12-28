# The recorded skip, rebuilt from its pictures

Written 2026-12-27 on branch `video`. Reviewed by fable on the same day at `d833097` ("ship after fixes") and corrected afterwards; the corrections and the last passes haven't been reviewed. TESTED = seen in runs on our core (`ratnes` where it says so); READ = read in the disassembly; ASSUMED; INFERENCE = my conclusion. Addresses are `bank:address`.
The recording is not in git, nor any picture of it. Video frames count from 0. `tools/video/inputs/README.md` says which console frame each one shows, `docs/video-trace.md` how the recording was measured.

**Summary**
1. **One picture stands still for one console frame, 14374, while two capsules are in flight and the player is in the air. In play, the game's code does that only if `$3B` isn't 0** (section 1, by reading). This holds for any state of play, whatever was
   pressed before.
2. **Could the game's own code have set `$3B` before that? Not from any state that the recording allows.** In every state of game 4 that our pass leaves at picture 14373 (64 of them, `$3B` = 0 in each), no buttons and no random number give the recording's next two pictures
   (section 4). It assumes: (a) the recording is one unedited take of this ROM, with no cheat device; (b) our core's cycle counts are right to within some 7,000 cycles a frame (`$34`, which any other count would change, is equal on `ratnes` for 3,100 frames); (c) the 64 states
   are all there are. The pass tries every button and every random number, but that states may be taken for one, that a picture speaks against a course, and which states the game can start in rest on reading, on tests and on a judge (sections 4 to 6). It is no proof in the sense of `ratnes`.
   (c) matters only for this second question, not for the first.
3. **One input from power-on agrees with every picture of game 4 from its title (11303) to 14373,** on our core and on `ratnes`, and doesn't set `$3B` (section 3).
4. **With `$3B` set to `$01` in console frame 3098 our core gives every picture from there to 17497.** Every other value gives the 306 pictures up to STAGE 2, and with the same buttons no other change of one byte of RAM at that moment does (section 7).
5. So the cause isn't in the game's code or in what he pressed (INFERENCE from 1 and 2). A fault of the hardware, or something else outside of the model, set `$3B` or made the CPU read it wrongly once. Which one, the recording can't tell.

One count of console frames here: that of `tools/video/inputs/game4.pads`, from power-on. **The event is in frame 3098;** its work makes picture 14374. `docs/video-trace.md` counts 14 more: its frame 3112.

## 1. Why one still frame means `$3B`

What the recording shows (TESTED, `docs/video-trace.md`): in 14374 the scroll, the player in the air and both capsules are where they were in 14373, and in 14375 all have moved on. 14374 is a new picture of the console and no doubled one: brightness differs from 14373 by 11 (rms), as it does
between two pictures of the same thing (7 to 17 by the colour carrier's phase), where the same picture twice gives 0 to 0.3.

READ: a capsule moves in each frame in which `run_level_enemy_logic` runs, without asking for buttons. In play `level_routine_04` (`7:CEE3`) runs once in each frame's work and comes to it, but in three cases:

| Case | What it would look like | Why it wasn't |
|---|---|---|
| **a. A pause** (`$25`) | Two frames without logic at least. `7:D038` turns the pause on, and off, only if `$F5` has Start, and `$F5` is what is pressed and not in `$F9`. The same routine (`7:C386`) then puts what is pressed into `$F9`. So Start can't be new in two frames in a row. Pad 2 is taken together with pad 1 before that, and if the two reads of a pad differ, the game takes the buttons of the frame before | One frame. TESTED too: the pass has every pause, and none is left at 14375. No jingle of a pause is heard |
| **b. `$3B` isn't 0** as it is read there | One frame. `$2C` becomes 8, and from the next frame on the sequence after a level runs, in which all moves again. Sound `$46` starts in that next frame | **This is what is seen and heard.** `$46` starts in frame 3099 at cycle 7,794 of the recording, and at 7,846 in our run with the byte set |
| **c. An NMI comes while the work of the frame before isn't over** | One frame or more | In frames 3095 to 3098 the work takes 22,221 of 29,780 cycles at most, over all states and buttons that the pass has there (TESTED). And `$35`, which each frame's work raises, goes on without a slip from 14316 to 14460. Nor would `$46` start |

Nothing else in play skips the logic (READ). Neither the judge, nor what states are taken for one, nor the start of the game matters here. Only the number of cycles comes from the pass, and it has 7,500 to spare.

## 2. Tools

| Command | What it does |
|---|---|
| `tools/video/luma.py`, `forward.py` | the recording as console pixels, and how the console's columns and colours become the recording's |
| `contra video follow` | finds buttons on real consoles, from power-on: a beam of states, frame by frame, judged by their pictures |
| `contra video all` | finds every course of the game that the recording allows (section 4) |
| `contra video inside` | whether runs of `follow` are among the courses of `all` |
| `contra video steps`, `tools/video/steps.py` | repeats steps from the states of `all` on `ratnes` |
| `contra video bytes` | which bytes of RAM, set in one frame, give what the recording shows after it |
| `contra video draw` | our pictures of an input |
| `contra video agree` | which of the recording's pictures an input agrees with |
| `tools/video/mesen.py`, `movies.py`, `glitch.lua` | an input as a movie for Mesen, its check there, and the changed byte as a script (section 9) |

## 3. One input that fits

`tools/video/inputs/game4.pads`. TESTED: 3,071 pictures in a row agree, none left out, no square of 8 by 8 pixels off by more than the noise. TESTED on `ratnes`: the same RAM in all 3,100 frames.

- In 14374 the recording stands still for one frame. This input scrolls on, and `$3B` stays 0.
- With `$3B`=01 set before console frame 3098, whose work makes 14374, nothing else changed (`game4-flag.pads`), the pictures agree again from 14374 to 14700: the still frame, the landing, the walk into the pit, the death, the way back
  into level 1, STAGE 2 (TESTED).
- With other buttons in STAGE 2, `game4-flag.pads` goes on to agree up to 17497, 3,124 pictures after the glitch. In 17498 a small thing is off for the first time, and from 18470 on, in the fight with the boss, this search has lost the thread. Nothing hangs on that
  part, so it wasn't looked into. TESTED on `ratnes`, with the byte changed in its saved state: the same RAM in all 6,230 frames.

## 4. Every history that the recording allows

This answers only the second question: could the game's own code have set `$3B` before frame 3098, from a state that nobody has thought of?

### How

A *course* is all of RAM but the bytes listed below, and all memory that pictures are made of (nametables, patterns, colours). The pass takes the set of courses that agree with the recording up to a frame, runs each with every choice of buttons and every random number, throws out those whose next picture the recording can't show, and goes on with
the rest. Courses that are the same are one. So the set stays small: half of the time 8 courses or fewer, at most 3,520 (inside of a gap in the recording). There is a limit on its size, which was never reached: **nothing was dropped.**

**Result (TESTED):** 64 courses at 14373, `$3B`=0 in each, as in each before. At 14374 only courses in which he presses Start in that frame, a pause. **At 14375 none is left.**

**What this leaves open is a frame without logic,** case c of section 1. If one is allowed at 14374, courses are left for some 180 pictures more (section 7). So the pass is only as strong as the reasons against that case: 7,500 cycles to spare, `$35`, and sound `$46`.

### What is free, and what is left out

| | How the pass covers it | Label |
|---|---|---|
| **Buttons** | They are put into `$F1`, `$F5`, `$F9` in each frame right after the game has read the pads (`7:C23B`), so the effective buttons are what is free, however they came about: both pads (with one player the game takes them together, `7:C386`), a double read that differs, a sample's DMA in the read, the buttons of the frame before taken once more. All 64 of the other six buttons in each frame, opposite directions too. A new press of Start comes with each of A and B; while the game is paused all 128. Select once | TESTED; that Select and pad 2 say nothing in play: tested beside, see below |
| **The random number `$34`** | In each frame that runs an instruction that names it, all 256 values. Such instructions are found by their bytes, tables included. A pointer at `$33` counts as one. An access by an index would escape that; the tests below have made-up values in frames without such an instruction, and none made a difference | TESTED |
| **Time** | See below | |
| **Start** | See below | |
| **A pause** | Section 1 says why it has two still pictures at least. The pass has all pauses, also in the lost frames | TESTED |
| **The recording's gaps** | Each time two console frames are lost, all choices are free in all three frames | |

**Merged as the same**, since later frames can't tell them apart: `$00-$05`, `$07-$17` (scratch), `$34`, the upper three bits of `$1A`, `$F1-$F8`, `$FA`, the directions and Select in `$F9`, `$0197-$01FF` (below the stack), and the last three bytes in `$0200-$02FF` of each sprite that isn't used. READ: scratch is written before it is read, S is `$FF` in the idle loop (that each routine writes its scratch first was not read routine by routine: that rests on the tests), `$F1-$F8` and `$FA` are set
anew when the pads are read. TESTED: in one of 16 runs the same frame ran once more with made-up values in these and in pad 2's `$F2`, `$F6`, `$FA`, and Select held or not; 380,877 runs, all the same. Not made up: `$01F0-$01FF`, where the NMI may have begun to push. Those are dead by reading alone.

Two of these tests failed at first, so the list is not the first guess: `$06` is no scratch (`2:B73A` counts it up without having set it, and gives soldiers their attributes by it), and in some frames a sample's DMA makes the game keep the buttons of the frame before.

### Time

What the logic can see of time, READ but where it says otherwise:

- **`$34`**, stirred by the idle loop: any value (above). With it go the phase of CPU and PPU, the sample timer, the chip's kind and all cycle counts of the frames before.
- **`$1A`** counts logic frames, not time. No logic frame was skipped in the recording (`docs/video-trace.md`).
- **The pads**, if a sample's DMA falls into the read: covered as buttons.
- **An NMI while a logic frame is at work.** The longest work in play of any history that was tried is 25,201 (at 14131) cycles from the NMI (TESTED; the sound is part of the course, so its position in the music counts). A frame has 29,780. Another phase of the
  sample timer changes that by no more than a sample can take in a frame, 4 cycles in each 432, so 276 (READ). In the pass with the loosest judge (section 6), which also keeps states that the recording speaks against, it is 26,725 (at 14359). **That leaves more than 2,700 cycles,** and 7,500 in the frames before the event. So no NMI fell into a logic frame, and handlers never nested.
- **Outside of play,** as the title and the STAGE 1 screen load, work goes on over several frames with lag NMIs. There the work ends at least some 640 cycles before the next NMI. The work is fixed, but for the high score's digits. TESTED: the 240 consoles of the first search whose `$1A` fits (six phases, random first ticks) all took the same frames, and the
  recording's pictures come at the same distances.
- **`$2002`** is read in the NMI's handler (`7:C066`) and while the picture is written. A race with VBlank needs a read as VBlank begins, and then the CPU is in the idle loop. Nothing reads `$2004`, `$2007` or `$4015`. Sprite DMA only takes time.

### The start

- The title was reached by END after game 3, so the table in `docs/research/second-game.md` (reviewed; on `main`) says all that can come along: `$1A`, `$0195`/`$0196`, `$22`/`$1D`, `$24`, the high score, `$20`, `$F9`, `$FE`, and time. TESTED there on `ratnes`: all else at the title is dead.
- The pass starts with all 256 values of `$1A`, `$0195`=`$0C`, `$0196`=`$1F`, `$1D`=1, `$FE`=`$1E`, `$F9`=`$10`, `$20`=0, set before the frame that sets the title up. The recording itself shows one player, three lives (so no code) and HI 20000 (so `$07E0/1` = `$C8`, 0). Start on the title can come in any frame.
- The recording's blinking lets `$1A` have one value modulo 32. The other three bits say nothing (above).
- The sound is silent as the title is set up, and starts with the course (READ). TESTED: another full pass began with 512 states: all 256 values of `$1A`, with each of two sets of made-up values in 1,961 bytes that are dead at the title, sound cells, sprites and scratch among them. It had exactly twice as many courses in each frame looked at (128 at 14373), since what is never written stays different, and the same result.

## 6. The judge

A picture of ours is turned into what the recording would show (brightness for each of its columns, colour for each pair of rows and columns; the weights and the 17 colours that occur are fitted to 60 frames that agree). Of all candidates for a frame the best is found. Each other one is compared with it, only where the two differ:
`verdict = (its error - the best one's error) / (square of the distance between the two)`, summed over brightness and colour. If the recording showed the candidate, that would be about -1, or at most 0 for the best but one; if it shows the best one, about +1.

- **Rule:** out if the verdict is above 0.6 and the two are at least 15,000 apart. All that are nearer stay.
- The judge only knows which is best. If even the smallest worst square (8 by 8 pixels) among all candidates' pictures is above 900, all are out. In right pictures that was at most 703. At 14375 it was 2,108.
- **There is no gap at 0.6** (TESTED): the best is at -1.0 and most wrong ones at +0.9 to +1.1, but in 31 of the 3,071 pictures one was thrown out at 0.62 to 0.8, and in four (12041, 14063, 14064, 14184) others stayed at 0.20 to 0.56. The recording is compressed, so its errors are not plain noise.
- **What protects the true picture** is its distance from the threshold, not a gap: it should be at -1, so it would have to be off by 1.6 to be thrown out. The largest deviation seen in any candidate is 0.94. At 14373 the nearest that was thrown out is at 1.02, at 14374 at 0.99.
- **With 0.8 and 20,000** in place of that, so 1.8 (TESTED, a full pass): up to 940 courses near 14066, again 64 at 14373, and none at 14375. **With 0.9 and 22,500,** so 1.9 (TESTED, a full pass): up to 35,712 courses near 13872, nothing dropped, again the 64 at 14373, and none at 14375.
- Waiting for a second picture that speaks against a course was tried and can't be afforded: much of the picture moves in every other frame only, so wrong ones are all right again in the next, and at 11925 there were 17,668 courses in place of 87.
- The input of section 3 stayed among the courses in every frame of play. TESTED beside: of 25,443 runs that `follow` had found on 588 made-up openings and consoles (six phases, random first ticks), taken every 100 frames from 11900 to 14300, all ended in courses of the pass. And 413,776 pairs of
  courses that were taken for one, or whose pictures were, had the same picture.

## 7. The one byte

TESTED with `contra video bytes`, on an input like that of section 3, with its buttons, at the boundary of the frame: each of the 2,048 bytes of RAM set to each of the 255 other values before console frame 3098, no other change, compared with 14374 to 14679 (306 pictures).

- `$3B` with any value from `$01` to `$FF`: all 306 pictures.
- Every other change: at most the first picture. 901 values of 20 bytes do that (`$18`, `$25`, `$2C`, `$90`, `$FF`, `$0389-$0397`), and all are out in the next.
- The same before frame 3097, one earlier: `$3B` alone again (from 14374 on; 14373 is then wrong, see next). The next best (`$04BE`, `$04C2-$04C5`, 12 values) agree for 45 pictures.
- With `$3B` set before frame 3097 or 3099 exactly one picture is wrong (found with other scripts, by another agent).
- Not tried: other buttons with such a change, two bytes at a time, registers, or a wrong read of the program. One wrong read of `$3B` in frame 3098 does the same as a change (READ: from there on the game goes by `$2C`=8, and sets `$3B` itself as he lands, in the routine at `3:BE0F`).

**A frame without logic at 14374, for whatever reason** (`--still 14374`): up to 14557 the pass still has courses, nothing dropped, since he can press what the game does by itself in the sequence after a level, up to his death in the pit. `$3B` is 0 in all of them. STAGE 2 follows only if `$3B` isn't 0 (READ: `level_routine_05` in
bank 7 goes to the game over screen otherwise). So even then the recording can't go on as it does.

## 8. What it rests on

- **The recording** is one take around the glitch and shows this ROM. Nothing in it says otherwise: pictures and sound go on without a cut, and `$35` and the carrier's phase go through (`docs/video-trace.md`). ASSUMED all the same.
- **The ROM** in the console has the bytes of `baserom.nes`. ASSUMED. The pictures of four games agree with them.
- **The model of the console.** The steps were run on our core. TESTED: 80,056 steps of three frames each, from the courses of the pass (every frame from 14174 to 14373, and every 100th from 11900 to 14300) with made-up buttons on both pads, gave the same RAM on `ratnes`. What both have wrong would be wrong here, but time can't be part of that, except for the length of a frame's work (section 4).
- **Reading,** where the table and the lists above say READ, above all that a course has all that later frames can see. The tests of the merging speak for that.
- Nobody pressed RESET, and power was steady: both would be faults or visible.

## 9. The same in Mesen

Two inputs were searched again for a console that starts as Mesen does, and written as movies that play in Mesen from power-on, for watching. They say nothing new about the cause: Mesen is a third emulator in which the game goes on where the recording glitches.

- **`game4-mesen.pads`** (TESTED): all 3,071 pictures from 11303 to 14373, `$3B`=0 throughout, then he lands and stands there for 600 frames. With `$3B` set to 1 before its frame 3130 (`glitch.lua` does it in Mesen) also the 327 pictures from 14374 to 14700.
- **`whole-mesen.pads`** (TESTED): games 1 to 4 in one go, 13,978 of 14,374 pictures: all of games 1 and 2; in game 3 all but 329 at the boss; in game 4 all but 67 from 14275 on, after a jump that begins a frame late. With the byte set before frame 14902 all 327 after the glitch.
- **In Mesen** 2.1.1 and MesenCE `142884b5`, with `baserom.nes` and `contra.nes`: all 2,048 bytes of RAM equal to our core's in every frame (`movies.py`, which plays the movie file itself). The two differ in their rule for an NMI in a taken branch; neither input gets there.
- `contra video follow` keeps the CPU's kind and that rule in the first line of its NODES files (`cpu --early-chip --mesen-branches`), and refuses to go on with other ones.
