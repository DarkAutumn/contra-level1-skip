# Report: can stage 1 of Contra (US) end without the boss?

As of 2026-12-28. PROVED, CHECKED-BY-TOOL, TESTED, READ and INFERENCE mean what `DETAILS.md` says; ASSUMED is what the proof takes for granted. "Accepted" means CHECKED-BY-TOOL by a checker that is itself PROVED.

## Answers

| Question | Answer | Kind |
|---|---|---|
| Can buttons end stage 1 early in a one-player game? | No, up to the limits below | accepted |
| Can one player reach those limits? | Not known. The best input found has 27 bytes of the 56 it takes at least | TESTED; no bound |
| Can two players skip the boss? | Yes, with inputs chosen by a computer, on three emulated consoles | TESTED |
| Did the game's code do what the recording shows? | No way of playing that looks like the recording leads there | complete search on our model of the console, no proof |
| What explains the recording? | One byte, `$003B` "boss defeated", not 0 in one frame, or misread once | TESTED; its cause can't be told |

## 1. The theorem (T3)

> Take ratnes's model of an NTSC NES with the unmodified ROM of Contra (US), program SHA-256 `d41e28b1...`. Begin at power-on with any RAM, or at a title screen at which 25 bytes of RAM hold values from a list (E). No RESET. Let anything be held on both controllers at any time.
>
> If RAM then says that stage 1 has ended (`$18`=6, or `$18`=5 with `$30` not 0 or `$2C` 8 or 9), and, from power-on, the program has passed `7:C011`, then not later than that, and since the beginning, at least one of these happened:
> 1. The CPU stood at `7:E740`, the routine of the destroyed boss door, with no hit points left in that slot, in stage 1 (or a demo was running; READ: then 2 came first).
> 2. A demo started (`7:C2B1`).
> 3. A two-player game started (`7:C3D6` with `$22` not 0).
> 4. An NMI handler began at `7:C060` too deep on the stack:
>    - with 67 bytes or more in use and `$1B`=0, so that a new round of game logic begins;
>    - with 89 or more, unless `$1B`=`81`, that is, unless the game was setting up a sound;
>    - with 100 or more in any case.

Bytes in use are counted from S=`FF`, the 3 of the interrupt included. `7:C011` stands right behind the program's first write to RAM, which sets `$18` to 0. Before it RAM holds what was left as the power came on, and that may be `$18`=6.

**What it rests on**
- **PROVED in Rattle:** if `spancheck` accepts a map, the claim holds on ratnes's console model. ratnes branch `contra`, `14986892`, here as `patches/ratnes-checker.patch`; `make check` green, once without any cache.
- **CHECKED-BY-TOOL:** `spancheck` accepts our map of Contra for `proof/t3.claim` with both beginnings (three more lines, made from the ROM by `proof/pieces/nmi.py claim t3.claim`, SHA-256 `331eb7e6...`): 1,416,150 rows, 106,470,624 checks, run twice, the second time with a build of its own. So one also trusts that the compiled checker ran as its source says. There is no single proof term with Contra in it.
- **Controls, all refused:** the limits of 89 and of 100 bytes one byte further out; and, for T2 on the same map, a door with 1 hit point and a map with one row missing. The limit of 67 has slack (INFERENCE, from checks of single depths): a limit of 74 seems to hold, 75 is refused.
- **ASSUMED:** E, at each title but those that follow power-on, or another title with E, with none of the four in between and with the sound silent. READ and TESTED behind RESET and behind END after a game over; false behind a demo that ran out and while the tune of a game over plays.
- **Not covered:** a game begun by pressing Start while a demo runs. There is no title before it.

**What it doesn't say**
- Nothing after the first of the four. In an earlier game of the same session a destroyed door counts too; that's what the second beginning, at a title, is for.
- Nothing about RESET, other versions of the game, or a console that fails.
- Not that a skip follows from point 4. The only way out that we know takes 105 bytes.

Details: `proof/README.md`; what a reader has to trust, step by step: `docs/span-chain.md` in the patch.

## 2. How near one player gets to point 4

The game does its work in the interrupt handler. If that work ends just as the next interrupt comes, the handler interrupts its own end, and some bytes stay on the stack.

- **Target:** controller 1 alone, a normal pad, nothing on controller 2.
- **Best:** four such interruptions in a row, 27 bytes, equal on `ratnes` and our core (`evidence/one-player/`). It takes at least 56, so 8 or more in a row, since each leaves 3 to 7 bytes (READ, and TESTED by forced interrupts).
- **No rule found that forbids more.** Each further one leaves about a sixth of the states, and less later. A search that finds no more proves nothing. A bound was left there, by the owner's decision.

Details: `docs/nesting.md`.

## 3. Two players

`evidence/skip/`: two inputs from power-on into play in level 2, the door never destroyed. With two players and many soldiers the interruptions go on 15 times and more. At 105 bytes the stack meets two counters of the game, which then stand where a return address should. Each input works on 6 of 144 variants of power-on that we tried.
Nobody has tried it on a console. That page was never reviewed: the reviewer refused the request.

## 4. The recording

- **Rebuilt:** an input that gives the same picture as the recording in all 3,071 frames from the title of the last game to the glitch. Without the glitch: the game goes on.
- **All others:** every choice of buttons in every frame, any random number, and every start that the recording allows, as long as the picture fits. 64 ways are left in the last frame before the glitch, `$3B` is 0 in each, and none is left two frames later.
- **One byte:** with `$3B`=1 in that one frame the next 327 pictures fit too; with any other value but 0 the 306 that were compared. No other change of a single byte of RAM, with the same buttons, gets past the second picture.
- **It rests on** the model of the console, on the recording being uncut there, on his cartridge holding the same program, and on two things of the search: which hidden states can matter, READ in the code, and the comparison of pictures, which was tried at three strictnesses.
- **One case is excluded by other means than the pictures:** a frame of the game without any logic at the glitch. The time that the work took, a counter that shows in the sprites, and the sound rule it out.

Details: `docs/video-replay.md`, `docs/video-trace.md`.

## 5. What else came out of it

- `crates/`: a NES core for Contra, equal to `ratnes` in every byte of RAM on all inputs compared, with searches for inputs.
- The proved checker of maps, and the search that finds them: `patches/`.
- Eight errors in ratnes's fast replay tool `ckrun`, mended there: `evidence/ckrun-bugs/`.

## Not done

- A bound for one player's interruptions.
- Trying any of it on a real console.
- `without.py`, `risky.py`'s lists and the table of types seen weren't run again with today's table of facts; they are marked in `proof/README.md`. Nothing rests on them.
- The build steps in `DETAILS.md` weren't tried from an empty folder.
