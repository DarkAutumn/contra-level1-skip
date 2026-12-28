# The NMI handler, the idle loop, the start

From RESET to the idle loop, and the handler `7:C060` that does a frame's work (`$1B`=0) up to its RTI. The handler for an NMI inside of that work is `heads`. Made by `nmi.py`:

- **`nmi`** (`nmi.py map`): the handler, the idle loop and the start, written row by row by the script. A search can't do it, as it joins rows and would have to keep them apart by group of lists.
- **`nmi-parts`** (`.piece`, `.set`): what they call, found by the search: palettes `7:CC81`, pads `7:C35B`, sprites `1:AE9D`, the last 0 `7:CBB9` in 11 groups, and the sound's start with NMIs off.

**CHECKED-BY-TOOL:** `piece ok`, L=BD. Not reviewed.

| Map | Places | Lines in settings | Rows | Contracts | Made in | Checked at |
|---|---:|---:|---:|---:|---|---|
| `nmi` | 167 | none | 27,879 | 44 | 5 s | all: `BD-FC`, roots `FF` |
| `nmi-parts` | 354 | 27 | 1,755 | 26 | 7 s | `B7-F6`; the sound's start only at `FD` |

Joined with other pieces, 8 threads on a busy machine, up to 2 GB:

| Joined | Still assumed | Rows | Checks | Time | Checker |
|---|---|---:|---:|---:|---|
| both with `draw-drain` | frames, sound's work of a frame, bank switch, lag | 75,720 | 4.3 million | 310 s | `proved-a5a4aa34`, the table with `sound.facts` behind it |
| and `heads` | frames, sound's work of a frame, bank switch | 75,843 | 4.3 million | 431 s | `proved-bc4c545e`, `table.set` alone |
| and `start` and `flow` (as of 22:06 on Dec 27) | 35: what `flow` calls, and the sound's work of a frame | 186,487 | 11.5 million | 688 s | the same |

Since then every row with `$1B`=1, and every rest, also says `0120=05`, which the lag handler asks for. The joins again, with `proved-93cd9071` and `sound.facts` behind the table:

| Joined | Still assumed | Rows | Checks | Time |
|---|---|---:|---:|---:|
| `nmi`, `nmi-parts`, `draw-drain` | 18 | 76,082 | 4.3 million | 583 s |
| and `start`, `heads` | 15: frames, the sound's work of a frame, the same for the first tick | 80,523 | 4.7 million | 351 s |
| `nmi.py title` with `nmi-parts`, `draw-drain` | 18 | 67,845 | 4.3 million | 241 s |

`flow` has to be joined again once it carries the byte.

So from RESET through any number of frames only what `flow` calls and the sound engine are missing.

**False controls:** with 17,200 cycles asked for at `1:80D5` the check refuses, as 17,080 are left; with one of the 41 exits taken out of a handler it refuses at the RTI.

# The second beginning: the title of a later game

`begin C057` with the RAM of list E (`flow.md`, section 3) in place of power-on. `nmi.py title` writes its idle loop `title_loop` (bare, four rows) and `title_end`, which takes over at `7:C0AB` behind the title's first frame, with the 41 handlers; `nmi.py handover TITLE.map` gives the map found for `flow.py title` its way on; `nmi.py claim` prints the claim.

**CHECKED-BY-TOOL,** `spancheck-proved-c9e6c4ca`, the table with the sound's facts in it, maps from `spangen-f19710f5`, all depths, `piece ok`:

| Joined | Still assumed | Rows | Checks | Time |
|---|---|---:|---:|---:|
| `title-sound`, `title` by `handover`, `nmi.py title`, `nmi-parts`, `draw-drain`, `start`, `heads` | 15: the frames, the sound's work of a frame, the same for the first tick | 79,415 | 4.7 million | 211 s |
| the same without `start`, with `flow` as of 00:15 on Dec 28 | 39 | 204,138 | 12.6 million | 1,083 s |
| for comparison from power-on: `nmi`, `nmi-parts`, `draw-drain`, `start`, `heads` | 15 | 80,530 | 4.7 million | 389 s |

- **`title-sound` has to come first in the join.** Else the usual lag handler answers an NMI in the title's frame, and the silence is lost behind it.
- **That the `begin` really opens the map** isn't tried by `--piece`. Shown apart, in a claim that stops at each NMI: `begun C057`. False control: without `36` in the claim's line it's refused.
- **`again C057` is shown** since 2026-12-28, by the checker of `8d2a0429`, which doesn't ask for `n=1` any more: `flow.md`, section 3.

# What is shown

1. **RESET leads to the loop with any RAM,** any bank and S=FD. The root is `start`: it carries `$18`=0 to the clearing, and byte by byte what is cleared. `main` begins at `7:C029`, where the table begins to hold.
2. **The handler gives back S, A, X, Y,** and `$1B`=0, on every way out.
3. **All that it asks for** is S at BD or above, `$1B`=0 and one of the 41 rests below. The time isn't asked for: the checker grants 20,000 cycles behind every NMI.
4. **No NMI comes before `$1B`=1,** which is stored with 17,100 cycles left. The drain begins with 18,800.
5. **41 rests** between two frames: the case of `flow.py` and the group of lists, closed by their last 0. 7 cases with texts, the building of a level, the end of a game, and 4 cases of play with 8 groups each. RESET's own (`$21`=0, no 0 counted, `0120`=0) has a handler to itself, `nmi_first`.

**The bank does not come back:** the handler leaves bank 1. Nobody needs it: a full handler can only interrupt `7:C0F2-C0F6`, the loop `7:C057-C05D` and the end of another full handler, `7:C0AF-C0B5`. All of that lies in the fixed bank.

**The time.** The wish was 26,000 cycles at `7:CBC9`. The checker grants more than 20,000 only to an NMI from a row that says it has just become due, so that would need each of the 451 rows of the loop and the pulls twice. 20,000 are enough, as the drain now asks for 18,500 and the sound for 17,000:

| Up to | Left |
|---|---:|
| `7:C060` | 20,000 |
| sprites' DMA done, `7:C078` | 19,400 |
| palettes done, `7:CCB7` (535 used, 600 allowed) | 18,800 |
| drain done, `7:CC28` (1,525 used, 1,600 allowed) | 17,200 |
| the sound, `1:80D5` | 17,080 |

# Taken for granted, and from whom

- The table and the 13 contracts `frame_*` (ContraTable, `flow` and `title`). They get `0021=00 0700=00`, and give a next case, its lists and the slots.
- `handle_sound_slots` in 16,000 cycles, entered with 17,000 (SpanGenerator; not closed yet. ContraTable measured at most 6,676).
- `load_bank_number`, `lag`, `lag_quiet` (SpanGenerator, `start` and `heads`).

**Who relies on it:** ContraTable's second beginning at `7:C057` (`title`). See above.

# Places that looked suspicious

None is a bug.

- **A frame inside of a frame's end.** `$1B` is 0 from `7:C0AF` on, with four bytes still on the stack. An NMI there runs a whole frame, whose end can be interrupted again. So each handler has all 41 rests as exits. Every such step takes stack, and only L ends it: S below BD isn't covered.
- **The first NMI** can come from the store at `7:C0EF` itself, with the return address of `7:C0E7` on the stack. It finds the title with `$21`=0.
- **The sprite buffer** `0200,x`: with an offset that is no multiple of 4 the store reaches `$0302`. `$35` starts at 0 and grows by 4C, so it doesn't happen (READ). The map allows it, since nothing is claimed about these bytes.
- **Pictures of sprites** are read through a pointer from a table, with any number of a sprite. It only reads and ends for all numbers.
