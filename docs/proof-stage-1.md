# Stage 1 report: the proof tried on a small program

2026-12-26, 23:20; updated 2026-12-27, 02:00 (the full small program, hint counts). Plan: `docs/proof-plan.md`. This report is for a decision: **do we go on to pieces of the real Contra?**

## In short

- **The method works on the small program.** A map of everything it can do exists, and our checker accepts it: whatever the buttons, its stage can't end before the door is destroyed, unless interrupts nest very deeply.
- **The tool finds real bugs.** In a blind test it found a rare bug that nobody had told it about, and it cleared a second program that only looked wrong.
- **One of our limits is broken.** The maps need far more help by hand than planned.
- **It isn't a proof yet.** The checker program itself is unproved. That's stage 3.

**My recommendation: go on to stage 2,** the three hardest pieces of the real game, as a test with a hard stop. Reasons at the end.

## What is proved, and what isn't

| Step | State |
|---|---|
| Map obeys the rules → claim holds on the console model | **PROVED**, for Contra's own claim, from the cartridge file on |
| The rule for an interrupt handler that interrupts itself | **PROVED.** The plan's biggest doubt |
| The bounds on time that the rules use | **PROVED** |
| One claim shown by several maps that rely on each other | **PROVED** for Contra's claim. For the small program the same idea is used, but no theorem states it for that claim |
| Checker says yes → map obeys the rules | **Not proved.** TESTED: over a million random steps against the concrete machine without a miss, all planted false maps refused. Two unsound rules were found and fixed on the way |
| Maps of the small program, easier and full version | **CHECKED-BY-TOOL**, by the unproved checker |
| A map of the real Contra | **Not tried** |

PROVED here means: `ratnes`'s full `make check` accepts it (branch `contra`, `9d4c383f`).

## The small program

723 instructions, 4 banks, with each of Contra's hard features once. It runs the same on `ratnes` and on Mesen (144 of 144 runs).

The maps were first made for an easier version of 714 instructions. The full version adds a sound that starts another sound inside the interrupt, a screen-update list that can really be full, and interrupts switched on again early. **It closed within a quarter of an hour, with one new hint line for each map.**

| Full version | Map A: everything but the screen-update list | Map B: only that list |
|---|---:|---:|
| Entries | 34,574 | 29,946 |
| Entries per instruction, median (memory clears left out) | 4 | 4 |
| Entries per instruction, mean | 17 | 19 |
| Entries per instruction, most | 1,958 | 1,536 |

- Both are accepted together down to stack level `$A7`. I repeated that check: 45 seconds with 12 threads, with and without bus conflicts.
- **Controls, all refused as they should be:** a missing link between the two maps, the buggy twin's ROM, the maps swapped, stack level `$A6`.

## Does it find bugs?

| Program | Truth | Result |
|---|---|---|
| The twin | a store with a bad index sets "boss defeated" | the tool names that store and the bad index. Not a blind test |
| Blind test, ROM one | the player's number is restored from the wrong place, and a rare kill then sets "boss defeated" | **found**, with place, cause and the state it needs, and confirmed by playing it |
| Blind test, ROM two | correct, but one check looks too loose | **cleared**, with an accepted map |

**The limit:** for both blind ROMs the tool's first output looked almost the same. It says *where* a fact is lost. Whether that's a bug or only a lack of precision, someone had to find out by reading the code.

## The limits we had set

| Limit | Result | |
|---|---|---|
| The link to the console needs no change to old theorems, at most 1,500 lines | no change, about 500 lines | kept |
| No false map is accepted that can't be fixed | two unsound rules, both fixed | kept |
| At most one new kind of fact | one (facts about "the slot X points at"), and the split into two maps | kept |
| At most 200 entries per instruction | median 4, mean 17 to 19 | kept |
| The buggy twin's bug is named | yes, and one more in a blind test | kept |
| The full small program closes | yes | kept |
| **At most about 20 hints by hand** | **39 lines for A and 36 for B.** A also needs 73 that earlier searches had found | **broken** |

## What we learned about the real game

- **Only one kind of place depends on exact timing.** One extra interrupt was forced before 8,900 of the 14,640 instructions. Only ten places go wrong, all in the sound code.
  There, a badly timed interrupt makes the game run data as code, and in a few forced runs that ended stage 1, also with one player. A working console never sends one that early, by our count of cycles. The proof has to show that.
- **The claim had a small hole.** Leftover memory at power-on can already say "stage 1 has ended". It now counts from the game's first write to that byte, two frames in.
- **A real bug in level 3:** a bullet can get into the dragon's arm. The game then hangs, or runs on slowly and draws garbage. It doesn't matter for stage 1.

## Why I would go on

**For it**
- The parts that could have ended the project all held: the link to the console, the rule for nested interrupts, and timing.
- A map's size looks affordable. With as many entries per instruction, Contra needs 120,000 to 210,000 for each map, before memory clears. Nothing was measured on Contra yet.
- The hints can't make the result wrong. They only help the search; the checker decides. And agents write them, not you.

**Against it**
- **About 75 hint lines by hand for 723 instructions.** Contra has some 7,000 to 11,000 that matter. If hints grow in step, that's around a thousand.
- The full version's one extra line per map is encouraging, but it's nearly the same program. It shows what new *traits* cost, not what new *code* costs.
- Contra has 16 enemy slots, the small program has 4. Combinations are what made the search explode here.
- Each doubtful place needs someone to read the code.

**Stage 2 is the cheapest way to find out.** It takes three real pieces: the screen-update list, the sound code, and level 1's enemies.

**I'd stop there if:**
1. a piece doesn't close within 10 rounds of repair, or
2. a piece needs more hints per instruction than the small program did (about 1 line for 10 instructions), or
3. the projected size passes 200 million checks.

**First, a better generator.** Its author names three changes that need no new theory: make the usual splits (bank switches, jump tables, counted loops) from the code itself, treat memory clears cheaply, and give up early on slow counters. The small program shows at once whether they bring the hints down.

## Decided on 2026-12-27

1. **Stage 2 starts**, on the terms above.
2. **The demo is left out of the theorem** ("the demo never ran, Start was pressed before it"). So the question about a boss's screen no longer arises.

## Not done yet

- **Cutting the hints down, on the small program.** State of 2026-12-27, 08:40: map B closes from 36 lines alone in 14 seconds (before: 176). **Map A does not close from its 41 hand-written lines alone;** with the 73 lines that earlier searches found it takes 4 minutes (before: 8).
  The causes are known by routine. Two are faults of the search. One is a gap in what a map can say: "the slot whose number is kept in `$83`", which Contra's enemy routines need everywhere. All three are being worked on.
- **A fault of the generator:** in one trial version it called a map closed that the checker refused. Only the checker's answer counts, and all results in this report have it.
- The checker's and generator's branches stay apart until the checker is proved.
