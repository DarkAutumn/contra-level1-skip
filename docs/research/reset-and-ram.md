Reviewed by fable on 2026-12-25 (`claude-fable-5-2:medium`: "accurate after corrections"; the corrections are in, section 8). Read at: this repository `e0ef999` and the later
working copy of `NOTES.md` and `docs/plan.md`; nes-contra-us `687d651c`, `baserom.nes` SHA-256 `26541a55…`; ratnes `a9a27f96`, its proof-checked `bazel-bin/ratnes` SHA-256
`752975ab…`; MesenCE `142884b5`. The two surveys cited are `survey-risky-code.md` and `survey-proof-machinery.md`, beside this file.

# RAM at power-on and the RESET button (for pass 2)

**Summary**
1. **2a, any RAM at power-on: small.** Of the 96 bytes that Contra doesn't clear, 22 are read before they are written (table 1.2). They reach level 1 only through time and the random
   number `$34`. No flag, pointer or bank depends on them.
2. **2b, RESET on a front loader (NES-001): the same problem.** RESET turns NMIs off, so the boot code runs undisturbed and leads to one family of states (1.3). TESTED
   at 6 moments: no frame of the old game runs.
3. **2c, RESET on a console whose PPU keeps running (NES-101): a new way to attack.** NMIs stay on while the boot code waits for two VBlanks, and `S` isn't set until
   after that. Each RESET lowers `S` by 3, or by up to 12 at the best moment, and the old game plays on for 1 to 4 frames, or as long as RESETs keep coming.
   TESTED on `ratnes`: after 32 RESETs in plain play the CPU runs code in zero page and jams. **That is a crash, not a witness.**
4. **Harm begins at 96 bytes** (TESTED, one state): then `exe_soldier_generation` stores into a return address. RESETs after which game logic still runs lower `S` by at most 12
   each, so 36 for three. They don't suffice alone, but they shorten a nested chain.
5. A RESET in the middle of a two-byte pointer isn't a way by itself: `$1B` isn't 0 then, so game logic never runs again before RAM is cleared. The sound code can.
6. The claim has to say "destroyed since the last RESET", not "destroyed before" (section 5).
7. For the user: does 2c count, and with which limit on RESETs? Facts are in 3.4. How the button of the NES-101 is wired was **not** found in a source.
8. The branch `tick-gap` already has the definitions for 2a, uncommitted and not yet through `make check`. For 2b, section 5.2 lists what is missing.

Labels: FACT = read at the place given; TESTED = run here; INFERENCE = my conclusion. `b7:N` = `nes-contra-us/src/bank7.asm:N`. Addresses from `contra.dbg` or the ROM.

---

# 1. Contra's start

## 1.1 Step by step

Bytes at `$C001`: `D8 78 | AD 02 20 10 FB | AD 02 20 10 FB | A9 00 85 18 | 20 17 C1 | A2 FF 9A | …`. Vectors: NMI `$C060`, RESET `$C001`, IRQ `$C0B5` (a bare `rti`).
Cycles are of one run (`contra instructions traces/none.pads --frames 0-2`, default console).

| Place | Cycle | What | Reads something unknown? |
|---|---|---|---|
| `$C001` | 7 | `cld`, `sei` | |
| `$C003-$C007` | 11 | wait for bit 7 of `$2002` | the VBlank flag, which is random at power-on. If it is set, this loop ends at once |
| `$C008-$C00C` | 27,401 | wait for it again | the first read has cleared the flag, so this waits for the next VBlank |
| `$C00D-$C010` | 57,178 | `$18`=0 | |
| `$C011` | 57,183 | `jsr clear_ppu` (`$C117`): 0 to `$2006` twice, **then `$2000`**, `$2001` | pushes 2 bytes at the **old `S`** |
| `$C014-$C016` | 57,213 | `ldx #$FF`, `txs` | from here on `S` is known |
| `$C017-$C028` | | clear `$0000-$01BF`, then `$0200-$07DF` (b7:241-248, 442) | |
| `$C029-$C035` | 82,719 at the `cmp` | compare `$07F0-$07FF` with `$F0-$FF`, up to the first that differs | **the marker**, 1 to 16 bytes |
| `$C036-$C048` | 82,726 | if one differs: write the marker, then high score `$07E0/1` = `$00C8` | |
| `$C049-$C04D` | 82,931 | `$0700`=0 | |
| `$C04E` | | `init_APU` (b7:385): `$4015`=`$0F` (samples off), `$4017`=`$C0` (no frame IRQ) | |
| `$C051` | 82,961 | `init_APU_channels` (b7:527) | reads `$8000`, so the first bank, writes it to `$07ED`, maps bank 1, then maps the first bank again |
| `$C054` | 83,400 | `configure_PPU` (b7:401): `$20`=5, `$FF`=`$B0`, `$2000`=`$B0`: **NMIs on** | |
| `$C057` | 83,431 | `forever_loop` | A, carry |

- The first byte of each bank is its number (checked in the ROM, banks 0 to 7), and the byte written to `$FFD0,y` is the byte that is there. So a bus conflict changes nothing.
- Contra's code never reads `$4015`, `$2004` or `$2007`, and uses only bit 7 of `$2002` (`crates/UPSTREAM.md:153`). A sample DMA can read `$4015` in rare alignments (`ReadAudio`,
  `UPSTREAM.md:115`), which changes no RAM. So what the APU, OAM, palette, video RAM and CHR RAM hold can't reach RAM, except through the time that sample DMA takes.
- The carry at `$C057` is always 1: `init_pulse_and_noise_channels` leaves its loop with `cpx #$06`, X=6 (`bank1.asm:1441-1442`), and nothing after that changes it. So the
  marker does **not** leak through the carry of the compare at `$C02C`.
- V isn't set anywhere in the boot code, so after RESET it is left over. No code tests it (no `bvc`, `bvs`, `clv` in the source).

## 1.2 The 96 bytes

"First" is over all paths. The searches were for names and for bases that can reach the range; for wild indices see `survey-risky-code.md`, 2.3 and 2.4.

| Bytes | First read or first write | Reaches level 1? |
|---|---|---|
| `$01C0-$01FF` stack | **Write.** After `txs`, only pushes write here and only pulls read, and `S` starts at `$FF`. No `tsx`, no named access. Depth in 20,000 frames of `random.pads`: down to `$01DF`; in the input with 8 nested handlers `$01C1` (`contra replay … --stack`) | No, as long as `S` never passes `$FF` upwards. Only a damaged stack reads them |
| `$07E0/1` high score | **Write** at `$C041` and `$C046` if the marker isn't whole. **Read** otherwise, at b7:2490 (score screen) or b7:1325-1329 (points scored) | Yes, by time: the number of digits drawn (b7:2516-2537), and the branch at each score |
| `$07E2/3` score of player 1 | **Read** in the first demo, before any write: `level_routine_02` draws the scores once even in the demo (b7:3134, 3158), at b7:2497. Cleared at b7:1154 before a real game | Only what the demo's changed time leaves in `$34` |
| `$07E4/5` score of player 2 | The same, only with two players chosen before the demo (b7:2503). The choice, `$22`, survives into it, since the clearing starts at `$28` (b7:1198) | The same |
| `$07E6-$07EB`, `$07EE/F` | INFERENCE: never. No name, and the picture buffer's index stays below about `$66` (`survey-risky-code.md` 3.2, arithmetic). Its 3.3 leaves one way open, a buffer read in text format until `$FF` | At most by time: such a read goes to the PPU |
| `$07EC` | **Write**, by the first `load_bank_number` (b7:465) in the first NMI. Its only reader is `load_previous_bank` (b7:480), called after one | No |
| `$07ED` | **Write** at b7:489, in the boot code. Read at b7:503, always after it | No |
| `$07F0-$07FF` marker | **Read** at b7:254, then written | Yes, by time: 13 cycles later for each byte that fits, plus or minus the block at `$C036` |

**How time reaches play:** the idle loop adds `$1A` to `$34` in every turn (b7:285-288). A new game doesn't clear `$34`; only a demo does (b7:1125). Level 1's enemies read it.
Time also means where in the idle loop each NMI comes (the stack bytes `$01FB-$01FE` differ in the runs below). That shifts a frame's work by a cycle or two, which matters for the
window in which NMIs nest.

TESTED on our core, 2,400 frames of `traces/none.pads` (title and one demo), changing RAM before frame 0:

| Changed | Difference to the unchanged run, other than the bytes themselves |
|---|---|
| `$07F0`=`$F0` (one byte fits) | from frame 10 on in `$34` and stack bytes, gone after a few frames |
| `$07F0-$07F4` fit | `$34` differs from frame 9 on, in 2,384 of 2,400 frames |
| all 16 fit | `$34` differs too, in 2,381 frames. 34 bytes in all, 17 of them the marker and `$07E0`, which stays 0 |
| all fit, `$07E0/1`=`$FFFF` | against the run of the row above: 400 bytes in all, from frame 652 on, where the demo draws the score |
| `$07E2/3`=`$FFFF` | 401 bytes in all, from frame 652 on |
| `$55` in `$01C0`, `$01E0`, `$01FF`, `$07E6`, `$07EB-$07EF` | none |

The command, here for the second row (compare the two files, 2,048 bytes a frame):
```
C=crates/target/release/contra; I="traces/none.pads --frames 0-2399"
$C replay $I --trace base.ram
$C replay $I --trace m5.ram --poke 0:07F0=F0 --poke 0:07F1=F1 --poke 0:07F2=F2 --poke 0:07F3=F3 --poke 0:07F4=F4
```

**A high score of any value is possible:** RESET between the store to `$07FF` and the one to `$07E1` (16 cycles) leaves the marker whole and the high score as power-on had
it. The next boot then keeps it. INFERENCE by reading. Harmless: it is only compared and drawn, and drawing stops after 5 digits (b7:2517-2533).

## 1.3 The family F: all states at `$C057`

INFERENCE from 1.1 and 1.2; the RAM values agree with the trace of frame 2.

| | Value |
|---|---|
| Registers | PC=`$C057`, S=`$FF`, A=`$05`, X=0, Y=`$FF`, C=1, Z=0, N=0, I=1, D=0, V any |
| RAM `$0000-$01BF`, `$0200-$07DF` | 0, except `$01`=1, `$20`=5, `$F7`=`$FF`, `$FF`=`$B0` |
| `$01C0-$01FF` | any (the top 8 hold known leftovers of `jsr`) |
| `$07E0/1` | `$00C8`, or any |
| `$07E2-$07EC`, `$07EE/F` | any |
| `$07ED` | the first bank, 0 to 7 |
| `$07F0-$07FF` | `$F0-$FF` |
| Bank | the same first bank. The first NMI maps bank 1 explicitly (b7:328-329) |
| PPU | NMIs on, picture off. The VBlank flag is clear: read at 57,178, next set at about 86,955, and `$C057` comes by about 83,640 |
| APU | samples off, no IRQ, phases any |

**So 2a and 2b are the same proof** from here on: any power-on and any RESET with NMIs off lead into F or never leave the boot code.

---

# 2. RESET on real consoles

| Part | What RESET does | Source | State |
|---|---|---|---|
| CPU registers | A, X, Y and C, Z, D, V, N stay; I=1; `S` minus 3; PC from `$FFFC` | [CPU power up state](https://www.nesdev.org/wiki/CPU_power_up_state), [CPU interrupts](https://www.nesdev.org/wiki/CPU_interrupts) | settled |
| The three pushes | are reads, RAM stays | the same | settled |
| RAM | "unchanged after a reset", "unreliable state on power-up" | the first | settled |
| While `/RST` is low | the CPU stands still, its pins are open; after release it starts after 6 M2 clocks | [CPU pinout](https://www.nesdev.org/wiki/CPU_pinout) | settled |
| An NMI from before or while `/RST` is low | never runs; one after the third push does | `ratnes/docs/compare-sweep.md`, R3 | a simulation of the chip's netlist, not a console. NESdev is silent |
| A write in the very cycle in which `/RST` falls | | none found | **open.** The pins open in the middle of a cycle |
| `$4015` | 0, so all channels and the sample stop | CPU power up state | settled |
| `$4017` | "unchanged"; the counter starts again "as if" `$4017` were written (PPU power up state). On the first 2A03 (no letter) its position stays | the same | depends on the chip |
| DMC | `$4010`, `$4012`, `$4013` stay, `$4011` keeps bit 0 | the same | the "DMC LFSR", which is its timer, is "?" there |
| Sprite DMA under way | ends. `ratnes` clears it (`crates/nes/src/dma.rt:139-151`), so does Mesen | no page says it | INFERENCE. Contra sees only the time |
| OAM | undefined (it decays) | [PPU power up state](https://www.nesdev.org/wiki/PPU_power_up_state) | Contra never reads it |
| PPU, front loader | `$2000`, `$2001`, scroll, latch and read buffer cleared; writes to `$2000/1/5/6` ignored until about 29,658 cycles later; starts at the top of the picture. The VBlank flag stays | the same; [PPU pinout](https://www.nesdev.org/wiki/PPU_pinout) | settled |
| PPU, Famicom and NES-101 | **nothing.** `$2000` keeps bit 7, and the picture goes on | the same; [Family Computer](https://www.nesdev.org/wiki/Family_Computer), "Other"; [Init code](https://www.nesdev.org/wiki/Init_code) names it as the reason to turn NMIs off first | settled for the Famicom ("always tied to +5V", [lidnariq](https://web.archive.org/web/20211205005539/https://forums.nesdev.org/viewtopic.php?p=247512)). For the NES-101 the wiki states it, and one test fits: *Magic John* starts after RESET on one, "presumably because the PPU has warmed up" (BMF54123, post 247896, same thread). I found no schematic |
| Bank (74HC161) | stays: `/Clear` is tied to +5V | [74161](https://www.nesdev.org/wiki/74161) shows that as the usual wiring of such boards; [UxROM](https://www.nesdev.org/wiki/UxROM) names the chip as a latch | not traced on a Contra board. That open pins could clock a wrong value in as `/RST` falls is INFERENCE; F covers any bank |

- **The warm-up doesn't touch Contra:** `$2000`=`$B0` comes at least 53,000 cycles after RESET even if the flag was set at the start, since the second loop waits for a VBlank at
  about 27,400 and the clearing takes about 25,500. What `clear_ppu` writes may be ignored; the registers are 0 anyway.
- **At power-on the Famicom's PPU starts about a frame before the CPU** (PPU power up state, "Famicom"). For the NES-101 that is unclear: BMF54123 found that *Magic John* fails on
  it after a quick power cycle as on a front loader (post 247896), and a day later that both his top loaders, chips G and H, start it every time (post 247937). So the lead varies.
  For Contra only the phase changes, but `PowerOn::validate`
  allows a lead of 342 dots at most (`crates/core/src/bus.rs:247`).
- **Which US consoles don't reset their PPU:** the NES-101, by the sources above. The Famicom and AV Famicom are Japanese. Modified front loaders still reset both chips
  ([CIC](https://www.nesdev.org/wiki/CIC_lockout_chip), "Two-wire method"). I found nothing on the M82 shop unit and on clones.
- The front loader's button goes to the lockout chip, whose output resets both chips (CIC page, "Overview"). So no limit on RESETs is needed for 2b.

---

# 3. When the PPU keeps running (2c)

## 3.1 What happens

FACT by reading: between `$C001` and the store to `$2000` in `clear_ppu`, nothing turns NMIs off, and `S` is what RESET left. So every VBlank until then calls `nmi_start`.
What it does depends on `$1B` and `$2000` at the moment of RESET:

| RESET comes | `$1B` | NMIs | `S` | Afterwards |
|---|---|---|---|---|
| in `forever_loop` (`$C057-$C05F`) or in the wait loops | 0 | on | -3 | **whole logic frames of the old game** until the boot code gets through |
| in the handler before `clear_ppu` (`$C060-$C06C`) | 0 | on | -3 (NMI), up to -4 (registers), -3 | the same; this frame's work is lost |
| from `clear_ppu` to the store that ends the picture buffer (`$2000` gets the value of `$FF`, b7:2719) | 0 | **off** | | boot, no old frame |
| from there to `inc $1B` (`$C090`) | 0 | on | **-12** at most: 3 + 4 + `jsr` 2 + 3 | whole logic frames. The PPU part of this frame is done, its logic is lost and comes with the next NMI |
| in game logic | 1 | on, but off while screens load | -3 and all that the code had pushed | only the lag handler (`$C0B6`): sound, then bank, scroll and `$2000`. **No logic again, since nobody clears `$1B`** |
| in `play_sound` | `$81` | on | the same | the lag handler without sound |
| in the window after `$1B`=0 (`$C0AF-$C0B5`) | 0 | on | the registers not yet pulled, -3 | whole logic frames; the case of 3.3 |
| in the boot code after `$2000`=0 | | off | | boot |

**How the wait ends.** Each loop turn takes 7 cycles (`lda` 4, `bpl` 3). The handler reads `$2002` (b7:301) and so clears the flag. So a loop only ends if its own read sees the
flag before the handler runs: when the VBlank falls into the cycles before the read, the `lda` gets bit 7, then the NMI comes, and `plp` brings N back.
Two cases lose the NMI ([PPU frame timing](https://www.nesdev.org/wiki/PPU_frame_timing), "VBL Flag Timing"), so that a VBlank passes without an old frame: a read one dot before the flag
reads it clear, and a read on the same dot or one later reads it set, which also ends the loop.
INFERENCE: about every second VBlank ends a loop, and two loops have to end. So a boot takes at least two VBlanks, or one if the flag is set when the CPU starts again.
In the VBlank that ends the second loop the handler usually runs a last old frame, before `$C00F` clears `$18`.
There is **no upper bound in the code.** The place of the next VBlank in the 7 cycles depends on how long the handler ran, and so on the buttons. INFERENCE: chosen
buttons may keep the CPU in the wait loops for many frames after a single RESET.

While it waits there:
- the game is the old one, with buttons, enemies and scrolling. Only `$34` stands still between frames, since the idle loop doesn't run;
- a frame that ends in the window (`$C0AF-$C0B5`) as an NMI comes nests as usual;
- `$01C0-$01FF` and `$07E0-$07FF` hold what play left. After the clearing all this is in F.

## 3.2 What was tested

Proof-checked `ratnes`, one start: `traces/random.pads`, frame 900 (level 1, one player), 27,500 cycles into the frame, phase 0/0, `/RST` low for one cycle. The script is in
section 7; it runs in 7 seconds.

| Test | Result |
|---|---|
| One RESET in the idle loop, 16 moments one cycle apart | logic frames of the old game afterwards: 1 (2 times), 2 (6), 3 (6), 4 (2); never 0 in these 16. Then a normal boot |
| The same with the front loader's wiring, 6 moments | none. Boot |
| 1, 2, 3 RESETs before `inc $1B`, a frame apart | S=`$F3`, `$E7`, `$DB`, and the next logic frame runs |
| One RESET a frame, buttons of `random.pads` | the game plays on for 31 RESETs, at half speed: 16 logic frames (`$1A` from `$74` to `$84`). With the 32nd (S=`$9F`) that frame ends in a **jam**: the opcode at `$0014` in zero page |
| 16 or 24 RESETs, 21 cycles from one to the next, in one frame | normal boot |
| 32 of them (S=`$9F`) | the next frame **jams** at `$FFD2` |
| WHAT-IF, not reachable as such: `S` set to each value from `$B8` to `$84` in the idle loop, then one frame | harmless down to `$A0`. **Jams at `$9F-$9C` (96 to 99 bytes) and at `$96`, `$95` (105, 106).** At `$97` (104) the CPU goes into the boot code. No jam at the rest, but sound bytes change from `$97` down |

- `$2C`, `$30` and `$3B` were 4, 0 and 0 in every state of the old game that was printed. **No test got past level 1.**
- Other starts, two players, other phases and real holding times are untested.
- **A trap:** a savestate of `ratnes` keeps the reset wiring. Loading one from a top loader makes a "front loader" act like one. It happened here once.

**Why at 32.** `exe_soldier_generation` (`2:B523`, `bank2.asm:1697-1704`) runs in every frame of play. If `$0195` isn't the screen number `$64`, it stores `$64` to `$0195` (`2:B52A`) and 0
to `$0196` (`2:B52F`). These two are its own variables, just below the stack's reserve. The call chain down to it is the same in every frame, so with S=`$9F` at the NMI
its caller's return address (`jsr` at `$CF00`, b7:3210) lies exactly there: low byte at `$0195`, high byte at `$0196`. The `rts` then goes to `$64`+1 in zero page.
TESTED with the 32nd RESET, cycle by cycle: both bytes are 0 (`$64` is 0), and the first PC outside the ROM is `$0001`. The same in the test with 21 cycles.

| `S` at the NMI, bytes below `$FF` | What the two stores hit |
|---|---|
| `$A0`, 95 | the low byte alone: `$CF02` becomes `$CF00`. The CPU runs the last two bytes of the `jsr` as `sbc ($C1,x)` and is back in step. Harmless in the test, by luck |
| `$9F`, 96 | both: code from `$0001`+`$64` |
| `$9E`, 97 | the high byte alone, with `$64`: code from byte `$03` of RAM page `$64`, so zero page on the first screen, the stack page on the second, and so on |
| `$9D`, 98 | both bytes of the return address of `jsr exe_game_routine` (`$C09D`): code from `$0001`+`$64` |
| `$9C`, 99 | its high byte alone: code from byte `$A0` of RAM page `$64` |
| `$9B-$98`, 100 to 103 | the saved Y, X, A and flags of what the NMI interrupted. Harmless in the test, where that was the idle loop |
| `$97`, 104 | the low byte of the interrupted PC. From the idle loop the `rti` goes to `$C000`: the bank's number `$07` and `cld` run as `slo $D8`, then `sei` and the wait loops |
| `$96`, 105 and `$95`, 106 | the interrupted PC's high byte, at 105 the low one too: the `rti` goes to RAM |

At 73 bytes the deepest push of plain play (33 bytes) reaches `$0196`, but that only changes the soldier counters. No harm was seen there.

| To lower `S` by | idle RESETs (3 each) | RESETs before `inc $1B` (12 each) |
|---|---|---|
| 96 | 32 | 8 |

## 3.3 A RESET during a nested chain, and torn data

**A nested chain** (described, not searched). At depth 8 the lowest push was `$01C1` (`evidence/nesting/depth-8-bridge.pads` on the branch `nesting`), 30 bytes below plain play. So a level
costs about 4 bytes; it can be 3 to 7, by where in the window the NMI comes. A newer `depth-10-bridge.pads` there gets to `$01BA`.
1. The chain's newest frame ends, `$1B` becomes 0, and RESET comes in the window or, after the next VBlank, before `inc $1B`.
2. The suspended handlers are never resumed. Their bytes stay below `$01FF` and nobody reads them. **`S` stays where the chain had it, minus 3 to 12.**
3. The old game plays on in the wait loops at this depth. It doesn't unwind, as a chain otherwise does when a frame is short. INFERENCE: this is the main gain, more than the bytes:
   a chain has to hit the window again and again without a break, while after RESET the depth stays until the boot code gets through.
4. Then new nestings can add to it, or another RESET.

| RESETs | `S` lower by | Still missing to 96 | Nestings for that at 4 bytes |
|---|---|---|---|
| 0 | 0 | 96 | 24 |
| 1 | 3 to 12 | 84 at best | 21 |
| 2 | 6 to 24 | 72 | 18 |
| 3 | 9 to 36 | 60 | 15 |

INFERENCE throughout. The sum has to hit one of the harmful values, not only pass 96. How deep the rest of the frame goes doesn't matter, since the way to the two stores is fixed; so
one player or two makes no difference here.

**Torn data.** All of the game's own two-byte pointers are written with `$1B`≠0. After such a RESET no logic runs, and the clearing takes the rest. What does run is the sound code:
- It can read a torn sound pointer in `$0100-$0181`, if RESET came between its two stores. Its jumps are bounded by the code (`survey-risky-code.md`, section 4). **Open:** wrong sound
  data could index a sound array into the stack (the same, 2.4) and change a return address there.
- With `S` already low, the lag handler's returns can be overwritten as well. So `$1B`≠0 is no protection after many RESETs.
- The bank is safe: both handlers set it themselves.

**Worst case in one line:** `S` 96 bytes low, so that the soldier code sends the CPU into zero page at `$64`+1, among the game's scratch bytes. Then any code can run, `inc $30`
included. Whether buttons can choose those bytes is the question of 2c, and the same one as for nested NMIs.

## 3.4 For the user's decision: how often can RESET come?

| Question | What is known | Source |
|---|---|---|
| Wiring on the Famicom | A 0.47 µF capacitor at the CPU's `/RST`; no resistor, but a weak pull-up inside the chip, so the time "isn't just a simple RC" | lidnariq, in the archived thread above |
| How long the CPU stays in reset after release | not measured. "Very roughly 1/60th of a second", at least 11.4 ms, both for power-on. INFERENCE: the same after the button, if it empties the capacitor | the same thread |
| Wiring on the NES-101 | **No schematic found.** Its board has a 0.47 µF capacitor, C11 | [Console5](https://wiki.console5.com/wiki/Nintendo_NES-101). That C11 sits at `/RST` is INFERENCE; asked "does the toploader behave that way too?", lidnariq says "Probably?" |
| Bounce | typical switches bounce 1.6 ms on average, 6.2 ms at most (16 of 18), with pulses from under 1 to about 100 µs | [Ganssle](https://web.archive.org/web/20221130182625/http://www.ganssle.com/debouncing.htm) |
| Several RESETs from one press by bounce | INFERENCE: hardly, if the capacitor is there, since it charges far too slowly between bounces. Without it, yes | |
| How long a press holds the CPU | as long as it is pressed, plus the charging. The picture goes on, NMIs in that time are lost (R3) | CPU pinout; `ratnes/docs/nondeterminism.md:76` takes a tenth of a second as an example, 179,000 cycles |
| By hand | 16 to 17 presses a second is the famous record, 12 to 13 later in life | [Takahashi Meijin](https://en.wikipedia.org/wiki/Takahashi_Meijin) |
| By a relay on the button | Ganssle ran one at up to 30 Hz with less than 3 ms of bounce | the same |
| Straight on `/RST` | faster than any of this. No press of a button any more | |

What that means:
- **By hand, 32 in a row looks hopeless** (INFERENCE). At 16 presses a second there are about 30 ms between release and the next press, some two VBlanks. In half of the
  16 moments the boot code got through after one or two old frames, and every escape starts from the beginning.
- **By a machine at 30 to 60 presses a second it looks possible.** It is safe if less than a frame passes from release to the next press, since each loop needs a VBlank of its own,
  or the flag set at the start. INFERENCE from 3.1, untested with a realistic hold.
- The tests with 21 cycles from one RESET to the next, about 12 µs, need `/RST` driven directly.

| Limit | What 2c is then |
|---|---|
| A: 2c doesn't count | pass 2 is 2a and 2b, and the proof stays close to pass 1 |
| B: one RESET, or RESETs so far apart that the boot code always finishes between them | "One RESET" is a hunt with a chain, and gives at most 12 of the 96 bytes. Note that "always finishes" can't be guaranteed by a time, since the wait has no bound (3.1) |
| C: at least T cycles from one RESET to the next, T from 3.4 | `S` still has no lower bound. A real hunt, and no proof by "S stays above" |
| D: any time | the same, and easier to attack |

Proposal: 2a and 2b as the main result; 2c apart, first with one RESET (B), then with T = 1/30 s (C) as a hunt only. The report names the console.

---

# 4. The emulators

## 4.1 How they model it

| | `ratnes` | Our core | MesenCE |
|---|---|---|---|
| Where | `crates/nes/src/lib.rt:500-509`, `crates/cpu/src/lib.rt:545-558`; spec `NesCycle.antt:332-338` | `crates/core/src/bus.rs:172` (`Bus::reset`), `:341` | `Core/NES/NesConsole.cpp:139`, `NesCpu.cpp:88`, `NesPpu.cpp:76` |
| When | at any CPU cycle, on the edge of `Input::reset` | between two instructions; only tests call it with `Soft` (`test_roms.rs:91`, `bus.rs:872`) | only at the end of a frame, at line 240 (`ratnes/tools/compare/mesen_trace.py:58-64`) |
| Top loader | `Ppu::reset_wired`; `--console nes-101` or `--reset-wiring ignored` | **no** | the setting `DisablePpuReset` (`SettingTypes.h:663`, `NesPpu.cpp:84`) |
| Button held | `hold_reset`, `--reset-hold N` | no | no |
| Clocks after RESET | the CPU's clock and the APU's half go on; the PPU restarts at `restart_dot` | all restart, with `PowerOn`'s phase | both master clocks to 0, always the same phase |
| Pending NMI | used up | cleared, with the seven cycles after it running normally | cleared |
| Warm-up | yes, `--ppu-warmup` | **no** (nothing in `ppu.rs`) | a setting, `RestrictPpuAccessOnFirstFrame` |
| DMC | timer 1,023 or 1,024, buffer empty (`apu/src/dmc.rt:110`) | timer from `first_dmc_tick`, buffer empty (`apu/dmc.rs:269`) | timer at the slowest rate (`DeltaModulationChannel.cpp:15`) |
| Bank | stays (`Cart::reset` doesn't list UxROM) | stays | stays (`BaseMapper::Reset` is empty) |
| RAM at power-on | `RamInit`: `Fill(u8)`, `Stripes` (`nes/src/lib.rt:31`) | zero only | zeros, ones, random (`EmuSettings.cpp:583`) |
| First bank | 0 | 0 | 0 (`Mappers/Nintendo/UNROM.h`) |

**In `ratnes`'s files:** a movie line `f r <pad> <pad>` presses RESET for a frame. `e <cycle> r <pad> <pad>` presses it from that CPU cycle on, counted from power-on, up to the next event or
frame (`docs/movie-format.md:136-162`). `power-on.ram` takes `fill:XX` or `stripes`. The wiring and the holding time are not in a movie; they are options. In `ratnes pipe`:
`step_cycles 1 <pad> <pad> reset`, then `hold_reset N`.

**Any RAM in `ratnes`:** neither `RamInit` nor the movie can say it. INFERENCE: save a state at cycle 0, change the 2,048 bytes and the bank in it, and load it (format:
`docs/savestate-format.md`). Not tried.

## 4.2 What our core needs

| What | Why, and where |
|---|---|
| RAM and first bank at power-on: `Console::power_on_with(rom, power_on, ram, bank)` | `State` holds both already. Keep them out of `PowerOn`, which is small and copied everywhere |
| `Bus::reset` split into power-on and RESET | today RESET sets `cpu.cycle`, the PPU's dots and **`frame_count` to 0** (`cpu.rs:215`, `ppu.rs:1103-1135`). `Console::frame()` is that count and picks the line of the `.pads` file, so the input would start again |
| Wiring: front loader or not | with "not", the PPU isn't touched at all |
| RESET in the middle of an instruction | `S`, a half written pointer and `inc $1B` depend on the cycle. The core runs whole instructions. Either stop the instruction at a cycle, or offer only its boundaries and say so. **The second is not enough for 2c's claims, but it is for a hunt** |
| Clocks: the APU's half and the DMA's get cycle go on | `dma.rs:54` derives it from `cycle` and `first_get` |
| Hold: N cycles with only the PPU running | front loader: the PPU stands too |
| A new phase after RESET on a front loader | the PPU's clock divider restarts (`nondeterminism.md:75`), so `ppu_lead` is drawn again |
| An NMI just before or in the reset sequence | rule R3 |
| The warm-up | not needed for Contra (section 2), but for other test ROMs |
| Idle skip | may skip over the cycle of a RESET. It has to end at the next event, as it does for `--poke` |
| State file | new fields, so `VERSION` 2 (`state_file.rs:32`), and `check` takes them apart by name |

**Command line:**

| Option | Meaning |
|---|---|
| `--ram fill:XX`, `--ram stripes`, `--ram FILE` | 2,048 bytes at power-on |
| `--first-bank 0-7` | the latch at power-on |
| `--reset FRAME[.CYCLE][+HOLD]`, repeatable | as `--poke` counts |
| `--console nes-001`, `nes-101` | the names that `ratnes` has |
| `--vblank-at-start` | the flag at power-on |

**File:** `.pads` stays as it is. A witness needs its RESETs in a file, so a second one beside it: `<input>.resets`, one line `FRAME CYCLE HOLD` each, with a first line for console, RAM and
bank. From both a script makes `ratnes`'s movie and options.

## 4.3 Comparing the three

1. **Contra's 96 bytes:** 16 or so patterns of RAM and all 8 banks, our core against `ratnes` through patched states, every byte in every frame. The cases of 1.2, and random ones.
2. **RESET against `ratnes`:** synthetic programs that log `S`, P, `$2002` and the number of NMIs, and Contra itself. One RESET at each cycle of one frame, both wirings, holds 0, 1, 20,400 and
   179,000. RAM each frame, and registers through `save`.
3. **RESET against Mesen:** only at its one place, line 240, with `DisablePpuReset` off and on. The recipe is in `ratnes/tools/compare/` (`mesen_trace.py --reset-wiring`,
   `ratnes_trace.py --reset-point`, `--reset-dot-offset 1`). Its DMC timer differs after RESET, so samples can come at other times (`mesen_trace.py:49-53`).
4. Test ROMs already in the core: `ram_after_reset`, `regs_after_reset`, six `reset_*` of the APU (`test_roms.rs:196, 271`). They don't know the top loader. **No test ROM or trace from a real
   NES-101 was found,** so the three can only confirm each other there.

---

# 5. For the proof

## 5.1 The claim, with RESET

RESET cuts a run into parts. The console between two RESETs is a run from a state just after RESET. So:

> From any power-on and after any RESET, no input leads to a state past level 1 unless the door of level 1 was destroyed **since the last power-on or RESET**.

- "Destroyed before", as in the plan's section 1, would let a destruction before a RESET excuse a skip after it.
- For 2a and 2b one theorem from one family is enough: the part after a RESET is covered by it, whatever came before, a destroyed door and levels 2 to 8 included.
- For 2c it isn't: the part starts with the old RAM and with NMIs on.

## 5.2 What exists and what is missing

`survey-proof-machinery.md`, section 3, asks for RAM as a parameter and for a start after RESET. State now:

| | Where | State |
|---|---|---|
| `l_power_on_with`, `zero_ram`; `bank_power_on_with`, `BoundSafeFrom`, `AnyRam`, `IsBankPowerOnWith` | `wt/ratnes-tick-gap/crates/lift/specs/Machine.antt`, `Bank.antt` | written, **uncommitted**, `make check` still to run |
| `BootsWith`, `gauged-with`, `bound-with`, `AnyClause`, `lower-any` | the same, `proofs/BankBound.antt` | the same |
| `unrom-any-from-file`: any RAM, for the console that `Nes::power_on` makes | the same, `proofs/BankLaunch.antt` | the same. It starts with `uxrom_new`, so bank 0; `lower-any` has any bank `b` |
| "The CPU leaves RESET once in a run" | `ratnes/crates/lift/proofs/BankAwake.antt` | there. It fits: one RESET at the start of each part |

**2a needs only** the instance for any first bank beside `unrom-any-from-file`, with `Holds` for each `b`.

**2b, definitions to add** (names are proposals). `IsNromPowerOn'` (`specs/R1.antt:108`) fails after a RESET in these places, by reading `ppu_restart`, `apu_reset`, `dma_reset`:

| Definition | Content | Why the old one doesn't fit |
|---|---|---|
| `l_reset_with prg ram r ports flag` in `Machine.antt` | `regs = cpu_exec_reset_regs r …`; `nmi_enabled`, `nmi_pending`, `nmi_inhibit`, `dmc_active` false; `until_tick` 0; the RAM, ports and flag given | `l_power_on_with` fixes `power_on_raw_regs`, the ports and `vblank` |
| `bank_reset_with k img b ram r ports flag` in `Bank.antt` | the same with the chip | |
| `ResetCpu c` | `phase` = Interrupt, `int_kind` = Reset, step 0, the interrupt latches as after `cpu.clock` with the edge | `ReadyCpu` wants `seq`, `opcode`, `ptr`, `addr_*`, `data` to be 0 and `nmi_prev`, `reset_prev` false. All these are left over |
| `ResetPicture` | `picture_on` with any `v`, counters, memories and flag, and the warm-up running | `ReadyPpu` equates the PPU with a power-on PPU |
| `ResetBus` | sample silent; DMA idle, with `oam_page` and `oam_offset` left over; the clock at any phase; bytes in range | `ReadyBus` equates `dma` with `dma_power_on` and `clock` with `clock_power_on` |
| `IsBankReset k img b ram r n` | all of these, `reset_held` true or false, any count of VBlanks | `IsNromPowerOn'` wants `vblanks` 0 and `reset_held` false |

**Lemmas:**

| Lemma | Says | Uses |
|---|---|---|
| `reset-enters` | from any `Nes` with valid bytes and `reset_wired`, a cycle with the edge of `reset` gives an `IsBankReset` | `nes_cycle_post`, `ppu_reset`, `apu_reset`, `dma_reset`, `cart_reset`. The board and ROM stay |
| `starts-reset` | such a console and `bank_reset_with` start the simulation | as `BankFamily.starts`. `R1Record.boot` and `R1Initial.ready` are written for `power_on_raw_regs` and need its registers as a parameter |
| `lower-reset` | the bound from there | as `lower-any` |
| `held` | while RESET stays down nothing but time changes | `hold_reset_spec`, or `nes_cycle_post` with `reset` true: decide which one the statement means |
| `parts` | an input list with RESETs splits into legal parts, each a run from power-on or from `IsBankReset`; the goal at a frame's end lies in one of them | leaves `LegalInput` alone, as the plan wants |

**For Contra's certificate:** the first rows are the boot code with unknown RAM, registers, flag and bank, and with `nmi_enabled` false. Then no NMI is possible, and all paths go to
one row for F. So the boot part has no nesting and should be small. The clause for any `d` covers waiting in the loops for ever.

**2c** would need more: an `EvReset` step (or a start with `nmi_enabled` true, old RAM and any `S`), and an invariant for every `S`. By 3.2 the claim "the code stays in the ROM" is **false**
without a limit on RESETs, and `SafeAt` with it. So no certificate of the planned form can exist for limits C and D, whatever the outcome of a hunt.

---

# 6. Experiments, cheapest first

| # | Experiment | Answers | Cost |
|---|---|---|---|
| 1 | Review of 1.2 and 1.3 against the ROM by a second reader; `tools/writers` with the 96 bytes unknown | is F right | hours, reading |
| 2 | The 16 marker cases times 8 banks, each until play begins, on our core with `--poke` | how many different games 2a adds to one input | seconds, today's tools (the bank needs a small change) |
| 3 | The runs of 3.2 from other states: two players, depth 8 of the bridge input, all six phases, holds of 0 and 11.4 ms and 50 ms | does 96 hold everywhere, what does holding change | seconds each, `ratnes pipe` |
| 4 | One RESET in the window or before `inc $1B` at depth 8: how many old frames run, does a chain go on | 2c with limit B | seconds, then a small search |
| 5 | How long can buttons keep the CPU in the wait loops after one RESET? | is there a bound at all | minutes on our core, after 6 |
| 6 | Core: RAM, bank, RESET, wiring, hold (4.2), compared as in 4.3 | needed for all that follows | a chunk of code with review |
| 7 | The corpus and A5's states with random first RAM and bank; the alarms of D1 | 2a and 2b in the hunt | background |
| 8 | Hunt for 2c with the limit that the user sets: states with `S` just above and at the harmful values of 3.2, reached by RESETs and nesting, then the search over buttons and over what lies in zero page from `$64`+1 on | witness or not | large. Only after the decision |
| 9 | Proof: 2a's instance, then 5.2's list | 2b | after E6 of the plan |
| 10 | A real NES-101: a cartridge that logs `S`, the NMIs and the time between RESETs, or a probe at `/RST` | wiring, capacitor, how many edges a press gives | hardware; would settle 3.4 |

---

# 7. The script for 3.2

Save the block as `press.py` and run it in the root of the repository: `python3 press.py`. It needs `ratnes/bazel-bin/ratnes`, `nes-contra-us/baserom.nes`, `traces/random.pads` (SHA-256 `0a52e507…`). The states go to a temporary
folder. `/RST` is low for one cycle, so nothing is held.

```python
import subprocess, tempfile
R, ROM = 'ratnes/bazel-bin/ratnes', 'nes-contra-us/baserom.nes'
PADS = [line.split() for line in open('traces/random.pads')]
TMP = tempfile.mkdtemp()
class Console:
    def __init__(self, wiring):               # play to frame 900, then into the idle loop
        self.p = subprocess.Popen([R, 'pipe', ROM, '--reset-wiring', wiring], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.p.stdout.readline(); self.start = f'{TMP}/{wiring}'
        for one, two in PADS[:900]: self(f'step_n 1 {one} {two}')
        self('step_cycles 27500 00 00'); self(f'save {self.start}')
    def __call__(self, command):
        self.p.stdin.write(command + '\n'); self.p.stdin.flush()
        words = self.p.stdout.readline().split(); assert words[0] == 'ok', (command, words)
        return words
    def look(self):                           # S, PC, phase (3 = jammed), RAM $00-$FF
        self(f'save {TMP}/now'); state = open(f'{TMP}/now', 'rb').read(); at = 6
        while state[at:at + 4].rstrip(b'\0') != b'CPU': at += 8 + int.from_bytes(state[at + 4:at + 8], 'little')
        cpu = state[at + 8:]
        return cpu[3], cpu[5] | cpu[6] << 8, cpu[9], bytes.fromhex(self('peek 0000 256')[3])
    def show(self):
        s, pc, phase, ram = self.look()
        return f'S={s:02X} pc={pc:04X} ' + ' '.join(f'${a:02X}={ram[a]:02X}' for a in (0x18, 0x1A, 0x1B, 0x2C, 0x30, 0x3B)) + ' JAM' * (phase == 3)
    def frame(self, pads='00 00'): self(f'step_n 1 {pads}'); self(f'step_cycles 27000 {pads}')
    def press(self, pads='00 00'): self(f'step_cycles 1 {pads} reset')
for wiring in ('ignored', 'front-loader'):    # 1. one RESET, 16 or 6 moments of the idle loop
    c = Console(wiring)
    for late in range(16 if wiring == 'ignored' else 6):
        c(f'load {c.start}')
        if late: c(f'step_cycles {late} 00 00')
        first = last = c.look()[3][0x1A]; c.press()
        while True:                           # often enough to see the frame just before $18 is cleared
            c('step_cycles 500 00 00'); ram = c.look()[3]
            if ram[0x18] != 5: break
            last = ram[0x1A]
        print(1, wiring, late, 'old logic frames:', last - first & 255)
c = Console('ignored')                        # 2. one RESET a frame, with the pads of random.pads
for n in range(40):
    s, pc, phase, ram = c.look()
    if n == 31: c(f'save {TMP}/31')
    if n > 29 or phase == 3: print(2, n, 'RESETs:', c.show())
    if phase == 3 or ram[0x18] != 5: break
    c.press(' '.join(PADS[900 + n])); c.frame(' '.join(PADS[900 + n]))
for n in (1, 16, 24, 32):                     # 3. n RESETs, 21 cycles from one to the next, in one idle stretch
    c(f'load {c.start}')
    for _ in range(n): c.press(); c('step_cycles 20 00 00')
    for _ in range(5): c.frame()
    print(3, n, 'RESETs, 5 frames later:', c.show())
for n in (1, 2, 3):                           # 4. RESET just before inc $1B, in n frames in a row
    c(f'load {c.start}')
    for _ in range(n):
        c('step_n 1 00 00')
        while not 0xC104 <= int(c('ppu')[6], 16) <= 0xC116: c('step_cycles 1 00 00')
        c.press()
    c.frame(); print(4, n, 'RESETs, next frame:', c.show())
pads = ' '.join(PADS[931])                    # 5. the 32nd RESET of test 2, to the first PC in RAM
c(f'load {TMP}/31'); c.press(pads); c(f'step_n 1 {pads}')
while int(c('ppu')[6], 16) >= 0x8000: c(f'step_cycles 1 {pads}')
c(f'step_cycles 1 {pads}')                    # the rts adds 1 in its last cycle
print(5, c.show(), 'and $64, $0195, $0196:', *(c(f'peek {a}')[3] for a in ('0064', '0195', '0196')))
state = open(c.start, 'rb').read(); at = 6    # 6. what if S had this value? One frame each
while state[at:at + 4].rstrip(b'\0') != b'CPU': at += 8 + int.from_bytes(state[at + 4:at + 8], 'little')
for s in range(0xB8, 0x83, -1):
    open(f'{TMP}/s', 'wb').write(state[:at + 11] + bytes([s]) + state[at + 12:])
    c(f'load {TMP}/s'); c('step_n 1 00 00'); c('step_cycles 29000 00 00')
    if c.look()[2] == 3: print(6, f'S={s:02X} at the NMI:', c.show())
```

The lines that matter, as printed here:
```
1 ignored …: 1 (2 times), 2 (6), 3 (6), 4 (2)     1 front-loader …: 0 (6 times)
2 31 RESETs: S=A2 pc=C00C $18=05 $1A=84 $1B=00 $2C=04 $30=00 $3B=00
2 32 RESETs: S=96 pc=0015 $18=05 $1A=85 $1B=01 $2C=04 $30=00 $3B=00 JAM
3 24 RESETs, 5 frames later: S=F2 pc=C499 $18=00 $1A=01 $1B=01 $2C=00 $30=00 $3B=00
3 32 RESETs, 5 frames later: S=99 pc=FFD3 $18=05 $1A=75 $1B=01 $2C=04 $30=00 $3B=00 JAM
4 3 RESETs, next frame: S=DB pc=C00A $18=05 $1A=75 $1B=00 $2C=04 $30=00 $3B=00
5 S=96 pc=0001 $18=05 $1A=85 $1B=01 $2C=04 $30=00 $3B=00 and $64, $0195, $0196: 00 00 00
6 S=9F at the NMI: S=99 pc=FFD3 … JAM      also 9E, 9D, 9C, 96, 95 and no other
```

# 8. What the review corrected

| Draft | Now |
|---|---|
| 0 to 3 old frames after one RESET | 1 to 4. The script looked too late and missed the last one |
| harm at 73 to 94 bytes, through sound RAM | 96 bytes, through `exe_soldier_generation`'s stores. Checked cycle by cycle; the sweep over `S` was added |
| nesting measured at depth 5 | at depth 8, and all sums against 96 |
| "at most 36 bytes" for any three RESETs | only for those after which game logic still runs |
| the forced nestings of `NOTES.md` as support | dropped |
| the `$2002` race cited from the wrong page | "PPU frame timing" has both cases |
| *Magic John* on the NES-101: half of the story | both posts |
| torn sound data "never touches the flags" | open: it could reach the stack |
| `$4015` "never read"; `$07E6-$07EF` "never" | the sample DMA's reads; marked as INFERENCE |
| the bank's latch "settled" | the usual wiring, not traced on a Contra board |
| addresses of the clearing, the compare and the high score's stores; 20 cycles; the flag in F | corrected from the bytes |
| links to agents, a wrong commit, unclear names of tests | files, `e0ef999`, plain descriptions |

One addition goes beyond the review and `NOTES.md` ("below 96 bytes nothing happens"): at 95 bytes a return address is already hit, but its two wrong bytes do no harm (3.2).
