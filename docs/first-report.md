# First report: Contra's level 1 boss wall

**Out of date: `report.md` has the result.** Kept for the experiments with the changed flag and for what was dropped then.

Written 2026-12-26, when the project stopped. PROVED, TESTED, BY READING and INFERENCE mean what `NOTES.md` says.

## Answers

1. **Can controller input alone get past level 1 of Contra (US) without destroying the boss wall? Yes, with two players** (TESTED). `evidence/skip/skip-2.pads` goes from power-on into play in level 2. The wall's
   door is never even created. The proof-checked `ratnes` and Mesen agree.
2. **With one player: open.** No such input was found, and none was searched for. The two-player way needs far more choices for each frame than one player has (INFERENCE).
3. **What happened in the speedrun** (one player, as the user describes it): the game took the boss for beaten while he stood on a ledge. All that he then saw follows from that one flag (TESTED on our core).
   What changed the flag is not known. A hardware fault is the best fit (INFERENCE).

## The two-player skip

`evidence/skip/README.md` has the inputs, hashes, checks and limits; `docs/nesting.md` says how such inputs are found, `docs/deep-stack.md` what happens in the machine.

- When a frame's work ends in a window of some 23 cycles, the game's frame handler interrupts itself and leaves 3 to 7 bytes on the stack. Two players among seven soldiers can make that happen again and again.
- At 105 bytes a counter of the soldier generator overwrites a return address. Data runs as code, and `DEC $38,X` with X=3 changes `$3B`, "boss defeated", from 00 to FF. The game recovers and ends the level.
- It takes cycle-exact input for about a second, chosen by a computer from saved states. No person can play it, and it won't happen by accident in practice (INFERENCE from how few choices hit the window).
- Each input works for one power-on timing. Nobody has tried it on a console.

## The speedrun

**What the user remembers:** one player, one controller. He stood on the lower ledge left of an open pit, near the wall with its three turrets, not shooting, with two power-ups in the air. The victory music
started, he died in the pit while it played, and the game went on with STAGE 2. We haven't studied the recording.

**What the game does if `$3B` is changed at such a moment** (TESTED on our core; `evidence/speedrun/ledge.pads`, one player, no button from frame 7856 on, where he stands on a ledge at a pit just before the wall):

| Frames after the change | What happens |
|---|---|
| 0 to 1 | The game leaves normal play and starts the end of the level, music included |
| about 35 | It takes over the controls and walks him to the right |
| 70 | He dies in the pit, since the wall and the pit are still there |
| 204 | He is back in level 1 for a moment |
| 275 | The level number becomes 2 |

- Without the change the same input stays in level 1. To see it: `contra replay evidence/speedrun/ledge.pads --flip 7856:003B.0 --watch 002C-0090`, and the same without `--flip`.
- Eight other moments near those pits gave the same: death after 70 to 122 frames, level 2 after 275 to 327.
- **So he didn't skip the level by dying: the skip killed him.**
- **It has to be this flag, or a read of it.** In another try, each of the 2,048 bits of the zero page was flipped once, 20 frames into a pit death. Only the 8 bits of `$3B` led to level 2 within 1,100 frames.
  That was one moment only, and RAM from `$0100` on wasn't tried.

**What could have changed it:**
- The two-player way: very unlikely. It sets the same flag but needs a crowded screen and exact input.
- Another bug: the code was read twice, by two independent readers. As long as the stack is intact, no path sets the flag early (BY READING, `docs/research/`). That is no proof.
- A fault: one flipped bit in that byte is enough (TESTED). One bad read of it by `level_routine_04` should be too (BY READING, not tried). Which fault it was can't be told from here.

## What else came out of it

- **`crates/`:** our own Contra core, equal to `ratnes` in every byte of RAM on 58 inputs (554,582 frames), with searches for inputs, a library of 52 states, and the tools for nested frames.
- **`ratnes`, all on local branches:** `contra` (`ac684b3e`) holds everything: `ckrun`'s eight errors mended; the lifted machine keeps a gap between ticks while samples play, and takes any RAM at power-on for UNROM (PROVED,
  `make check` green at `95ef38d0`; after that only `tools/writers` changed); `tools/writers` for UNROM, with a silent miss mended.
- **`docs/research/`:** a design for a proof checker, two readings of the risky code, what a frame costs, what RESET and power-on RAM can do.

## Not done

- **One player** beyond measuring recorded play (`docs/nesting.md`, section 4).
- **The proof that it is impossible:** dropped, since with two players it is false. For one player it would need a bound on nested frames. `docs/research/checker-design.md` says how far such a proof could get.
- **`tools/writers`** never finished a round over all of Contra, and **`liftcheck`** takes no certificate for UNROM. Only the proof needed them.
- **RESET** as a way to skip: read and measured (`docs/research/reset-and-ram.md`), not hunted.
- **Not reviewed by fable:** `evidence/skip/README.md`, `check.py` and `docs/deep-stack.md` (a usage-policy filter refused the first two; the user let all three in), and what stays on the branches `payload` (scripts for `docs/deep-stack.md`)
  and `writers` (an unfinished patch).
- **Before anything here is ever published:** the licences of the test ROMs, `spritecans.nes` in the history of `ca9ceab` included.
