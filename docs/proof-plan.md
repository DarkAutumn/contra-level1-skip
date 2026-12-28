# Plan: prove that Contra's code can't end stage 1 early

> **Taken up again on 2026-12-27, 17:00, by the user's decision: this proof is the main line.** The recording (section 0) is settled up to its last checks, which finish beside it. But "the code can't do it" has to rest on a proof, not on one recording.

> **Reached on 2026-12-28, 03:50: the claim from power-on.** `spancheck` (ratnes `c9e6c4ca`, PROVED: its yes means that the claim holds on ratnes's console model) accepts a map of the unchanged ROM: 1,374,256 rows, 87,683,007 checks, exit 0, run twice with the same output (`wt/share/maps/contra-t1/`). Reviewed by fable (`FinalReview`): true, with the limits below.
> **All of it reached since, 2026-12-28:** the claim from a title; that the door has no hit points left (T2); a narrower exception for interrupts on top of each other (T3). `report.md` has the result, `../proof/README.md` the verdicts. A bound for one player's depth was left there, by the user's decision. What follows is the plan as it was.

## A. The goal: one player

> **From power-on, without RESET, whatever RAM held and whatever the buttons on both pads, in one-player games of Contra (US) started before the title's demo: if RAM says that stage 1 has ended (`$18`=6, or `$18`=5 with `$30` not 0 or `$2C` 8 or 9), then since power-on the routine of the destroyed door (`E740`, slot of type `11` in routine 3) had already run, or an interrupt handler had begun with the stack below level L** (at least 67 bytes in use, the interrupt's own 3 included; one-player play in recordings uses 35 to 37).

**What this does not say** (`TillTheorem`'s reading of the statement, 2026-12-27):
- It speaks **up to the first stop since power-on**, not of each game: once a door was destroyed in an earlier game, a two-player game or a demo began, nothing is claimed about later games. So it covers any number of games *in which no door has been destroyed yet*. In the recording none of the three games before the glitch destroyed it; what was played before the recording began isn't known. To say more, the map would have to begin at a title with whatever an earlier game can leave (`docs/research/second-game.md` lists that), or cover all levels.
- **That limit has to go (2026-12-27, 20:00).** The recording is more than six years old and the only evidence there is; what was played before it will never be known, and a recollection wouldn't count. So the goal is the claim **for each one-player game by itself**: it begins at a title (`$18`=0, before the NMI that sets the title up) with ANY RAM but for a short list E of conditions, however the console got there. Then "no door destroyed yet" is asked of this game only. Two halves: (a) the theorem from such a state instead of power-on, with the same map; (b) E holds at every title: by the map for titles reached from stage 1's one-player games, by reading and tests for those from later levels, two-player games, demos, until these have maps.
- "The routine of the destroyed door ran" is read from the code as "the door was destroyed". Hit points 0 are asked for in T2 only.
- "Ended" is a test of RAM, not of the picture.

**The caveat, accepted by the user on 2026-12-27:** that one player can't nest handlers that deeply is **not proved**. It is said openly wherever the result is stated. It may be taken up later.
What speaks for it (TESTED): one-player recordings have 4 overlong play frames in 209,189, at most 2 in a row close to or over a frame; the known skip needs two players and 105 bytes. Nobody has searched for the worst one-player scene.

| Part | Statement | State |
|---|---|---|
| **P1, the map** | T1 (section 1) for Contra | **accepted, from power-on** (2026-12-28) |
| **P3, the checker** | what `spancheck` accepts is `Accepted` | **PROVED** (ratnes `c9e6c4ca`) |
| P2, the depth | with one player no handler ever begins with the stack below L | **the attack is on since 2026-12-28 (the user's decision); the bound and the proof wait for his next one.** **Target for attack and proof (the user, 2026-12-28): one player with CONTROLLER 1 ONLY, pad 2 at 00 in every frame from power-on.** No opposite directions (Left+Right, Up+Down): a real D-pad can't press them (the user). T1 and T2 stay as they are: they cover both pads and are stronger. Ways to it: attack (worst scenes, chains), a bound on a frame's work from the code, then the bound in the map |

P1's three hard pieces and P3's proof run side by side.

## 0. The recording

**The recording:** a video file of the user's (not in git): 320x240, 59.94 pictures a second, 19,100 frames, four one-player games without a gap, from a title screen to stage 2's boss. Stage 1 of game 4 ends by itself at about 239.9 s.

**The statement wanted, one of the two:**
- **A:** a working console running this ROM can't produce this recording, whatever the start state and the buttons that fit it; or
- **B:** it can, and this is the cause in the game's code.

**It has to cover**
- every input history that fits the video, also presses that leave no visible trace but change timing;
- every start state that fits: `$1A`, console phase, sample timer, leftover RAM. `docs/research` will have the table of what former games leave (`SecondGame`).

**The way**

| Step | Result | Who |
|---|---|---|
| V1 | Each video frame measured and mapped to a console frame; lag told from lost pictures; the frame in which `$3B` changed, with its error | `VideoTrace` |
| V2 | The possible start states of game 4 | `SecondGame` |
| V3 | Replays of game 4 on our core that match the pictures up to the glitch, then on `ratnes`. First one, then ALL: the set of states that agree, with its size for each frame, nothing dropped silently | `VideoReplay` |
| V4 | From such a replay: does `$3B` change by itself? And with `$3B` set in V1's frame: does the rest of the video match, through the pit and into stage 2? | `VideoReplay` |
| V5 | **From one replay to all.** Whatever V3 can't enumerate (invisible presses, phases, dead bytes) is covered by sets: a map for this stretch of play only, checked by `spancheck`, with the video's facts as premises (one player, these enemies, no overlong frames), over the proved link to the console | later |
| V6 | The statement, reviewed, with what it rests on | - |

- **V3 and V4 alone give strong evidence, not the statement:** they speak of the replays found. V5 closes the gap, or an exhaustive V3 does.
- **What the video may give for free:** if no frame before the glitch ran over, a chain of nested NMIs (15 or more overlong frames in a row) is excluded for this recording. That's the exception that the general theorem had to leave open. INFERENCE until V1 has measured it.
- **Labels:** "can't" is said only of what is PROVED or enumerated completely; otherwise "no replay found among N".
- A also rests on the ROM: that his cartridge holds these bytes is an assumption, supported by the picture match.

Merged on 2026-12-26 from two plans written independently, one by the main agent and one by fable. Started the same day; what is done stands in `NOTES.md`. It replaces the proof part (E) of `docs/plan.md`.
Labels: READ = read in source or bytes, TESTED, INFERENCE. `S/ P/ R/` = `ratnes/crates/lift/{specs,proofs,src}` on branch `contra` (`ac684b3e`).

## 1. The claim

> On a console that works, from power-on with any RAM, whatever both pads do in any cycle, RESET not pressed: **if stage 1 has ended after the program first stood at `$C011`, then not later than that the boss door was destroyed, or an interrupt began with the stack below level L.**

`$C011` stands behind the game's first store to `$18`, in frame 2 after power-on. Before it RAM holds what was left over, and that may be `$18`=6. Without these words the claim is false (found in stage 1, TESTED on our core).

| Term | Meaning |
|---|---|
| **Stage 1 has ended** | `$18`=6, or `$18`=5 and (`$30`≠0 or `$2C` is 8 or 9). The last part is the victory sequence, which is what the speedrunner saw |
| **Door destroyed** | the CPU stood at `$E740` in a game, with X a slot of type `$11` in routine 3. In the final version also HP 0 |
| **Too deep** (the accepted exception) | the CPU stood at `$C060`, the start of the interrupt handler, with S < L. Expected L about `$BD`: 66 bytes on the stack (INFERENCE). Normal play uses some 37, the two-player skip needs 105 |

- L is measured by the checker, not chosen: the highest level that it needs is reported.
- **Out of scope:** RESET, hardware faults, and all that comes after the first door or too-deep moment.
- **No demo (the user's decision, 2026-12-27).** The game is played by pressing Start on the title before the demo begins. So "the demo starts" is a stop in every version, and code that only a demo reaches in levels 2 and 3 stays out of the map.
  A version that covers the demo is off the roadmap unless the user puts it back. What is known about it: `docs/research/demo-hazards.md`.

### The theorem grows by milestones

The theorem has the form "before the first moment at which K holds, stage 1 hasn't ended". K always holds the door and "too deep". Early versions add temporary stops, and each milestone removes some.
**Wherever the work stops, there is a true theorem with a plain list of exceptions.**

| | Temporary stops | What it says |
|---|---|---|
| **T1, the speedrun's case** | the demo starts, a two-player game starts | in one-player games that are started before the demo, any number of them after one power-on, game over with CONTINUE and END included, nothing in the code ends stage 1 early |
| **T2** | the demo starts | the same with two players. HP 0 shown at the door |

**Why game over is no stop** (the user, 2026-12-27): the video shows a string of one-player games, each ended by game over, END, title, and Start before the demo.
- **The game before the skip:** he reached the boss with the spread gun and died there with the boss damaged but no part of it destroyed. Then two more deaths at the boss without firing a shot, game over, END, Start.
- **The game with the skip:** no deaths before it, spread gun in hand, two power-ups in flight, not shooting.

A new game clears less than power-on does (`clear_memory_3`): `$28-$EF` and `$0300-$06FF` only. So what a game that ended at the boss leaves elsewhere is still there.

## 2. The approach

A **map** says for each reachable instruction what registers, bank and RAM may hold there. An untrusted generator writes it. A **checker, proved in `ratnes`,** accepts it only if no step leaves it and no entry has stage 1 ended.

**Taken from both plans and `docs/research/checker-design.md`:** the cut theorem about the original ROM (`till`), a new layer over the existing proved abstract step (no change to the Mario books), the contract for an interrupt handler that gives back what it interrupts.

**Where the plans differed, and the choice:**

| Question | Choice | Why |
|---|---|---|
| One routine at many stack depths | **check it at every depth** (fable), no proof that depths don't matter | drops 700 to 1,200 lines of the riskiest proof, for some 70 times the checking time. The proof stays in reserve |
| "Too deep" | **the same test at each interrupt** (fable) | simpler, and allows 66 bytes in place of 59 |
| Timing | **no cycle counts, except in the handler's head, the sound code and the lag handler** (both) | fable wanted none at first. That fails in the sound code (READ): it builds a jump address in `$E4/$E5` (`1:8270-1:8287`, `1:848C-1:84A1`) and uses `$E4` as a counter elsewhere. An interrupt in between that runs the sound code again leaves a garbage address |
| First Contra milestone | **T1** (main agent) | the smallest map, and the case that matters |
| Small program | **both lists**, draw list included | the draw list is what keeps the Mario 1-1 proof open, so it has to be tried small |
| Prototype or proof first | **prototype first**, proof after the gate | a proof of a checker that can't handle Contra is wasted |
| Generator on Contra | **after the small program** | the user's order |

**Weighed and rejected:** extending the Mario books (one bank only, silent sample channel), a hand-written invariant (some 10,000 places), cutting the program down to "relevant" code (one wild store anywhere breaks the claim), a proved analyser that finds the map itself (more to prove, nothing gained),
`tools/writers` (assumes an intact stack, never finished on Contra; its hints are used).

## 3. Stage 1: the small program

**Mini-Contra**, under some 400 instructions, 4 banks, Contra's cartridge type. It has everything that makes Contra hard, once each:

| Feature | In Contra |
|---|---|
| Handler with a busy flag, a lag path, a window in which it can interrupt itself | `$1B`, `$C0AF-$C0B5` |
| Bank switches through a table with bus conflicts, the bank saved on the stack | `$C139`, lag handler |
| Slots with type and routine, dispatch through a ROM table; **a door**, and an end reachable only through it | enemies, `$E740` |
| A call that pulls its own return address and reads a table behind it | `run_routine_from_tbl_below` |
| **A draw list** with an index and three writers, one of which tests nothing | `$0700`, `$21` |
| **Sound:** a ROM stream with a loop command, a jump through a two-byte pointer, samples | bank 1, `$E4/$E5` |
| An index kept in RAM across a call; `php`/`plp`; NMIs switched off and on; counters in the stack page | `$10`, `$83`; `$0195` |
| A start that clears most of RAM but not all; a title, a demo, game over | `$C012-$C035` |

**And a buggy twin:** the same program with one real bug, a rare index that hits the "boss defeated" flag. The tools have to point at it. That is what we want from them on Contra.

| Step | Result | Checked by |
|---|---|---|
| 1a | Mini-Contra, its twin, and the design's toy, running | the same RAM on `ratnes`, our core and Mesen |
| 1b | The theorem's statement in `ratnes`, and the start of the proof of `till` | `make check` on these files; fable reviews the statement first |
| 1c | The checker without proofs, as executable rules | see below |
| 1d | The generator, using the checker's own row functions | it finds mini-Contra's map by itself, with few hints |
| 1e | Two cheap looks at Contra: interrupts forced at every place on our core; the three open demo hazards read (`second-reading.md`, 7.4 and 7.6, and the dragon's arm) | a table of outcomes; review |

1a to 1c and 1e can run side by side; 1d needs 1c's format.

- **Must be accepted:** the toy and mini-Contra, with and without bus conflicts, from any RAM and any first bank.
- **Must be refused:** the design's 21 false maps, mini-Contra's twin with every map the generator can make, L one lower, a dropped stop, a false claim about the door, and some 200 random one-byte changes of the code. Each control checks that its file really differs and names the place where it has to fail.

### Gate 1: go on, change course, or stop

| Finding | Then |
|---|---|
| `till` needs changes to existing console theorems, or more than some 1,500 lines | **stop and ask.** The fallback is a theorem about the simplified console only, no longer end to end |
| A false map is accepted, and no local rule mends it | **stop:** the handler rule is unsound |
| Mini-Contra's draw list or sound needs facts beyond sets, pairs and saved copies | try one new kind of fact; if that fails, **stop** |
| More than about 200 entries for a place, or more than some 20 hints by hand | **stop:** it won't scale to Contra |
| The twin's bug isn't named | mend the generator first; without that the hunt has no value |

**Kept if we stop here:** the exact statement, a tested checker, and a written reason.

## 4. Stage 2: three pieces of the real Contra

**Started 2026-12-27** by the user's decision, with these stops: a piece that doesn't close within 10 rounds of repair, more hints per instruction than the small program needed (about 1 for 10), or more than 2 × 10⁸ checks.
Pieces are worked on one by one against ONE table of facts that all share; each has to keep the table. So they can run side by side, and later join into T1's map.

The hardest pieces, on the real bytes, with a wide made-up start for each. Still no proofs.

1. **The draw list:** `$0700`, `$21`, its writers, and the code that empties it.
2. **The sound code** with all its data, the handler's head and the lag handler, with cycle counts: at most 17,984 of 20,000 cycles by a script (`second-reading.md`, 5.4), so the margin is thin.
3. **Enemy dispatch and collisions** for level 1's 11 types.

### Gate 2

- Each piece closes within some 10 rounds of repair. If one doesn't, it can be named as an exception, if the user accepts that; else **stop**.
- **Size:** entries for each place, measured and projected. More than 2 × 10⁸ checks (entries times depths): do the proof about stack depths after all, or raise L.

## 5. Stage 3: prove the checker

- The soundness proof, the handler rule first, since its first design was wrong in review.
- **The small program is then PROVED end to end:** its map accepted by the checked binary, the theorem about its ROM, `make check` green.

### Gate 3

If the handler rule can't be proved, fall back to the stop "any handler that interrupts another's end". That theorem is weaker: plain play does that now and then. **Ask the user** before going on with it.

## 6. Stage 4: Contra

1. **T1's map closes** (can start beside stage 3): start and title; play with an empty screen; the enemy types one after the other; collisions, weapons, deaths; the lag handler at every place.
2. **T1 PROVED**, then T2 by taking stops away.
3. Controls each time: K = "never" refused; `w1.pads`, an honest win, passes at the door; `skip-2.pads` falls under "too deep"; single changed bytes refused.

**Every place that doesn't close goes into a list** with the state that escapes and the fact that was lost:
1. **Lost precision:** refine the map there.
2. **Possible only with impossible timing:** count cycles for that stretch.
3. **Possibly real:** build the state on our core, then search for buttons that lead there. **A hit that replays on `ratnes` is the bug we're looking for.** Work stops and it's reported.
4. **Neither in the time allowed:** it stays on the list as open. Nothing is assumed silently.

**Stop** if the list no longer gets shorter over 5 rounds. What is left then: the theorem with the named exceptions, if the user accepts them, or the list itself, which is the best guide to where a bug could be.

## 7. Size and time

| Item | Figure | Basis |
|---|---|---|
| Checker and host | 1,400-1,800 lines | design, against files of the same kind |
| Proofs and statements | 2,900-4,200 lines with `till` | design less the depth proof; INFERENCE |
| T1's map | unknown until gate 2 | the design guessed 0.3 to 1.7 million entries for everything |
| **Stage 1** | about a day | the search tool, the measuring tool and the `ckrun` mends each took a few hours |
| **Stage 2** | about a day | the same, weaker |
| **Stage 3** | half a day to two and a half days | the last change of the lifted machine: some 2,500 lines in 3.5 hours, along existing patterns. New proofs taken as 3 to 10 times slower |
| **Stage 4** | **no basis before gate 2** | |

Times are running time of the agents, with checks and reviews.

## 8. Least sure of

1. Whether Contra's draw list and sound code close at all (gate 2).
2. The rule for a handler that interrupts itself (gates 1 and 3).
3. How many entries each place needs.
4. The cost of `till`: only its surroundings have been read.

## 9. Rules

- Fable reviews statements before any proof is built on them, and each piece of code before its commit.
- Words: PROVED only for what the checked binary accepts and `make check` covers. The prototype gives CHECKED-BY-TOOL at most.
- "Stage 1 has ended" is never weakened, and no stop is added, without a change in the theorem's text and in `NOTES.md`.
- Nothing leaves this machine.
