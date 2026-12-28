# Plan: our own Contra-only NES core

Status: reviewed and revised. Section 13 lists the findings and what became of them. `crates/UPSTREAM.md` logs the progress.

What we want: a fast, exact console in Rust that runs only Contra (US). It confirms findings without sharing code with
`ratnes` or `ckrun`, fuzzes from saved states, and tests RAM bit flips. Correct means: the same 2,048 bytes of RAM as
`ckrun` in every frame, and the reason known wherever the two differ.

Labels are those of `docs/original-plan.md`. Nothing here is PROVED. "TESTED (spike)" means a throwaway copy of zcore in
`/tmp`, changed by hand, compared with `ckrun`. That copy only served to find facts for this plan. None of it is kept.

## 1. Starting point

**Take `crates/zcore` of the owner's `triforce` at `0617ea87`** (the crate last changed in `4c918e02`, tree clean), and the UxROM
board of the tetanes fork (`bugs`, `98542624`, `tetanes-core/src/mapper/m002_uxrom.rs`) as the model for ours.

Why zcore and not the fork:

- It already has the flat `Copy` state, the lazy PPU, whole-line spans and one deadline for the APU, each with a test
  against a slow form. It also has the two open bus fixes that the fork lacks.
- What it costs us is taking out MMC1, sound, Zelda's music driver, state-file sections and replay flags.
- TESTED (spike): with the rules of section 4 it equals `ckrun` in all 6,000 frames of `none.pads`, all 20,000 of
  `random.pads`, and seven new inputs of 10,000 frames, one or two for each of the six power-on phases.

**What zcore gets wrong for us.** It is not exact enough as it stands. Unchanged but for the board, it leaves `ckrun` at
frame 3. Section 4 lists each reason. Zelda doesn't show them, because its frames don't depend on spare cycles.

## 2. Facts checked

| Fact | Where |
|---|---|
| Idle loop at `$C057` in the fixed bank, 9 bytes: `LDA $1A; ADC $34; STA $34; JMP $C057`, 12 cycles a pass, no branch | `contra.dbg` (`forever_loop`, `$C057`), `bank7.asm:284`, the ROM's bytes |
| NMI `$C060`, reset `$C001`, IRQ `$C0B5` (a bare `rti`) | the ROM's last six bytes, `contra.dbg` |
| Reset waits for two vertical blanks before its first PPU write | `bank7.asm:228-242` |
| After the reset code, `$1A` changes only inside the NMI handler (`inc` in `exe_game_routine`, cleared in `set_next_demo_level`) | `bank7.asm:690, 1124`, the only named stores |
| If `$1B` is not 0 the handler runs only sound and scroll, then returns: nested NMIs are normal | `bank7.asm:302, 355-377` |
| Bank switch: `lda prg_rom_banks,y` / `sta prg_rom_banks,y`, the only store to ROM in the source. Same value on both sides, so a conflict changes nothing in normal play | `bank7.asm:473-476` |
| No instruction names an address in `$4018-$7FFF`. Contra has no cartridge RAM and never uses `$6000-$7FFF` on purpose | search of `src/*.asm` for constants and operands |
| ... and none is read there in play: `ckrun` stops with an error at such a read, and never did in 96,000 frames. It ignores such *writes*, so we have to look for those ourselves | `clocked.c`, `rd` and `wr_io` |
| `$4015`, `$2004` and `$2007` are never read. `$4017` gets `$C0` once, so there is no frame IRQ. `sei` runs at reset, there is no `cli` | same search |
| `$2002` is read at seven places. Two test bit 7 at boot; the others drop the value | same search |
| DMC samples play in ordinary play: `$4015 = $0F`, four registers, `$4015 = $1F`; rate 15, 81 or 593 bytes | `bank1.asm:1732-1768` |
| Controllers are read twice through `$4016`/`$4017`, and in one-player mode both pads are merged | `bank7.asm:958-1048` |
| Start on pad 1 (either pad with one player) toggles pause while playing. On the game over screen (`$2C` = 06) Start takes the choice and Select moves it; `$3A` counts continues down from 3 | `bank7.asm:3184-3360, 3425` |
| `$0100-$0196` below the stack hold sound and soldier variables, so a stack below `$0197` damages data | `ram.asm` |
| Of 9,682 instructions in frame 4654 of `none.pads`, 8,319 are the idle loop | instruction trace (spike) |

## 3. Conventions

- **Power-on:** RAM, CHR RAM, CIRAM, OAM and palette all `$00`.
- **Frame:** frame *n* takes line *n* of the `.pads` file, counting from 0. Frame 0 runs from power-on to the first vertical
  blank. Both pads hold for the whole frame, A = bit 0 to Right = bit 7.
- **End of a frame:** the first boundary between instructions, after the CPU can see that vertical blank, at which either the NMI
  has been recognised (the frame stops *before* its seven cycles) or none is coming. If the NMI's edge falls into an instruction's
  last cycle, one more instruction runs and belongs to the frame. This is `ckrun`'s boundary (`run`, after `done:`). zcore runs the
  NMI's sequence inside the step, so that has to be split: a frame, and a saved state, can end with the sequence pending.
- **RAM of a frame:** as it was at the end of the CPU cycle in which the vertical blank dot ends. An instruction can write
  after that and still belong to the frame. It is no detail: in 65 to 70% of Contra's frames
  RAM changes between the two moments. So the core copies RAM at that cycle, 2 KiB once a frame in a cold path, and
  `frame_ram()` returns the copy. `ram()` is the live array, which `poke` works on.
- **Where the copy happens:** `ckrun`'s `cut` is cycle `floor(d/3)` for the vertical blank's dot `d`. In our count the PPU has run `3c - 1` dots at the
  end of cycle `c`. So the copy belongs at the end of the first cycle after which line 241 dot 1 is 0, 1 or 2 dots away, in every phase. The deadline is
  the first cycle in which that can be so, the true distance is tested there, and the deadline is set again if an odd frame's missing dot made it a cycle
  early. The spike had this wrong first, which showed as a false difference at frame 4654.

### Power-on phase

`--dot-offset 0-2` and `--get-first 0-1`, with `ckrun`'s meaning and default 0/0. **All six are offered, because they are cheap:** three
starting values and no code in the frame loop. TESTED (spike): inputs in all six phases match.

| | Value in zcore's terms | Why |
|---|---|---|
| PPU | starts at line 0, dot 4 + `dot_offset` | `ratnes` leads by 6 dots (`clock::RELEASE_LEAD`). zcore reads a register two dots later in its own count, so 4 |
| get/put | the first CPU cycle is a put, or a get with `get_first` | zcore always starts with a get |
| DMC timer | first tick in cycle 1023, counted from `get_first` | the timer's shift register starts empty: `ratnes` `DMC_RESET_TIMER`, from the chip's netlist. zcore ticks at 428 |

**Five more parameters, because their values are not settled** (`PowerOn`, defaults are the reference's):

| Parameter | Default | Why it is open |
|---|---|---|
| `--ppu-lead N`: dots by which the PPU leads, in `ratnes`'s count | 6 + `dot_offset` | the console in question is unknown. The reset's `$2002` loop takes 7 cycles, so 21 leads can differ, and the phases cover three |
| `--dmc-start N`: cycle of the timer's first tick | 1023 | three emulators, three values: `ratnes` 1023, BizHawk 1020, Mesen 428 |
| `--dmc-chip early\|late`: rule R6 | late | a chip revision (about 1990), and Contra's consoles are of 1988 and later |
| `--slow-load`: a sample's first DMA comes one APU cycle later | off | AccuracyCoin's author has met such CPUs, and calls them very rare |
| `--keep-late-byte`: a byte that comes after the channel was switched off is played | off | nobody knows, see `UPSTREAM.md` |

All of them only set the state, so a saved state carries them. `contra` prints them with every finding. `ckrun` can check only the
defaults and the six phases. Other values are checked fast against plain and nothing else.

## 4. Rules that differ from zcore

Each is a change of behaviour, so each gets a unit test of its own. Column "needed" says where the spike first left `ckrun` without
it, and how many of 360 runs of synthetic programs stayed equal (60 programs of `ratnes/tests/test_clocked.py`, 400 frames, six
phases). With all rules it is 359, and the last one is an error of `ckrun` (below).

**How good the evidence is.** R8 has one source, a netlist run by `ratnes`'s author, and MesenCE does otherwise. R3 has that and two statements of
NESdev's which together say it, but no test ROM that notices. R6 is a chip revision, not a rule. The DMC's start is a choice. AccuracyCoin and
Fiskbit's DMA programs were judged on consoles, so they get added to the tests: they cover R4-R7, R9-R11, reload timing and DMA that lands on
writes, for early and late chips. `crates/UPSTREAM.md` has the table with sources.

| # | Rule | Evidence | Needed |
|---|---|---|---|
| R1 | Start values of section 3 | `ckrun`, `ratnes` docs | frames 3, 11, 61 |
| R2 | The first picture after power-on is even, so the short pictures are the 2nd, 4th, ... zcore shortens the 1st, 3rd, ... | NESdev, PPU power up state ("odd frame: no", at the top of the picture). MesenCE agrees (`NesPpu.cpp:138, 1012, 1439`) | frame 17 |
| R3 | A taken branch within its page looks for interrupts only before its second cycle, for **NMI** as for IRQ, and also if a DMA holds its third cycle for longer. zcore has this for IRQ only, and not during a DMA | NESdev, CPU interrupts (it names no kind); netlist run in `ratnes/docs/compare-sweep.md` 0.6. MesenCE has it for IRQ only, against both | 167 of 360 |
| R4 | A stop by `$4015` in the APU cycle before a reload: the DMA halts for one cycle and is dropped, or not even that if the CPU writes | NESdev, DMA, "Bugs" | `random.pads`, frame 12359; 345 |
| R5 | The same for a one-byte sample that ends by itself | same | 332 |
| R6 | A byte that arrives as the output cycle ends is used at once and a second DMA follows | same. True for later chips only (1990 on). It is `ratnes`'s default, so ours | `random.pads`, frame 2009; 277 |
| R7 | A buffer that empties 1 to 3 cycles after `$4015` enabled the sample waits for the load DMA's slot | same; MesenCE `_transferStartDelay` | spike seed 3, frame 1494; 346 |
| R8 | A `$4010` write in the very cycle in which the timer reloads: the new period counts | netlist run in `compare-sweep.md` 0.8. MesenCE uses the old one | 195 |
| R9 | A DMA that stops a read of `$4016`/`$4017` also selects a port through the low five bits of its own address | NESdev, DMA, "Register conflicts" | `random.pads`, frame 3388; 345 |
| R10 | The pad's buttons are latched when the strobe falls. zcore reads the current buttons, which differs if a frame ends between strobe and read | NESdev, Standard controller | never seen |
| R11 | `$4020-$7FFF` is open bus. zcore reads 0 from `$4100` on | NESdev, Open bus | hunt only |
| R12 | A jam opcode stops the CPU for good. zcore panics, and lets it run on if the byte changes | NESdev, unofficial opcodes | hunt only |

**Which `$2001` write decides the dropped dot:** rendering as the PPU sees it at dot 339 of the pre-render line, with zcore's delay of a write
(checked by `vbl_nmi_even_odd_timing`). `ckrun` agrees on all synthetic programs, which write `$2001` near that dot.

Also to check: zcore's DMC timer is run lazily, and `load_buffer` doesn't bring it up to date first. I expect it to empty a new byte by
an output cycle that ended before the byte came. That is INFERENCE until the plain loop of section 7 shows it.

**DMA is rewritten as one small unit** (halt, dummy, align, get, abort, and the three countdowns after a start, a stop and a
load) that follows the NESdev page. The spike patched the rules into zcore's flags one by one. That worked, but it is hard to
review. The countdowns run only while one is non-zero, through the existing APU deadline.

### Differences to expect, where `ckrun` would be the wrong side

- `ckrun` reads bits 0-6 of `$2002` as 0 and says that this is a guess. We have sprite 0, overflow and the latch. Contra drops the
  value, but an NMI right after such a read pushes A. Then one stack byte differs until it is overwritten.
- `ckrun` models a pad conflict only for `LDA` absolute and indexed, which is all that Contra uses.
- **A stale plan, confirmed.** If an access to `$2000-$2002` is the first event after the dropped dot, `dots_to` moves the vertical blank, but
  `plan()` is not run again (`clocked.c:916`), and that frame's NMI is judged one dot late. 19 of 1,800 synthetic runs have one, 4 show it
  in RAM. None in 54 Contra runs. Evidence in `evidence/ckrun-bugs/stale-plan/`.
- **A DMA in the third cycle of a taken branch, confirmed.** `run` tests `seen + 2 + early <= cyc`, and `cyc` includes the stolen cycles. So an NMI that
  rises during them is taken at once. R3 says that the next instruction comes first. A program of ours shows it: within 6,000 frames the
  two part in every phase, and with both errors mended in none. Evidence in `evidence/ckrun-bugs/nmi-in-held-branch/`.
- **Six more,** all in the sample channel's DMA, in `evidence/ckrun-bugs/dma-six/`. One of them reaches Contra: a stop of a sample that is over (R13).

**The primary reference is `ratnes`, not `ckrun`.** That changed with chunk B, when `ckrun` and this core turned out to share the last error. Contra has to be equal to `ratnes` in every byte of every frame.
A difference from the unpatched `bin/ckrun` counts as `ckrun`'s only if an instrumented copy shows the case in the frame where the runs part, **and** the patched copy or `ratnes` equals the core over the whole run.
Mesen is the third witness, and the only one that nobody here had in view when the core was written.

**Since 2026-12-25 `bin/ckrun` is mended** (`ratnes`'s branch `bugs`), with a test there for each of these errors. So no difference from it is known, and what this section says of `ckrun`'s errors is about the one of `a9a27f9`.

### Left out on purpose

- **PPU warm-up** (register writes ignored until the first pre-render line). Contra's first PPU write comes after the second vertical
  blank, and the ROM is checked by hash. A test pins that no PPU write happens before.
- The RESET button in production (`docs/original-plan.md` section 8 excludes it). The test ROMs keep it.
- PPU corruption effects, colour emphasis on the output side, PAL. None can reach RAM in Contra.

## 5. Layout of the workspace

```
crates/Cargo.toml     workspace: members core, cli
crates/UPSTREAM.md    where the code came from, one line for each stage and its check
crates/core           package contra-core: the console. LICENSE-MIT, LICENSE-APACHE, test_roms/
crates/cli            package contra-cli, binary `contra`
crates/corpus         seeds.tsv: name, seed, style, phase, frames, SHA-1 of the buttons and of the RAM of all frames, coverage. The inputs that `contra search` found,
                      and search.sh, which finds them again. states.tsv: the library of saved states, which `contra states` makes
scripts/compare.py    compares with ratnes, Mesen and ckrun. mesen.lua is its half of Mesen
```

**Nothing of ours sits above `rattle/`.** Cargo looks for a workspace in every parent folder, and the compiler bootstrap runs inside this project. So the
workspace is in `crates/`, not at the root, and there is no `.cargo/config.toml` or `rust-toolchain.toml` at the root either. `rust-version = "1.99"` is in the
manifest, and the installed stable is 1.99.0.

Dependencies of the core: `bitflags`, `serde`, `postcard`, `sha1_smol`. `zstd` goes. All are in the local cargo cache.

## 6. State

`State` is one `Copy` value without pointers, about 13 KiB:

| Part | Bytes | |
|---|---:|---|
| Work RAM, CHR RAM, CIRAM | 12,288 | fixed arrays |
| OAM, secondary OAM, palette, sprite slots, cover map | about 700 | as in zcore |
| Registers of CPU, PPU, APU, DMA, pads | about 250 | |
| Board | 1 | the bank: `value & ROM byte & 7`, 0 at power-on |

- **The page tables go.** UNROM needs one bank number: `$8000` is `bank << 14`, `$C000` is bank 7, CHR is flat, and vertical mirroring is
  `address & $7FF`. NROM test ROMs run on the same path: zcore already mirrors small images to 128 KiB. CHR ROM is copied into CHR RAM.
  **Measured:** the only thing that any of them needs beyond Contra's board is 8 KiB of RAM at `$6000`, and only those that leave their result
  there. That RAM is outside `State`, under `#[cfg(test)]`, so that the state is the same type in unit tests and in production. (One test of
  AccuracyCoin wants CHR ROM; it is on the list of known failures.)
- **Out of the state:** constants that zcore carries as fields (cycle constants, line numbers, step table), the operand and
  addressing mode of the instruction in progress, and the sprite range cache of 1.9 KiB, which is derived.
- **Outside, not saved:** ROM (`Arc`), picture, deadlines, the frame's RAM copy, hooks. Deadlines are set anew at each frame's start.
- **Save and restore** are copies.

**State file `.state`** (already ignored by git): magic `CTRSTATE`, version `u16`, SHA-1 of the ROM without header, body length `u32`,
the `postcard` body, SHA-1 of everything before. Cycles are counted in 64 bits, so nothing wraps in a long run. Refused: wrong magic, version, ROM or checksum, a file that is not exactly as long as
its header says, bytes left after the body, and values out of range. `validate` covers every field that indexes, counts down or is
compared for equality.

## 7. Fast paths, each with a slow reference

`Bus` becomes generic over a `Probe`, a type with constant switches and empty default methods. The default type compiles to nothing.
One switch is `PLAIN`: PPU clocked dot by dot after every cycle, APU and DMC run every cycle, interrupts polled every cycle, no idle
skip. It is the same instruction code, so it is the reference for the clocking. It is part of the library (`contra ... --plain`).

| Fast path | Exact because | Test |
|---|---|---|
| Lazy PPU | it catches up before any register access and before each vertical blank edge | fast against plain, whole state every frame: test ROMs, synthetic programs, Contra |
| Line spans | same dots, decisions taken once | `spans_match_the_dot_loop` (zcore's) |
| APU/DMA deadline | nothing changes before it | as the lazy PPU |
| No polling while quiet | all inputs low, no flag up | same |
| Rendering off | no pixel is stored, everything else happens | whole state equal, on against off, every frame |
| **Idle skip** | below | below |

### The idle skip

It applies when a `JMP` has just gone to `$C057` and interrupts are quiet, with no DMA due. Loading the ROM checks the hash, and with it the nine
bytes of the loop. Let `n` be the number of whole 12-cycle passes that end before the nearest deadline (PPU edge, RAM copy, APU, DMC). Passes that
reach a deadline run as ordinary instructions.

With `f = [$1A]`, `r = [$34]`, carry `c`, one pass makes `s = f + r + c`, `r = s & 255`, `c = s >> 8`. Let `v = r + c`. Then after `k` passes:

- `v` stays as it is if `v = 0, f = 0` or `v = 256, f = 255`;
- otherwise, for `k >= 1`: `v = (v - 1 + k*f) mod 255 + 1` (with `v - 1` as -1 when `v = 0`).

The formula gives `v`, not how it splits into `r` and `c`: the true state can be `(v - 1, 1)`. V of the next `ADC` depends on `r`, and P gets pushed. So the skip
takes `v` after **`n - 2`** passes from the formula and runs the last two passes in full. The first of them splits `s` exactly, and the second goes through the real `ADC`
code, which sets A, N, V, Z and C. With `n - 1` passes by formula, V is wrong in 10,003 of 5,242,880 cases (all `(f, r, c)`, 1 to 40 passes); with `n - 2` in none. Then
it adds `12n` cycles. X, Y, S and I don't change.

- `$1A` cannot change during the skip: only the CPU writes RAM, and the loop writes only `$34`.
- Tests: all `(f, r, c)` for short runs, comparing A, P and `$34`; random registers, RAM, bank and deadlines, skip against stepping, on a synthetic image with the same
  loop (so it runs without the ROM); then whole runs, skip against no skip.

**What "equal" means in every such test:** the whole `State`, `frame_ram`, and the cycle in which the frame ended. For the hooks also the **reports themselves**: first
runs, map, lowest stack and writes have to be the same with the fast loop, without the skip and with the plain loop.

## 8. Hooks

All are parts of one `Hunt` probe. With the default probe no code is generated. That gets measured: the instruction count (`perf stat`) of the bench
before and after must agree within 0.1%. (Done: 0.001%. It took one change, since a call of a probe's empty method in a small function on the CPU's read path kept the compiler
from inlining it, which cost 2%.)

| Hook | Reports | With the idle skip |
|---|---|---|
| RAM range | frame, bank:pc, address, old, new, for each write that changes the byte. Also the pushes of an interrupt, marked as such | if the range holds `$34`, the skip is off, so every pass is listed. `ckrun` doesn't do this: its own skip hides those writes |
| First run of a place | first frame for each of the 128 Ki places | the skip **reports the loop's four places itself**. An interrupt can return into the middle of the loop, so the pass before a skip need not have run all four |
| Map | places run, by bank, and code run outside ROM | same |
| Lowest stack pointer | lowest S after a push, where and when, and whether it wrapped | the loop doesn't use the stack |
| Poke, flip | changes a byte or bit of work RAM before frame *n* runs, or at the end of cycle *c* of frame *n* | *c* joins the PPU's deadline, so the skip stops before it and reads `$1A` and `$34` afresh after it |
| Outside access | reads and writes at `$4020-$7FFF` | the loop has none |
| Doubtful registers | reads of `$2004`, `$2007` and `$4015`, which Contra never does and where the core is known to be wrong in places. A switch forces bits 0-6 of `$2002` to 0, as `ckrun` has them: a finding that changes with it rests on unverified parts of the PPU | the loop has none |
| Strange code | first unofficial or unstable opcode, first code in RAM or on the open bus. `ckrun` refuses such opcodes, so from there on a run has no reference | the loop has none |
| Rare paths | how often each happened: aborted DMA, second DMA, pad conflict, NMI held back by a branch, suppressed vertical blank, nested NMI | none in the loop |

The flip in mid-frame is what tests the hardware-fault theory: a bit that falls between two instructions of the handler.

A write belongs to the frame whose instruction made it, also if it comes after the RAM copy, as in `ckrun`. Mirrored addresses are reported as `address & $7FF`. `ckrun --watch` leaves out
all pushes, so a comparison of a stack range has to expect that. It also gives frame 0 no buttons whatever line 0 says, which Contra can't notice. A hook never changes the machine: a test runs
with every hook and with none and compares the whole state.

## 9. Command-line tool

`contra` with `--rom` (default `nes-contra-us/baserom.nes`), exit status as `ckrun`: 1 for a difference, 2 for bad use, 3 for a CPU that jammed.

- `replay PADS`: `--trace`, `--compare` (first frame that differs, with addresses and both values), `--watch`, `--reach`, `--map`, `--stack`, `--poke`,
  `--flip`, `--save FRAME FILE`, `--from FILE`, `--digests`, `--check`, `--draw`, `--plain`, `--no-skip`, `--vblank-only`, `--mesen-branches`, the options for the console
- `instructions PADS --frames A-B`: one line for each instruction (the skip is off), to find the cause of a difference
- `consoles PADS`: one input on 144 consoles, and what differs: six phases, both ways of each of the chip's three settings, and **three of the 1,712 first ticks** of the sample timer. No console is known to have any of the three, so a finding
  is run with `--ticks N` as well: on one console, with N first ticks spread evenly, or all 1,712. With `--reach`, `--poke` and `--flip`
- `corpus SEEDS DIR`: plays the inputs, writes them down, measures them and compares all with `seeds.tsv`. `programs DIR COUNT` writes our synthetic programs. `bench PADS`

**Every run that looks for something or changes something** says which console it was, and how often each `Rare` happened. Those are the places where another console may go another way.

With `--from`, a state of frame *n* goes on with line *n+1* of the same file.

**Digests** are defined over named parts (CPU, RAM, PPU registers, OAM, palette, CIRAM, CHR, APU with DMA, board with pads), not over the bytes of the state
file. So a change of layout leaves them alone, and a difference names its part.

## 10. Tests and corpus

Run by default with `cargo test` (optimised, with debug assertions and overflow checks on):

1. **Test ROMs** through the production frame loop, in **all six phases**. All that zcore keeps, but for two on MMC1: `instr_timing` and `instr_misc` are replaced by the
   six single programs of the same packages, which are NROM (`1-instr_timing`, `2-branch_timing`, `01-abs_x_wrap` to `04-dummy_reads_apu`). Added: **AccuracyCoin** (MIT, 147 tests, verdicts
   read from RAM), tracked in git with its licence. Fiskbit's `dmc_dma_start_test_v2`, `dmc_dma_explicit_stop_test` and `dmc_dma_implicit_stop_test` have no licence, so a script with pinned
   hashes fetches them into an ignored folder, and their tests fail with the script's name if they are missing. zcore's expected pictures are taken at fixed frames, and some
   too early: those of `vbl_timing` and `vbl_nmi_suppression` show no verdict yet. I will take them later, where the verdict stands, and look at each picture once.
   Three kinds are not the same in all phases:
   - `test_apu_2` tests 2 and 6 pass only with `get_first` 1. That is right: on tepples's console they passed after some
     power-ons and failed after others (`ratnes/tests/expected/suites.txt`, with the forum link). Both outcomes are pinned, by phase.
   - `overclock` and `flag_concurrency` print measurements and no verdict: pinned by phase.
   - `scanline` changes from frame to frame: pinned by phase, and compared by eye.
2. **Synthetic UNROM programs**, made by our own generator in Rust: an idle loop like Contra's, long handlers, samples at every rate, pad reads, bank switches with
   conflicts, a pad strobe across a frame's end, a register access as the first event after the dropped dot, a DMA in the last cycle of a taken branch as the NMI rises. Fast against
   plain in the default suite.
3. **Contra:** the RAM of `none.pads` and `random.pads` against pinned hashes of `ckrun`'s traces; four short goldens; render on and off; skip on and off; hooks on
   and off; state round trip, also into a machine that has run something else.
4. **State file:** every single-bit flip in a sample refused; changed bodies with a **corrected** checksum either refused or run three frames without a panic or
   hang; size and digest of the power-on state pinned.

**No ROM:** a test that needs it fails with the path it looked for. There is no switch to skip it.

5. **The corpus** is played again and has to come out as `seeds.tsv` has it: buttons, RAM of all frames, coverage. So the comparison with `ratnes` need not be repeated for a change that leaves it alone.

**Not in the default suite** (`scripts/compare.py`): the corpus on `ratnes`, Mesen and `ckrun`; `ratnes`'s synthetic programs on `ckrun` in all six phases, and ours on `ratnes`.

### Corpus

At least 30 inputs of 10,000 frames in the default phase, and one in each of the other five. The generator plays while it writes: it reads RAM from the core to choose
buttons, so that it can press Start on the game over screen and never by chance while playing. The buttons are then fixed. `seeds.tsv` pins the hash of every input, so a
change of core or generator that alters an input is seen.

Styles: one player, two players, 30 lives (more of the level, and with luck the boss), pausing on purpose for bounded times, choosing END, leaving the demo running, both pads
at random with opposite directions.

**When Start is pressed.** On the title screen, tapped, with Select before it for two players. In play for one frame, only by the style that pauses, about once in 500 frames, and again after
10 to 160 frames. On the game over screen, after 20 to 220 frames. Never by chance: the buttons of play leave it out, and the player looks at `$18`, `$1C`, `$25` and `$2C` to know which case it is.

`contra corpus` measures from the RAM of the run: frames in play (`$18`=05, `$1C`=0, `$2C`=04, `$25`=0), of the demo and paused, deaths of each player, game overs,
continues, levels, frames that end with `$1B` not 0, values of `$2C`. `seeds.tsv` has the figures of each input. The command fails if the whole falls below its least values: 10 inputs in which both
players die, 20 with a game over, 15 with a continue, 5 with a pause, 2 with 1,000 frames of the demo, 2 that use up the continues, 2 that choose END, 20 with 4,000 frames of play, 2 that finish level 1, and
2 with 300 frames of play after it.

The made-up player never finishes level 1. Twelve inputs found by `contra search` lie beside `seeds.tsv` as files, with the style `file`: two that destroy the door and go on
into level 2, three that take the wall apart in other orders, six heavy scenes, and a short one. `crates/corpus/search.sh` finds seven of them again. The corpus says nothing about the
end of level 2, the later levels or the ending.

## 11. Stages

Every stage ends with its check, a line in `UPSTREAM.md`, and the stages before it still green.

| | Work | Check that ends it | Review |
|---|---|---|---|
| S0 | Copy zcore's sources, test ROMs and licences byte for byte, as a commit of its own | `diff -r` with the source is empty. `git ls-files` shows the test ROMs and no other `.nes` | nothing of ours in it, see section 12 |
| S1 | Manifests, `.gitignore`. Remove sound, tracks, MMC1, sections, flags. Add the UNROM board with conflicts | all zcore test ROMs but the two on MMC1 pass with unchanged hashes and zcore's power-on; the six single programs pass | chunk A |
| S2 | Rules R1-R12, power-on parameters, the frame's end and RAM, jam as an error | `none`, `random` and the spike's seven inputs equal `ckrun`; synthetic programs equal, or a `ckrun` error by the two conditions of section 4; test ROMs in six phases, AccuracyCoin. Then record digests | chunk A |
| S3 | State file. (The state of section 6 came with S2 already, so that the open bus needn't be built twice) | digests of S2 unchanged; state tests | chunk B |
| S4 | `Probe`, plain loop, idle skip, hooks | digests unchanged; skip and hook tests; plain equals fast; `perf stat` | chunk B |
| S5 | CLI, generator, corpus, goldens, coverage, comparison scripts | full corpus equals `ratnes`, and Mesen and `ckrun` but for named causes; coverage reached; clippy clean | chunk C |
| S6 | Profile, and only if it pays, more speed under the same digests | digests unchanged | not done: the profile is flat (below) |

`.gitignore` gets `!/crates/core/test_roms/**/*.nes` and ignores the fetched folder, nothing else. A test lists the tracked `.nes` files and fails if one has Contra's hash.

**S0 is not committed before chunk A's review.** An untouched copy stays in a folder of its own as the reviewer's diff base. After the review there are two commits: the verbatim files, then our changes.

**Speed.** No number is promised. Today, at a load of about 22 on 20 threads: `ckrun` 12,200 frames/s on `random.pads`; the spike, without skip and without rendering, about 2,600.
The loop is 86% of the instructions in a quiet frame.

**As measured in chunk C,** 20,000 frames of `random.pads`, in instructions for one frame, which other programs on the machine don't change: `ckrun` 446,000; the core 917,000,
drawn 2.55 million, hooks and no skip 2.74 million. In CPU time, one after the other at a load of about 30 on 20 threads: `ckrun`
1.7 seconds, the core 3.7. `contra bench` at a load of 14 to 17: 10,245 frames/s, without the skip 6,541, drawn 4,441, drawn without the skip 3,498. Without drawing, a fifth of the time goes into the
pixels that sprite 0 may hit and a fifth into the frame loop. Nothing else has more than 3%. So S6 was left out: the only large step would be not to compute those pixels where nobody can see bit 6 of `$2002`.

**From chunk A's review, done in chunk B:** tests 6 and 7 of `dmc_dma_start_test_v2` (a sample's first DMA inside a sprite DMA); that program a cycle later, which swaps its two halves,
and in the other phase of power-on, which swaps nothing, since the program puts itself on one half of the APU's cycle (the review expected a swap there too); a sprite DMA with a reload in
its last cycles, counted; `$4015 = 0` around the reload tick; `set_ppu_deadline` against the PPU itself, run dot by dot through long and short frames. Findings of a hunt are run
with `late_chip` on and off.

**Left for later:** a directed program for `$2002`'s bits 5 and 6: `BIT $2002; PHP` stepped dot by dot over the clear in the pre-render line and over a hit of sprite 0, in all three dot offsets, against `ratnes`. The same for `$2004` and `$2007` at the
border of VBlank. Both settle at which dot a register access counts (R14), and neither can reach the RAM of a Contra that runs as written.

**Changed in chunk C:** reading `$2002` gives bits 5 and 6 as they are two dots after bit 7 (R14). AccuracyCoin takes that, as it would one dot. A read on the way to an address in the next page no longer counts as one where nothing answers.

**Changed in chunk B:** a frame that ends without an NMI ends inside the loop, so the skip comes after the test for the frame's end, not before it. The random states found
that. The buttons are no part of the state: a frame gets them with its call. "Delayed load" is no longer counted: every start of a sample that is
playing has one, so it is not rare.

## 12. Risks and open points

| | What I will do |
|---|---|
| The two runs that differed when this plan went to review are explained: one was the spike's fault (the two cycles after a sample's last byte were not in the deadline), one is `ckrun`'s stale plan | the DMA unit counts that window; a synthetic program covers the other |
| `ckrun` and `ratnes` have the same author and rules. Equality with one is no independent evidence for the console | the evidence column of section 4 names other sources. Where only `ratnes` stands behind a value (DMC start, R6 by revision) the report says so |
| We take over `ckrun`'s behaviour by tuning until it fits | a rule goes in only with a source from outside `ckrun`, and with its own test |
| The new DMA unit breaks a case that zcore had right | DMA test ROMs in six phases, synthetic programs, plain loop |
| Taking out the page tables changes how test ROMs run | S3 may not change any digest |
| Generic code over `Probe` slows the default | `perf stat` in S4. Fall back to one branch for each instruction if it does |
| The generator depends on the core | input hashes pinned; `ckrun` gets the finished files only |
| Disk: 20 MB for each trace | one at a time, in a temporary folder, deleted after |

## 13. Plan review

By `fable-reviewer` on `anthropic/claude-fable-5-2:medium` (Fable, no fallback), 25 December. Verdict: "ship after fixes". I checked every finding against the code.

| Finding | Verdict | What was done |
|---|---|---|
| P1: the frame's end is not `ckrun`'s when an NMI is due | accepted. `clocked.c` goes on after `done:` while the NMI is seen but not yet taken, and `take_nmi` runs in the next frame. The spike ended one instruction early there | section 3 |
| P1: the idle skip gets V wrong | accepted, and counted by the parent (10,003 of 5,242,880 cases). My check had compared `r` and `c` only | section 7: `n - 2` passes by formula |
| P1: equivalence tests miss `frame_ram`, the frame's end and the hooks' reports | accepted | section 7 |
| P1: `ckrun` has a known and a probable bug | accepted. The first was found and confirmed before the review came. The second is right by reading | section 4, both with a rule for blaming `ckrun`. The reviewer's "fix it on the `contra` branch" is the parent's, not part of this work |
| P1: the evidence in section 4 is thinner than it looked | accepted | sources named, R3 and R8 marked, AccuracyCoin and the DMA programs added |
| P1: two zcore ROMs are MMC1, and the test-only parts need care | accepted | sections 6 and 10 |
| P2: keep the manifest out of the root | accepted; the parent decided for `crates/Cargo.toml` | section 5 |
| P2: state the RAM copy as a formula | accepted | section 3 |
| P2: R6, the DMC's start and the PPU's lead are parameters | accepted | section 3 |
| P2: restoring over another history; counters near their limit | accepted | section 10; 64-bit cycles instead of a test at the limit |
| P2: hunt needs: flip at a cycle, strange opcodes, labels, counters | accepted | section 8 |
| P3: frame 0's pads, pushes in `--watch`, mirrors, trace without skip, bank `& 7` | accepted | sections 3, 6, 8, 9 |

Nothing was rejected.

## 14. Code reviews

**Chunk A** (S0 to S2), by `fable-reviewer` on `anthropic/claude-fable-5-2:medium`: "ship after fixes", no error in the timing code found by reading.

| Finding | What was done |
|---|---|
| P1: nothing in the tree tests the frame's end, `frame_ram` or `ckrun`'s traces, and no digest is recorded | `frames.rs` works out each frame's end and RAM from `PowerOn` alone, in six phases, with NMI on and off, a `$2002` read in the window, a sample playing; `tests/contra.rs` pins the traces and digests; `scripts/against_ckrun.py` repeats the comparisons |
| P1: no guard against a tracked Contra ROM | a test; `spritecans.nes` deleted |
| P1: the licence rule is not what the tree does | the parent decided: keep them, and say so |
| P1: three reasons for AccuracyCoin's failures were wrong, and "nothing that Contra does" claimed too much | corrected, with the way in which each could reach the CPU |
| P2: exact success codes | pinned, for late and early chips. **This found an error:** two reads of `$4016` in a row by the CPU itself clocked the pad twice, as on a first Famicom. Mended in `input.rs`, which also made the special case in `dma.rs` go. Contra has no such reads |
| P2: a wrong result pinned as a pass | under `known_failures` |
| P2: `frame_ram` of another history | `None` before the first frame, after a restore, after a jam |
| P2: unit tests for R1, R2, R3 with the second cycle held, R9, R10 | added |
| P3: the jam test, `PowerOn` | through `Console::run_frame`; `PowerOn::validate` |
| P2: the start program's sprite cases; other gaps | chunk B, listed in section 11 |

**Chunk B** (S3, S4), by `fable-reviewer` on `anthropic/claude-fable-5-2:medium`: "ship after fixes", no error found in the skip, `input.rs` or `dma.rs`.

| Finding | What was done |
|---|---|
| P1: `$2007` can push the PPU's address past 15 bits, and the state file then refuses the state | masked |
| P1: a state that begins one or two dots before VBlank gets no RAM copy | the copy is made at once; those places are in two tests |
| P2: a program without the idle loop could "skip" a `JMP $0000` | `Idle` is an `Option` |
| P2: a planned change after the frame's end was missing from a snapshot | it is made at the frame's end |
| P2: nothing showed that the skip ever runs | the tests count the skips by what ended them: end of VBlank, RAM copy, length counters, sample, planned change |
| P3: second byte of a one-byte sample | reported as `Rare::OneByteSample`, not mended |
| P3: opcode from a peek; a jam not in the state; the first picture's colour bits; two traps in `Hunt` | the opcode is the fetched one; the state has `jammed`; mended; checked |
| Test gaps | a traced run and the zero page in every comparison, `vblank_only`, 24 cycles in a row, changes in a sprite DMA, two in one cycle, in a frame's last cycle; every bound of `check` at its limit and beyond |
| Question: a change in the cycle after which the RAM is taken | it comes after it, and shows in the next frame's RAM. In the docs and in a test |

**The stop of a sample** (commit of its own, `81b13fd`) **and the whole of `dmc.rs` and `dma.rs`,** by the same reviewer: "ship after fixes", no timing error found by reading.

| Finding | What was done |
|---|---|
| P1: a byte that comes after `$4015` switched the channel off is dropped, and no source says so | tried both ways: every ROM passes either way, so nobody has decided. `PowerOn::keeps_late_byte`, `Rare::LateByte`, and the sources in `UPSTREAM.md` |
| P2: some CPUs take an APU cycle more for a sample's first byte | `PowerOn::slow_load`. AccuracyCoin gives its two codes for them. Three of its other tests fail then, as they find their place by the usual delay |
| P3: on an early chip a buffer that is emptied and filled at once counts as full | so it is now. The field that stood for it is gone |
| P3: sources | corrected, with a table of all rules and what each rests on |
| Test gaps | Contra's whole way to start a sample over every place of the output cycle, from three states, on four kinds of chip, against the rules written down a second time; the early chip; a stop that changes nothing |

**Found while chunk B was reviewed, not by a review:** rule R13 (`UPSTREAM.md`). Two reviews and 96,000 frames had passed the error, since `ckrun` has it too. Our own synthetic programs, run on `ckrun`, showed that one, and five more
in `ckrun` alone (`evidence/ckrun-bugs/`). **So `ratnes` is the primary reference now,** and `ckrun` the quick check. Acceptance is: equal to `ratnes` in every frame of every Contra input, and different from the unpatched
`ckrun` only where that is shown to be wrong.

**Chunk C** (S5), by the same reviewer: "ship after fixes", no error found in the core.

| Finding | What was done |
|---|---|
| P1: `compare.py` took a synthetic program's difference from `ratnes` for a known one by its pattern | it follows every access to `$2004`, `$2006` and `$2007`, asks for a cause before the difference, and compares all other bytes to the last frame. That showed a difference at the end of VBlank, whose side is undecided (`UPSTREAM.md`). The 6 of the 116 that have it are counted apart |
| P1: `--check` could compare nothing and say "no difference" | digests of frames that aren't compared are refused, and the last line says how many were |
| P1: Mesen's rule for branches was tried only where the runs differ | all runs have it, and what differs without it is counted beside that |
| P2: a known difference from `ckrun` was accepted by the run's name | only in its frame and its bytes, and only if `ratnes` has our RAM in every frame |
| P2: 144 consoles have 3 of 1,712 first ticks; no status for a jam | said so, `--ticks`, status 3 |
| P2: a change planned for a frame that doesn't run was dropped | refused |
| P2: R14 claimed too much; nothing tied `seeds.tsv` to `ratnes` | corrected; the script holds `ratnes`'s RAM against the hashes |
| P3 | Mesen's rule leaves IRQs alone; `mesen.lua` reads back what it set and counts the writes in the cycle in question; options without a meaning are refused; a closed pipe doesn't change the exit status |
| Test gaps | the look two dots ahead leaves no trace at any dot of three frames; a change before `--from`; a jam on all consoles; every command runs. `compare.py` plants differences and has to find them before each comparison |
