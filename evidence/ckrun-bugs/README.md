# Eight errors in `ckrun`

`ckrun` is `tools/clocked` of ratnes at `a9a27f9`. Our core found these on 2026-12-25. `ratnes` itself gives the mended result.

**All are mended** on ratnes's branch `bugs`, commit `33a55315`, and `bin/ckrun` is built from that. `tests/test_clocked.py` there has a test for
each. The way is another one than in the diffs here: an instruction that touches a register, or that the sample channel may
stop, runs access by access, and DMA comes before the access. Harsher programs found three more errors on the way, which are
mended too: a strobe of one cycle, the byte that a second DMA for a sample's end reads, and bits 5 to 7 of `$4016` after DMA.
What follows is about the old source.
Numbers 1 and 3 to 8 were made by generators, number 2 by `gen.py`. The generated ones imitate Contra's interrupt handler and its reading of the pads, and pieces of 10 to 14 bytes are the same as there.
**So `programs.txt`, from which `programs.py` writes the programs, isn't in this repository for now.**

| # | What `ckrun` does | Shown by (dot offset/get first) | First frame that differs |
|---|---|---|---|
| 1 | After a `$2000`-`$2002` access that is the first event after the dot an odd frame leaves out, that frame's NMI is judged one dot late | `stale-plan/s14` (1/1) | 119 |
| 2 | An NMI that rises while sample DMA holds the third cycle of a taken branch within a page is taken one instruction early | `nmi-in-held-branch/held` (0/0) | 821 |
| 3 (A) | `$4015` with bit 4 clear stops a sample that is over: 1 or 4 cycles go to a DMA nobody asks for. **Changes Contra's RAM** | Contra with `dma-six/c41.pads` (1/1); `dma-six/5` (0/0) | 9179; 81 |
| 4 (B) | The sample timer ticks to the end of the instruction before a byte arrives in it, so an output cycle that ends then misses the byte | `dma-six/0` (0/0) | 23 |
| 5 (C) | A second sample DMA in one instruction waits for the next one | `dma-six/130` (1/0) | 187; 12 for another reason, below |
| 6 (D) | A `$2002` read that DMA delays gives what was there without the delay | `dma-six/48` (1/0) | 86 |
| 7 (E) | DMA stops the write cycles of unofficial read-modify-write opcodes and stores | `dma-six/28` (0/0) | 91 |
| 8 (F) | A register write that DMA delays counts from the cycle it would have had | `dma-six/557` (0/0) | 55 |

`ratnes` was compared in all frames of each program and equals the mended tool, but for `130`: there the bits of `$2002` that
`ckrun` gives as 0 differ from frame 12 on, and it is our core that equals `ratnes`.

## Rebuild and run

The diffs are the first mends, with a report on stderr. `dma-six/all.diff` has all eight. They show the errors and aren't finished:
6 and 8 cover only absolute addressing, 4 lacks a guard for reads of `$4016`/`$4017`, and an NMI in a taken branch with two
DMAs is still wrong.

    cd evidence/ckrun-bugs; ./programs.py; T=$(mktemp -d)
    for f in clocked.c clocked.h ckrun.c; do git -C ../../../ratnes show a9a27f9:tools/clocked/$f > $T/$f; done
    gcc -O2 -DCK_PICTURE -o $T/old $T/clocked.c $T/ckrun.c
    patch -o $T/some.c $T/clocked.c dma-six/all.diff
    gcc -O2 -DCK_PICTURE -I$T -o $T/some $T/some.c ckrun_both.c
    P="dma-six/5.nes dma-six/5.pads --dot-offset 0 --get-first 0 --unofficial"
    ../../bin/ckrun $P --trace $T/trace; $T/some $P --compare $T/trace; $T/old $P --compare $T/trace
