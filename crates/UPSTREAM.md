# Where `contra-core` comes from

`core` is TetaNES's `tetanes-core` (Luke Petherbridge, MIT OR Apache-2.0, <https://github.com/lukexor/tetanes>), by way of `zcore`, which the owner of this
repository cut down from it for *The Legend of Zelda*. The licence files in `core/` are TetaNES's, and our changes are under the same terms.

| Copied | From |
|---|---|
| `core/src`, `core/test_roms`, `core/LICENSE-*` | `crates/zcore` of the owner's `triforce` at `0617ea87` (last changed in `4c918e02`), without `sound.rs`, `tracks.rs`, `README.md`, `UPSTREAM.md`, `benches/` and `tests/`. Its own `UPSTREAM.md` lists what it took from TetaNES `a0a6b17f` and changed |
| the UNROM board, now in `core/src/board.rs` | the owner's fork of TetaNES at `98542624`, `tetanes-core/src/mapper/m002_uxrom.rs` |
| `core/test_roms/cpu/instr_timing_*`, `instr_misc_*` | blargg's packages in <https://github.com/christopherpow/nes-test-roms> at `95d8f621`, `instr_timing/rom_singles` and `instr_misc/rom_singles`: the NROM programs one by one, in place of the two on MMC1 that `zcore` has. Hashes below |
| `core/test_roms/accuracycoin` | <https://github.com/100thCoin/AccuracyCoin> at `df7b38b3`, MIT, with its licence. `tests.tsv` is made from its source |
| `core/test_roms/fetched` | Fiskbit's programs from forums.nesdev.org |

### The test ROMs aren't here

No `.nes` file is in this repository. `core/fetch-test-roms.sh` gets the test programs from where others publish them, by the list `core/test_roms/sources.tsv`,
and compares each with its SHA-256. Only AccuracyCoin (MIT) and `dpcmletterbox` come with a licence. The others carry none, most of them Shay Green's (blargg's),
and `tv` even asks not to be handed on. Their authors' notes are fetched too.

## Stages

The plan is in [docs/core-plan.md](../docs/core-plan.md). A stage counts only with its check passed.

| Stage | Change | Check |
|---|---|---|
| S0 | Verbatim import, commit ca9ceab | `diff -rq` with `zcore`: nothing but the files left out |
| S1 | The UNROM board with bus conflicts. No sound, tracks, MMC1, state file | `zcore`'s 122 test ROMs but the two on MMC1, with its power-on and its unchanged picture hashes; the six single programs pass |
| S2a | One clock: everything counts CPU cycles (64 bits) or dots from power-on, where there were master clocks and counters that started over. DMA as one unit (`dma.rs`), the sample channel on absolute cycles | the same hashes, with `zcore`'s power-on. S1 and S2a were checked as they were written and have no commits of their own, so those runs can't be repeated |
| S2b | The rules of the plan's section 4, `PowerOn`, the frame's end and its RAM, a jam as an error. State without page tables. Digests of the machine by parts. One harness for all test ROMs, in six phases, by their own verdicts | test ROMs in six phases. RAM equal to `bin/ckrun`'s in every one of 96,000 frames of Contra, in all phases (a script that `scripts/compare.py` has replaced). `scripts/compare.py ckrun clocked 300`: 1,796 of 1,800 runs equal then, and all since `ckrun` is mended. The other four were `ckrun`'s stale plan (plan, section 4): an instrumented copy shows it in the frame before the first difference, and the mended copy equals the core throughout. `core/tests/contra.rs` pins the hashes of `ckrun`'s traces of `none.pads` and `random.pads`, and a digest of our whole machine over all their frames |
| S3 | The state as a file. Left out of the state: constants, the operand at work, the sprite range cache, the buttons | the digests of S2 are unchanged but for the flag of a jammed CPU, which they have now (`core/tests/contra.rs`; without that flag they are those of the commit before); `state_file.rs` tests that a file or a copy goes on as the original does, that any changed bit is refused, that a made-up state is refused or runs, and pins the layout |
| S4 | `Probe`: `Fast` watches nothing, `Hunt` has the hooks, the plain way and the switches. The idle skip | the digests as for S3. `equivalence.rs`: 48 synthetic programs, each 120 frames, and all test ROMs, each 100, are the same on the fast paths and the plain way in the whole state, the RAM of the frame and the frame's last cycle, for the programs also in what the hooks report; the skip against stepping from 4,000 random states, with a count of the skips that end at each kind of deadline. `hunt.rs`: every hook against a program whose doings are known. With all calls of the probe taken out by hand, a run of 4,000 frames of Contra executes 3,319.4 million instructions, and as many (within 0.001%) with them |
| S5 | The program `contra`, the corpus, Mesen as a third witness. In the core: rule R14, the switch `Hunt::mesen_branches`, and reads on the way to another address no longer count as "nothing answers" | section "Against other emulators". `cli/tests/cli.rs` runs every command, and the whole corpus against the hashes of buttons, RAM and coverage in `corpus/seeds.tsv`. `scripts/compare.py ratnes corpus` holds `ratnes`'s own RAM against the same hashes |

## What S2 changed against `zcore`, and how it is known

| Rule | Change | Known from |
|---|---|---|
| R1 | Start values: PPU lead, get or put first, the sample timer's first tick | `ratnes` and its sources. The timer's is a choice (three emulators, three values). All are parameters. **The first tick decides Contra's RAM:** the first 3,000 frames of input 1 end with another RAM for each of 61 ticks tried, and all have parted by frame 142 |
| R2 | The pre-render line leaves out a dot in even frames, not in odd ones, counted from power-on | `ckrun`; `vbl_nmi_even_odd_*` pass either way |
| R3 | A taken branch in its page doesn't look for an NMI before its third cycle, also not while DMA holds that | NESdev ([interrupts](https://www.nesdev.org/wiki/CPU_interrupts), [DMA](https://www.nesdev.org/wiki/DMA#Behavior)), blargg's readme to `cpu_interrupts_v2`, and a netlist run by `ratnes`'s author. The half about DMA rests on reading two of NESdev's sentences together. No test ROM here notices either. **Mesen has it otherwise** for an NMI (`Hunt::mesen_branches`), and Contra gets there: `Rare::HeldInterrupt` |
| R4, R5 | A sample DMA that is given up takes one cycle | two programs and a readme with results from consoles (`fetched`), AccuracyCoin |
| R6 | A byte that comes as the output cycle ends is used at once, and a late chip starts the next DMA right after. On an early chip the buffer then counts as full | the same; the readme has a first Famicom, whose chip has no such DMA; [Alyosha's console](https://forums.nesdev.org/viewtopic.php?p=275499#p275499) from before 1990 for the full buffer. `PowerOn::late_chip` |
| R7 | A byte that is wanted while the channel is being switched on waits for that | AccuracyCoin ("Delta Modulation Channel" L to N, from a console) if the write is in a put cycle. **If it is in a get cycle, no console:** MesenCE, a run of Visual NES, `ckrun`, `ratnes`. No ROM here fails if that half is left out |
| R8 | A write to `$4010` in the timer's reload cycle counts at once | AccuracyCoin's "DMC Reload Timing", whose key is from a console |
| R9 | While the CPU is held at `$4000-$401F`, DMA's address selects its registers too | NESdev, AccuracyCoin |
| R10 | Pads are read as they were when the strobe fell, the strobe moves as a get cycle ends, and reads in a row count as one (NES-001; a first Famicom counts each) | NESdev, AccuracyCoin |
| R11 | Nothing answers at `$4020-$7FFF`; `$4016`, `$4017` leave bits 5 to 7, `$4015` bit 5 | AccuracyCoin |
| R12 | An opcode that stops the CPU is an error | |
| R13 | `$4015` = 0 stops nothing if the sample has fetched its last byte already. Until 2026-12-25 `ckrun` gave up a DMA then, or made one, that nothing asked for | [Fiskbit](https://forums.nesdev.org/viewtopic.php?p=298421#p298421): "The sample is considered done when the last byte is fetched into the sample buffer". NESdev's [DMA page](https://www.nesdev.org/wiki/DMA): a DMA is scheduled if "there are bytes left in the sample" |
| R14 | Bits 5 and 6 of `$2002` are those of the end of the CPU's read, two dots after bit 7 | that they come later: NESdev ([PPUSTATUS](https://www.nesdev.org/wiki/PPU_registers#PPUSTATUS)). **That it is two dots is not settled:** AccuracyCoin's "$2002 flag timing" takes one or two, and `ratnes` gives two in some alignments and one in the others (`ratnes/docs/compare-breaknes.md`). Contra doesn't look at them |
| also | The frame IRQ's flag falls as a get cycle begins; dummy reads of `JSR`, `RTS`, `RTI`, `PLP` and page-crossing branches; `$2007` shows palette entries through the grey mask | AccuracyCoin |

## The sample channel, rule by rule

It decides how many cycles a frame has left for the idle loop, and with that `$34`. `ckrun`, `ratnes` and this core have been written with each other in view, so their agreement proves little
where all three could be wrong. "ROM" is a program judged on a console.

| | Rule | Outside source | Contra |
|---|---|---|---|
| 1 | Periods | NESdev; AccuracyCoin, `dmc_rates` | yes |
| 2 | Address, length, wrap to `$8000` | NESdev; AccuracyCoin | yes |
| 3 | The timer and the output cycle run always | NESdev; Fiskbit p298421 | yes |
| 4 | Power-on: period 428, 8 bits left, first tick in cycle 1023 or 1024 | **no outside source.** Three emulators, three values. `PowerOn::first_dmc_tick` | yes, all samples |
| 5 | Ticks fall on get cycles, and a reload halts in the put cycle after | NESdev; AccuracyCoin | yes |
| 6 | Halt in reads only, dummy, wait for a get cycle, read: 4 or 3 cycles | NESdev; AccuracyCoin; start ROM | yes |
| 7 | First byte: 5 cycles after a write in a put cycle, 6 after one in a get cycle | NESdev; start ROM; AccuracyCoin, which also has the slower kind (`PowerOn::slow_load`) | yes |
| 8 | It gets a DMA of its own only if the buffer is empty then | NESdev; AccuracyCoin | yes |
| 9 | R7, write in a put cycle | AccuracyCoin | yes |
| | R7, write in a get cycle | **no outside source** but other emulators | yes |
| 10 | Switching on what is on does nothing | NESdev; AccuracyCoin | no |
| 11 | R4: switching off, then 1 cycle lost, or none | NESdev; stop ROM; AccuracyCoin | yes |
| 12 | Switched off in the tick's cycle: the whole DMA | the same ROMs | yes |
| 13 | That byte is dropped | **no outside source, and NESdev leans against it** (`PowerOn::keeps_late_byte`) | yes, rarely |
| 14 | R13 | NESdev; Fiskbit p298421 | yes |
| 15 | R5: a sample of one byte, 1 cycle lost | NESdev; stop ROM; AccuracyCoin | no |
| 16 | R6 on a late chip | NESdev; start ROM; AccuracyCoin; two chips of 1991 (p283380) | yes, 1 start in 216 |
| 17 | R6 on an early chip: no second DMA | start ROM's readme; two chips of 1987 and 1989 (p283380) | yes |
| | The buffer counts as full after it | one console (p275499), confirmed by two movies | yes |
| 18 | The second byte of a one-byte sample is dropped | known to be wrong, see below | no |
| 19 | R8 | AccuracyCoin | the first `$4010` write only |
| 20 | The sample's IRQ | NESdev; `dmc_status_irq` | no |
| 21 | Sprite DMA, and a sample's fetch in it or at its end | NESdev; `sprdma_and_dmc_dma`; AccuracyCoin; start ROM | yes |
| 22 | What DMA does to registers while the CPU stands at them | NESdev; AccuracyCoin; start ROM | yes, at the pads |
| 23 | NMI is looked for in a held cycle as in any other | **no outside source for sample DMA.** `int_irq_and_dma` has IRQ and sprite DMA; R3 rests on two sentences | yes |

## Against other emulators

`scripts/compare.py`, all 2,048 bytes of RAM in every frame. The inputs are the two in `traces/` and the 56 of `corpus/seeds.tsv`: 554,582 frames. 46 of the 56
are in the default phase, and two in each of the other five. Twelve were found by `contra search` (`corpus/search.sh`): two finish level 1 and play on in level 2, three take
the wall apart in other orders, six are heavy scenes, in some of which an NMI starts a logic frame on top of another, and one is short.

| | Console | Equal | Different |
|---|---|---|---|
| `ratnes` | as the input says, late chip | 58 of 58 | |
| Mesen 2.1.1 | the same with an early chip, which is what Mesen has; the two of `traces/` also with Mesen's own start | 60 of 60 with `--mesen-branches`, 51 without | 9 without, each by an NMI that was too late for a taken branch (R3); six of these are among the twelve found by search |
| `bin/ckrun`, from `ratnes`'s branch `bugs` | as `ratnes` | 58 of 58; `ckrun clocked 300` 1,800 of 1,800 | |

Added later: `demos`, 7,700 frames in which nobody presses anything, so the title and the demos of levels 1, 2 and 3. Equal on `ratnes` and `bin/ckrun`; not run on Mesen.

This core found eight errors in the `ckrun` of `a9a27f9` (`evidence/ckrun-bugs/`), of which one reached Contra (R13). They are mended.

**What each is worth.** `ratnes` and `ckrun` have one author, and this core was written with both in view. Mesen was not, so it speaks for everything that it shares with this core: the start sequence,
the PPU's timing towards the CPU, sprite DMA, the sample channel on an early chip, and the pads. It can't speak for a late chip, nor for a byte that comes too late, which it drops as well.
No console has run any of these inputs. The twelve found by search were run on Mesen and `ckrun` by themselves, and the last two of them on `ratnes` too, on an unchanged core.

Mesen begins at line 0, dot 25, CPU cycle 7, with 419 cycles to the sample timer's tick. In the words of this core: `--dot-offset 1 --get-first 1 --first-tick 427 --early-chip`. That, and the numbers for the six phases in
`scripts/mesen.lua`, were found by comparing instructions and not from Mesen's source. `ratnes/docs/compare-sweep.md` has found the same.

What happened in the first 44 inputs, on a late and on an early chip: `PadHeld` 11,160 and 10,487 times, `Nested` 428 and 336, `ReadAudio` 245 and 235 (a sample's DMA at an address
that ends like `$4015`'s while the CPU is held at the pads), `SecondDma` 179 and none, `AbortedDma` 76 and 72, `LateByte` 21 and 15, `HeldInterrupt` 9 and 3. `LostVblank`, `LostNmi`, `OneByteSample`,
`ReadSprites` and `ReadVideo` never.

## What is known to be wrong

AccuracyCoin passes 130 of its 147 tests, in every phase and on late and early chips, each with the very code that an NES-001 with a PPU of revision G gives.
`ACCURACYCOIN_FAILS` in `core/src/test_roms.rs` has the other 17, with the way in which each could reach the CPU: 14 concern sprites, background fetches and
`$2004`/`$2007`, two `$4015`, and one wants CHR ROM. blargg's `dma_2007_read` family has one
more under `known_failures`: two reads of `$2007` in a row.

**`$2004`, `$2006` and `$2007` while the picture is drawn.** 110 of our 600 synthetic programs differ from `ratnes` by that, and in nothing else (`scripts/compare.py ratnes programs 0-599`). 484 are equal, and 6 are in
the next paragraph. The 110 are
4, 6, 10, 14, 15, 19, 22, 26, 30, 37, 41, 47, 59, 65, 66, 67, 68, 70, 71, 76, 82, 83, 98, 99, 103, 112, 116, 122, 123, 126, 127, 140, 142, 145, 150, 153, 155, 161, 167,
183, 190, 196, 200, 203, 212, 215, 220, 240, 257, 261, 263, 274, 275, 281, 301, 306, 310, 316, 321, 326, 338, 345, 349, 359, 360, 373, 374, 376, 377, 382, 393, 395, 397,
400, 404, 412, 427, 434, 442, 447, 457, 462, 467, 471, 478, 481, 482, 483, 486, 496, 497, 501, 511, 512, 514, 527, 532, 544, 553, 562, 566, 573, 575, 577, 579, 583, 591,
592, 598, 599.

**A difference whose side is undecided: `$2004` and `$2007` at the end of VBlank.** If a load's last cycle begins in line 260 and ends at dot 0, 1 or 2 of line 261, the pre-render line, with the picture on:

- `$2004` gives the byte of sprite memory here, as in VBlank, and `$FF` in `ratnes`, as while sprites are looked for.
- `$2007` moves the address by 1 or 32 here, as in VBlank, and in `ratnes` as it does while the picture is drawn.

Six more of the 600 programs have such a load (108, 109, 170, 253, 267, 422). They use the registers while the picture is drawn as well, and differ in nothing else. Nobody here has a source that says who is right. Contra has no such reads, and `Rare::ReadSprites` and `Rare::ReadVideo` count them.

`$2002` leaves its bits 5 and 6 in the PPU's latch as they were for bit 7, not two dots later.

**A sample of one byte** (`Rare::OneByteSample`). On a late chip its DMA can be followed by a second one for the same byte. On consoles that byte is
[played too](https://forums.nesdev.org/viewtopic.php?p=298421#p298421), so it fills the buffer. Here, as in `ckrun` and `ratnes`, it is dropped, and a
channel that is switched on again right after asks for its byte too early. Contra's samples have 81 and 593 bytes.

**Not known: a byte that comes too late.** If `$4015` switches the channel off in the cycle in which the output cycle ends or in the next, the DMA goes on (R4). Whether its byte
then reaches the buffer nobody has shown. MesenCE, TetaNES, `ckrun` and `ratnes` drop it, and so does this core unless `PowerOn::keeps_late_byte` is set. NESdev's DMA page and
[Fiskbit](https://forums.nesdev.org/viewtopic.php?p=298421#p298421) lean towards "kept": the second byte of a one-byte sample "goes into the sample buffer and is played", and a byte that makes it into the buffer always is.
All test ROMs here pass either way. Contra gets there in 2 of 432 starts of a sample while another plays. If the byte is kept, the new sample's first DMA comes up to 432 cycles later and
costs 4 cycles in place of 3. `Rare::LateByte` counts it. **It is not rare enough to pass over:** 16 of the corpus's 44 inputs get there, and in all 16
the RAM is another one from then on if the byte is kept.

**The failures above can't change RAM as long as Contra runs as it was written.** It uses bit 7 of `$2002` alone, never reads `$2004`, `$2007` or `$4015`, and lets no IRQ in.
**In a game that has crashed all these ways are open.** So `Hunt` reports reads of those registers (`Rare::ReadSprites`, `ReadVideo`, `ReadAudio`), and can force bits 0 to 6 of
`$2002` to 0 (`vblank_only`): a finding that changes with that rests on parts of the PPU that nobody has verified.
