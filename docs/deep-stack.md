# What a deep chain of nested logic frames does

**Not reviewed.** The scripts and the evidence in `evidence/deep-stack/` that it names are on branch `payload`, not reviewed either.

`docs/nesting.md` says how buttons make a chain. This says what the chain does once it is deep, and how it gets past level 1. Addresses come from `contra.dbg`.
**Claims:** BY READING, TESTED (with a command below), and LOST: a number from a search tool that was dropped, so it can't be made again from this repository.

## Answer

- **105 bytes on the stack are enough.** Then a variable of the soldier generator, not of the sound code, becomes the return address `$000s` with s = the screen. The CPU runs the zero page.
- **On screen 3 this leads past level 1 by buttons alone:** `evidence/skip/skip-1.pads`, the first witness. The door was never created.
- Up to 95 bytes nothing went wrong. The least number of nestings for 105 is 15 (7 bytes each). The witness's chain takes 44 logic frames.

## 1. What the stack holds, by byte sum

A nesting leaves 3 to 7 bytes. With B bytes from all of them, the stack pointer is `$FF`-B just before the NMI that starts the next logic frame, and S = `$F8`-B in its handler.
In every logic frame `exe_soldier_generation` (`2:B523`) stores the screen at `$0195` and 0 at `$0196`, if `$0195` isn't the screen already. A push has changed it, so it does. Each soldier
that comes later adds 1 to `$0196`, so "0" can also be 1 or more.

| B | `$0195` = s, `$0196` = 0 fall on | What follows |
|---|---|---|
| 95 | `$0196`: low byte of the soldier code's return | `RTS` to `$CF01`, inside a `JSR`. Harmless |
| 96 | both bytes of that return | `$00(s+1)`, at once |
| 97 | its high byte, and the low byte of the level routine's return | `$s:03`, at once |
| 98 | both bytes of the level routine's return | `$00(s+1)`, at once |
| 99 | its high byte, and the saved Y | `$s:A0`, at once |
| 100 | Y, X | the frame ends with Y=s, X=0 |
| **101** | X, A | **the frame ends with X=s, A=0.** The witness needs this |
| 102 | A, P | A=s, and P is wrong for the `RTI` |
| 103 | P, P | flags only |
| 104 | P, low byte of its own return | `$C000`, the reset code. It waits there for VBlank |
| **105** | **its own return, low and high** | **`$000s` when it ends** |
| 106 | high byte of its own return | `$s:AF` to `$s:B5` when it ends |
| 107 to 121 | the frame below, or one further down | the row of that frame's own sum (100 to 106), when the chain unwinds as far |
| 122, 123 | the same. Now `$017A/$017B`, a sound counter, is also the return of `handle_sound_code` | `RTS` to `$80xx` in the sound code, at once |

- BY READING, `scripts/deep_stack.py table`. In forced runs from real chains on screen 3, 100 for each sum (LOST), the first wrong return went where the table says; I looked at 95 to 100, 103 to 107, 122
  and 123. Of each 100 runs, 93 to 98 ended in an opcode that stops the CPU at 97, 98, 99, 105 and 106, 58 at 96, and 0 or 1 at 95 and 100 to 104. From 107 to 123 it was 0 to 67.
- "At once" means inside the logic frame. At 105 and 106 the chain has to end with that very frame.
- **The sum isn't bound to grow.** A frame that ends early returns into the pulls of the one below, and an NMI there nests again with fewer bytes. So a chain can go on at the same depth.

## 2. What runs as code

`$00` is harmless: `BRK` goes through `$FFFE` to the `RTI` at `$C0B5` and comes back two bytes further on. So unused variables are a slide.

**After 105 bytes the zero page holds what `draw_sprites` (`1:AE9D`) left.** It goes from slot `$19` down to 0, so the last sprite is player 1's, unless he isn't drawn or the OAM buffer is full. BY READING:

| Address | Value |
|---|---|
| `$00` | his palette and priority bits, mostly 0 |
| `$01`, `$02` | his Y and X |
| `$03`, `$05` | 0 |
| `$04` | place in the OAM buffer after the last tile, a multiple of 4 |
| `$06` | low byte of the last shared picture |
| `$07` | 63 minus the number of tiles drawn |
| `$08`, `$09` | address of his picture |
| `$0A` | not touched: the low byte of the screen's enemy list, from `load_screen_enemy_data` (`2:B42D`) |
| `$0B` | flip bits: `$40` if he looks left |

- **Screen 3 is special by accident:** its list is at `$B860`, so `$0A` is `$60`, an `RTS`.
- On screen 1 the first instruction is player 1's Y with his X as operand. On screens 0, 2, 4 and 6 `$06` can be an opcode with the number of free sprites as operand. None of these has a real chain yet.
- At 97, 99 and 106 bytes the sprite, position and bullet arrays run (`$s:03`, `$s:A0`, `$s:AF` ff.; `$0800` up is the same RAM again). Nothing useful was found there.

## 3. The route of the witness: screen 3, `DEC $38,X`

`scripts/deep_stack.py chain evidence/skip/skip-1.pads 3398-3400` shows it. TESTED.

1. **Logic frame 3399 starts at 101 bytes.** The CPU's P is `$85` there (N, I, C). The NMI pushes it as `A5`, the handler's `PHP` as `B5`: now at `$0198`, `$0197`. The soldier counters fall on the saved X
   and A, so the frame ends with **X = 3**, the screen, and A = 0.
2. **The next NMI comes before the `PLP`** and leaves 4 bytes: 105. Logic frame 3400 runs, the counters fall on its return address, and the chain ends: `RTI` to `$0003`.
3. **RAM:** `$03` and `$05` are `BRK`s. `$07` = `$19`, since 38 tiles were drawn: `ORA abs,Y`, which takes player 1's picture address as its operand and only reads. `$0A` = `RTS`.
4. **The `RTS` pulls `B5 A5` from `$0197/$0198`, the two copies of P from step 1.** It goes to `$A5B6`. Bank 1 is mapped, as always at the end of a handler, so this is music data
   (`sound_3f_part_01` begins at `$A5B9`).

| Place | Instruction | Effect |
|---|---|---|
| `1:A5B6` | `SBC abs,X` | A only |
| **`1:A5B9`** | **`DEC $38,X`** | **X = 3: `$3B`, `BOSS_DEFEATED_FLAG`, from 00 to FF** |
| `1:A5BB` | `SAX $08` (unofficial) | scratch |
| `1:A5BD`, `1:A5C1` | `NOP #` (unofficial, `E2`) | none |
| `1:A5BF`, `1:A5C3` | `ISC ($93,X)` (unofficial) | adds 1 to `$0000`, scratch, twice, and changes A |
| `1:A5C5` | `INC abs,X` on ROM | a write to the mapper: bank 0 from here on |
| `0:A5C8` to `0:A5CD` | `ORA zp,X`, `ROL abs,X`, `BNE` | the middle of a tank's code (level 5). No flag changes |
| `0:A57F` to `0:A584` | `LDA abs,X`, `SBC #`, `BCC` | reads only |
| `0:A59F` | `RTS` | the next two stack bytes are the return address of the frame below: back to `7:C0B1` |

The five unofficial instructions are kinds that behave the same on every NES CPU known to me; that is general knowledge, not tested here beyond `ratnes` and Mesen agreeing.

## 4. The route at the bridge: screen 2, `ASL $2C`

**A what-if only.** `evidence/deep-stack/hit-1` to `hit-3`: real chains of 6 to 8 nestings, the rest up to 105 bytes made up (15 or 16 more). TESTED on `ratnes`: all three play level 2, and the RAM was equal to our
core's in every frame. Entry `$0002`, with `AE 00 54 00 D8 16 D8 B1 5C 40` in RAM:

1. `LDX $5400`: open bus gives X = `$54`. The opcode is player 1's X, 174 (at 175 it is the unofficial `LAX`).
2. `BRK`.
3. `ASL $D8,X`, 41 tiles drawn: `$D8`+`$54` = `$2C`, `LEVEL_ROUTINE_INDEX`, from 04 to 08.
4. `LDA ($5C),Y`, reads only.
5. `RTI`, since he looks left. If the newest nesting left 3 bytes, the next three on the stack are the frame below: a clean return.

In random play with made-up stacks, screens 0, 4 and 6 also got into level 2, by `ROL $2B,X` with X = 1 (`$06`=36, `$07`=2B, 20 tiles). Heavy scenes draw 40 or more.

## 5. Why the game recovers

- The wild code ends in an `RTS` or `RTI` with the stack pointer at a return address of the chain. All of those lie in `$C0AF-$C0B5`, the pulls at the handler's end. So every frame below unwinds as usual.
- Those frames had finished their work. A, X, Y and P are pulled again, and the idle loop needs none.
- The next logic frame maps its banks itself and starts from the variables. `$00-$17` are scratch.
- `$3B` not 0, or `$2C` = 08, is just what the door's end leaves. The game's own code does the rest: `$2C` 08, 09, `$3B` = 81 and 02, `$2C` = 05, `inc $30` at `$CF4D`, level 2.

## 6. How likely

| Route | Rate | Where from |
|---|---|---|
| Screen 3, real chains by buttons | 1.1% of the tries at 105 bytes, 56 times in one run. 0 of 6,600 at 106, 0 of 2,200 each at 97 to 99 | `NestingMeasure`'s search, its report; not checked by me |
| Bridge, stacks made up on real states | 10 of 38,466 at 105 bytes, all in one logic frame of the game. 0 of 39,524 at 106 | LOST |
| Any screen, made up on random play | 5 of about 112,000 at 105 bytes: screens 0, 4 and 6 | LOST |

Not comparable: the first is steered and starts from states that are already deep.

**Made-up stacks mislead.** They gave 0 of about 26,000 at 105 bytes on screen 3, where real chains win. They leave out what the skipped logic frames write, among it the soldier counters at 101 bytes that make X = 3. Two wrong
statements of mine came from them and from reading too fast: that 105 bytes are nearly hopeless on screen 3, and that a chain can't stay at one depth. Hence the search tool is not kept. `hit-1` to `hit-3` are the record of what it found.

## 7. Commands

```sh
scripts/deep_stack.py table                                           # section 1
scripts/deep_stack.py chain PADS 3398-3400                            # section 3, PADS = skip-1.pads
crates/target/release/contra replay PADS --watch 002C-003B            # sections 3 and 5
scripts/made_up.py evidence/deep-stack/hit-1                          # section 4, on ratnes
```

`evidence/deep-stack/seen.tsv` lists the registers and places of 2,926 real nested NMIs (screen 2 and the wall). The made-up nestings of the three hits are of these kinds.
