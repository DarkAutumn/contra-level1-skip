# The boss wall of level 1 can be skipped with buttons alone

**Not reviewed by fable:** the request was refused by a usage-policy filter on 2026-12-25. The user let it in without. Checked by the main agent and by `NestingMeasure`, who found both inputs.

Two inputs take the unchanged US ROM from power-on past level 1 and into play in level 2. The boss wall's door is never destroyed; it is never even created.

| | `skip-2.pads` | `skip-1.pads`, the first one found |
|---|---|---|
| Opposite directions pressed together | **never** | player 1 in 432 frames, player 2 in 12 |
| Frames | 4,645; no button after 3444 | 4,601 |
| "Boss defeated" set in frame | 3444 | 3400 |
| Play in level 2 from frame | 4365 | 4319 |
| SHA-256 of the input | `8a7ac159…` | `1ec76653…` |
| SHA-1 of the RAM of all frames on `ratnes` | `63e67bca97ef43a686efb4db7b44c947997b2746` | `e196d046aa13d0bc85924fa0f0ef24956ec4878e` |

- **ROM:** `nes-contra-us/baserom.nes`, SHA-256 `26541a55…`. **Console:** RAM all zero, no RESET, phase 0/0 (`--power-on-dot-offset 0 --power-on-get-first 0`). Two players.
- **Input files:** line n holds the buttons of controller 1 and 2 in frame n, in hexadecimal.
- **TESTED on `ratnes`,** proof-checked build `752975ab…`, and **on Mesen 2.1.1,** started in the same phase and otherwise stock: the same changes of all six level and boss flags in the same frames.
  With `skip-1`, Mesen's RAM differs only in stale stack bytes, `$01E4-$01F4`, by its other rule for an NMI in a taken branch.
- **TESTED on our core:** equal to `ratnes` in every byte.

`skip-2-quiet.pads` (SHA-256 `9e670432…`, RAM on `ratnes` `fbb8235d8baf69658af7413fd97669c1e15d5acb`) is `skip-2` without 3,375 of its 9,032 presses, those after which the machine is soon the same
again. The flags change in the same frames, on `ratnes` and Mesen.

Check them: `evidence/skip/check.py evidence/skip/skip-2.pads`

## What happens

1. **The frame handler can interrupt itself.** The NMI handler clears its own "busy" flag `$1B` and then needs some 23 cycles to restore the registers and return (`bank7.asm:338-349`). If the
   next NMI comes in that window, a whole new frame of game logic starts on top of the old one, and 3 to 7 bytes stay on the stack.
2. **Buttons can make it happen again and again.** In a scene with seven soldiers and two players, a frame's work is close to the time between two NMIs. Which buttons are down shifts the work by a few
   cycles to some hundred, enough to hit the window in frame after frame.
3. **At 105 bytes the stack reaches `$0195`/`$0196`,** where `exe_soldier_generation` keeps two counters: the current screen (3) and 0 (`2:B52A`, `2:B52F`). They overwrite a return address.
4. The last handler therefore returns to `$0003`, and RAM runs as code: two zeros (`BRK`, which comes straight back), one instruction at `$0007`, then an `RTS` at `$000A`. It pulls `B5 A5`, two
   leftover copies of the flags register. That is address `$A5B6`, in bank 1 the middle of data.
5. There the bytes `D6 38` run: `DEC $38,X` with X=3. **That is `DEC $3B`: 00 to FF.** `$3B` is the flag "boss defeated".
6. The rest of the data does no harm. The code gets back into the handler's exit, all nested handlers return, and the game goes on. It finds `$3B` set, plays the end of the level, and adds 1 to the level.

**Where the two differ:** in `skip-1` the instruction at `$0007` is `ORA abs,Y`, an official one. In `skip-2` it is `0F 20 B3`, the unofficial `SLO $B320`, and an NMI comes right after the `RTS`: a whole
frame runs first, and its handler then returns to `$A5B6`. Both run five more unofficial instructions after the deciding store (`SAX`, `NOP #`, `ISC`). `ratnes` and Mesen agree about all of them.

## Limits

- **Power-on RAM doesn't matter much:** with the 96 bytes that the game doesn't clear (`$01C0-$01FF`, `$07E0-$07FF`) at `FF`, `AA`, `55` or `01`, both inputs still reach level 2; so does `skip-2` with 12
  random fillings (our core).
- **Power-on timing does:** of 144 consoles that differ in the CPU's and PPU's phase, the first tick of the sample timer and CPU variants, each input works on 6. Of all 1,712 first ticks in phase 0/0,
  `skip-1` works on 8. With another start the input just plays on in level 1. Which first tick a real console has isn't settled, so a real console may need an input of its own.
- **The search can't be repeated exactly:** both were found by versions of `contra nesting beam` whose result depended on how the threads ran, and `skip-1` by code that was never committed as it was. The inputs
  themselves replay the same every time. Details in `docs/nesting.md`.
- It is precise to the cycle and was found by a search with saved states. Nothing here says that a person could do it, or how likely it is by accident.
- Nobody has tried it on a real console.
