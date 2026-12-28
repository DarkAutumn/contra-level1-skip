# Master plan: can Contra's level 1 boss wall be skipped?

`docs/original-plan.md` holds the background: how the technique works, the code that matters, the statement, the rules. This file
says what we do, in which order, and when a step counts as done. `NOTES.md` holds the state. Where the two plans differ,
this one is newer. Facts marked [scout] come from two read-only surveys (2026-12-25) and are by reading; INFERENCE is marked.

## 1. The question, in two passes

> Can controller input make Contra (US) reach level 2 without the level 1 boss wall being destroyed?

| | Start | Inputs | Answers |
|---|---|---|---|
| **Pass 1** | RAM all zero, no RESET | any buttons on both pads, every CPU cycle | "Can it happen in an emulator?" |
| **Pass 2** | any RAM, RESET at any time | the same | "Can it happen on working hardware?" |

Pass 1 comes first because ratnes's launch theorem already has exactly its assumptions, and because pass 2 reuses all of it: only
the start changes. Both cover every power-on phase and chip revision that ratnes models. Which malfunction caused the skip in the recording isn't
our subject.

**"Destroyed" means:** the HP of the plated door (type `$11`, created by level 1's own data) reached 0 in the collision code, and that code set its routine 3.
How the HP got there doesn't matter (bullets, barrier, falcon), though level 1 offers only bullets.

### The statement, in prose

> **Claim.** From power-on, no input leads to a state past level 1 unless the door of level 1 was destroyed before.

- **Past level 1:** `$1C=00` and either `$18=05` with `$30` not 0, or `$18=06`. So a jump to level 3 or to the ending counts too. The checker's goals are
  conjunctions, so these are five goals over one invariant: one for each of bits 0 to 3 of `$30`, one for `$18=06`.
- **Scope in time:** up to the first destruction of the door. That is what the video is about, and what the proof covers.
- **After a destruction** there are two more ways to stand before the wall again: the door dies while the game is already being lost (`$2C=0A`), which clears `$3B`, and
  CONTINUE restarts level 1; or a whole game is won or lost later and a new one begins. **Lemma C** (wanted, not required): after the first of these the state is
  again covered by the invariant. The second needs levels 2 to 8 in the invariant and is **out of the proof's scope**; the report says so. The hunt looks at both.

**How a run is cut at the destruction: the trap image.** An analysis-only copy of the ROM in which `boss_defeated_routine` (`$E740`) starts with a jump to code in bank 7's unused bytes.
That code stores a mark in `$3B` that the game never puts there (`$40`), the slot number, and loops.

- **Lemma B:** the trap image never reaches one of the five goals.
- **Lemma A:** when the trap image sets the mark, the slot is the door's, with type `$11` and HP 0. It is a goal on RAM too, so no theorem about the program counter is needed.
- **Image step:** the original and the trap image agree cycle for cycle until the first bus read of a changed ROM byte, as opcode, operand or data, at either
  address (bank 7 can also be mapped at `$8000`). Prove that the first such read is the opcode fetch at `$E740`.
- What the game does after a destruction isn't in the invariant, and neither is the crash that Lead 2 may cause there.

**Controls:** A2's winning input must meet the goal on the original ROM and the mark, not the goal, on the trap image. The final checker must refuse the
certificate for the original ROM. Never use the trap image for a witness.

## 2. What we know that shapes the plan

1. **The state machine in section 4 of the old plan is right** [scout, line by line]. In level 1 nothing advances on the player's
   position, only on `$3B` or `$2C`.
2. **Every zero page indexed store has an index that its own code bounds** [scout]. One gap in the old plan: a store near `$07C0` can reach the
   zero page through the RAM mirror at `$0800`.
3. **Lead 1, nested NMIs.** The handler clears `$1B` and then needs about 23 cycles to pull its registers and return (`bank7.asm:338-349`). An NMI in that window starts a
   whole new frame of game logic on top of the old one, and 3 to 7 bytes stay on the stack. **No code bounds this.**
   - It happens again only if the new frame's work also ends in the window: one frame later, or k+1 frames later if it overruns and takes k lag NMIs.
   - `$0197-$01FF` is reserved for the stack. INFERENCE: about seven nestings in a row reach `$0196`. Below `$0182` the sound code writes into the suspended return addresses
     in every frame, so harm begins long before the stack wraps.
   - INFERENCE: input shifts the work of a frame by some hundred cycles. So where a scene keeps the work close to one frame, a
     search over inputs may hit the window again and again. Random play would never show that.
   - A frame whose work is shorter than a frame can't nest. So the first question is a number: **how close does the work ever come to a whole frame?**
4. **Lead 2, a bank race.** `init_APU_channels` uses `load_bank_1` without the guard that `play_sound` has (`bank7.asm:527`). A lag NMI at the wrong moment leaves bank 1
   mapped, and the next enemy's code pointer is read from sound data. In level 1 the harmful caller runs when the door is destroyed, too late
   for a skip by itself.
5. **Lead 3, a slot of type `$13` or more** in level 1 reads another level's table, which also leads to `boss_defeated_routine`. No writer was found.
6. **The formal starting point has to change.** Checked in `crates/lift/specs/Machine.antt`: once `$4015` has started a sample, `dmc_active` stays set and
   `until_tick` is 0 after every step. Ticks and NMIs may then follow each other without an instruction between them. INFERENCE: the stack
   wraps, `SafeAt` fails, and `BankClause` is false for Contra. The gauges that bound ticks (`clock`, `prompt`, `snug`) need a silent sample
   channel, and so does every contract book.
7. "Never" is within reach otherwise: the theorem behind `--joint` has no frame bound, and a contract without exits is an inductive
   invariant [scout].

**So the stack depth (O7) is a question of timing, and it is the crux of both the hunt and the proof.** It gets its own step, early.

### What has changed since (2026-12-25, evening)

- **Lead 1 is the main line, and the hunt goes before the proof.** Buttons alone nest NMIs 16 deep and leave 89 bytes on the stack. At exactly 105 bytes on the bridge there is a way into level 2
  with the door alive; the last nestings of it are still made up (`NOTES.md`). A witness needs a chain with 105 bytes in a frame whose sprite scratch bytes `$02-$0B` are the right code. Todo items W2 to W5.
- **"Safe at any depth" is false,** so the claim can't be proved without a condition on the stack. If no witness comes, what can be proved is: past level 1 only after the door's destruction **or after S has been
  below X**. `docs/research/checker-design.md` has the statement, X, and the checker for it.
- **E2 changes:** the cut theorem `till` (before the first moment at which K holds, the goal isn't met, about the original ROM) takes the place of the trap image's image step.
  The invariant must cover the demos, which play levels 1 to 3; level 2's boss also reaches `$E740`.
- **Lemma A must exclude every enemy type from `$13` up, and types `$09` and `$0D`** (with routine 10 they land on `$EAEA`, past `$E740`). No writer in level 1 makes them.
- **T is closed for level 1 play, given an intact stack:** no NMI falls into the handler's head, a sound call or a lag handler (at least 9,500 cycles of room; a script, not a proof).
- **Everything in `docs/research/` that closes a row holds only for an intact stack.**

## 3. Pass 1

### A. The normal path

| Step | Work | Done when |
|---|---|---|
| A1 | `contra search`: plays from saved states with the fast core on all threads. A beam over short random button runs, scored by screen and scroll (`$64`, `$65`, `$FD`), then by the door's HP; deaths and pauses are cut. The 30 lives code is allowed | it reaches the wall from power-on by itself |
| A2 | Find an input that destroys the door and goes on into play in level 2. One player and two players | two `.pads` files, seeds and command in the repository |
| A3 | Replay on the proof-checked `ratnes` and on Mesen | equal in every byte of every frame, as `compare.py` requires |
| A4 | `--watch` on `$18 $1C $2C $2D $30 $3B`, against the scouts' table of direct stores | every write is in the table, and every step of the path is seen; otherwise the table is corrected |
| A5 | Library of saved states: before the wall, at the wall with each part alive or dead, around deaths, heavy lag, both player counts | each state has its input, so it can be made again. States stay out of git |

A2 also gives the corpus what it lacks: the boss, the end sequence and level 2.

### B. The crux: how deep can NMIs nest?

This comes before the long static analysis, because a yes would change everything after it.

| Step | Work | Done when |
|---|---|---|
| B1 | A hook in the core that gives for every logic frame its **slack**: cycles from `sta $1B` to the next NMI's edge, lag NMIs counted. Also nesting depth and lowest stack pointer | a histogram over the corpus and A5's states, by scene |
| B2 | From bytes and `contra.dbg`: the window's cycles, what stays on the stack at each of its seven boundaries, what lies at each depth | checked by forcing the NMI to each boundary (a test only, never a witness). The same for Lead 2: a lag NMI at each instruction of `init_APU_channels` |
| B3 | **Search for the least slack and the longest work:** over inputs of both pads from heavy scenes, for one frame, then for chains of frames that end in the window | the least slack found, the longest run of frames whose work exceeds a frame, the longest chain; each with its input, the number of tries, and a replay on `ratnes` |
| B4 | A bound from the code: worst case of a frame's work in level 1, by adding up the loops over enemies, bullets, players and sound | a number with its derivation, compared with B3's |

**First numbers (2026-12-25, our core, 400,415 logic frames of level 1 play in the corpus):** the work of a frame has median 15,136 cycles, and a maximum of 39,434, where a frame
is 29,780.5. 194 frames took a lag NMI, 190 of them with two players. In input c41, 77 logic frames in a row were longer than a frame. **The window was hit once by random
play** (c41, frame 8030, depth 1, harmless). So the first outcome below is ruled out, and B3's search for chains comes before everything else.

**Depth 3 has since been reached by buttons alone,** confirmed on `ratnes`. The chance of going one deeper was 0.16 to 0.34 for each state tried, so B3 goes on with a wider search.

**Gate 1 needs TESTED numbers,** not an argument. Three outcomes:
- *Play frames stay well below a frame:* nesting can't happen there. That is also what the proof needs, with B4 as its target number.
- *They exceed it, but no chain grows:* nesting stays a hunt (D3), and E must bound the number of long frames in a row.
- *A chain reaches live data:* stop and ask what those bytes control, and whether they lead to `$3B`, `$2C`, `$30` or a wild jump.

### C. Every way to the flags

| Step | Work | Done when |
|---|---|---|
| C1 | `tools/writers`: mapper 2. Places to extend are listed by the scout (`image.py:75, 88`, `engine.py:594, 596, 1106, 1119`, `writers.py:57`). A bank store has bus conflicts and a variable Y | tests on synthetic UNROM images pass, the old ones too: a bank store with variable Y, a switch inside the handler, a restore from `$07EC`, and a planted store that has to be reported |
| C2 | Run it on Contra. Compare with every recorded run | no store and no place that ran is missing. Each STOP and TAKEN is listed with why it holds |
| C3 | The table of all stores that can reach `$18 $1C $2C $2D $30 $3B`, the RAM mirror included | O1, O2, O3 each CLOSED or OPEN. CLOSED needs the tool's basis and a second reading by hand, from bytes and `contra.dbg`, not from the disassembly's comments |
| C4 | O4 to O6, O9: `$21`'s bound, all dispatches, all bank switches, Lead 2 | the same |
| C5 | O8: the lag handler's writes against what the interrupted code holds, for every place it can interrupt | the same |
| C6 | Lemma A: every way to `$E740`, with type, routine and HP of its slot, and every read of the changed bytes | the same |
| C7 | `docs/obligations.md`: one table, one row for each obligation: claim, evidence, assumptions, state | reviewed by fable |

`tools/writers` is untrusted, and two of its assumptions matter here: no store changes a return address, and the handler isn't
interrupted in its first 64 instructions. Both rest on B.

### D. Hunt

| Step | Work | Done when |
|---|---|---|
| D1 | Alarms in the core: `$3B` or `$2C` changed with the door alive; an instruction outside the places known from C2; stack below B's bound; `$21` above C4's bound; a slot type or routine outside C6's set; an outside access | each alarm fires on a planted fault and stays silent on the corpus |
| D2 | Fuzzer over A5's states: mutated button runs, both pads, kept when they reach new places, new slot states, more lag or more depth | runs unattended, reports with an input, repeatable from its seed |
| D3 | Directed attacks on each OPEN row and on Leads 1 to 3 | row closed, or an alarm |
| D4 | Long campaign | at least 10^10 frames, or a day of the whole machine; no new place in the last quarter; the share of frames in each kind of state (play, wall, dying, lag, paused) is reported; and the same fuzzer finds a rare skip planted in a test ROM |
| D5 | Each alarm replayed on `ratnes`, then under `contra consoles` and all first ticks | witness, or cause explained |

**A witness counts** when the unchanged ROM reaches level 2 on the proof-checked `ratnes` with the door never destroyed. It is reported with the console settings
it needs. If it needs special ones, we then look for one that doesn't.

**Speed:** the core runs at about 5,000 to 10,000 frames/s a thread. Speed work only if D4 is too slow, and then under unchanged digests.

**Gate 2.** Witness: write it up, and pass 1 is answered. None: C's table is the seed of the invariant. D4 runs in the background and doesn't hold up E.

### E. Proof

Open research. Each step has a way to fail early and cheaply.

**We may improve ratnes, and don't have to take it as it is** (decided by the user). So where its lifted machine or its checker is the obstacle, prefer
the clean change to a detour. For E3 that can mean a better lifted machine: one that follows the sample channel closely enough to keep a real tick
gap, in place of the sticky `dmc_active`. The limits: the console specification changes only with hardware evidence, no theorem gets weaker, no axiom,
no `#[partial]`, and `make check` stays green. The work goes to the branch `contra`, errors of ratnes to `bugs`.

| Step | Work | Done when | If it fails |
|---|---|---|---|
| E1 | Look upstream now and then weekly: a banked checker, a gauge that works with samples, mapper 2 in `writers`. Take changes in only on a decision, then rerun all comparisons | noted in `NOTES.md` | |
| E2 | **The statement in AnTT:** the trap image, the five goals, Lemma A's goal, the image step | it compiles; the controls of section 1 hold; toy instances shown true and false; reviewed before any proof | |
| E3 | **A tick gap that survives samples.** The smallest change of the lifted machine: `until_tick` counts down also while a sample plays (three places in `Machine.antt`), with a gap that is a parameter below 29,780 minus the cycles S that sample DMA can steal in a frame. The sticky flag stays for the pads. The new lemma is S. INFERENCE: S is about 300. **A spike comes first:** can S be proved from the console specification as it stands? | proved, `make check` green, and the gap is above B4's number | without it nothing formal works: pass 1 ends as "partial" |
| E4 | **Nesting inside the checker.** "Play frames are short" is false (B). So either the stack stays harmless at every depth that a chain can reach, or the lifted machine needs exact enough frame timing to bound a chain. To be designed after B3. In both cases the **frame contract**: from `nmi_start` with `$1B=0` and enough stack, the handler keeps the invariant and writes nothing above its own part of the stack. So nesting costs no extra rows | worked out on a toy with B's numbers | only if play has long runs of long frames: an upper bound on the tick's time too |
| E5 | Checker on a toy UNROM program with a bank switch in the handler, a nested NMI and a playing sample. Choose on paper between extending the joint books and a small new checker for invariants, then build one | accepts true certificates; rejects false ones that are wrong for one reason each (missing NMI successor, wrong bank after a store, stack below the bound, a changed byte read at `$8000`) | the other design |
| E6 | Soundness of the checker, and "closed invariant gives the clause for every d" | proved, `make check` green, no axiom, no `#[partial]` | |
| E7 | Generator for Contra's invariant, seeded by C. Lemma B and the image step. The worst case of a frame's work is probably its largest part | the checker accepts, and refuses the same certificate for the original ROM | rows that don't close go back to C and D as suspects |
| E8 | Lemma A; then Lemma C | accepted | A open: "partial". C open: a named limit |
| E9 | Final run of the checked tools, with and without bus conflicts. Report of pass 1: theorem, ROM hash, scope in time, trusted base (AnTT, Rattle's front end, the console specification, `liftcheck`'s unproved host program) | the report | |

**E3's spike (2026-12-25): it can be had.** Restarting samples in a loop steals a third of all cycles (TESTED on `ratnes`), so there is no small S for every program. With 4 cycles
charged to each instruction that starts a sample, sample DMA steals at most 305 more in a frame. The core lemma is written (`R1Toll`, `R1Levy` on branch `tick-gap`; accepted by the
local prover, `make check` still to run). The new machine sets the gap to 28,400 at a tick.

**Gate 3, after E5:** a frank estimate of rows and work, given to the user before E6 starts. Mario's level 1-1 is still open upstream after much hand work,
without banks or nested NMIs.

## 4. Pass 2

It is more than another start: RESET is an event that can come at every instruction, and on a console whose PPU isn't reset (top loader) an NMI can run a whole logic frame
on old RAM before the reset code turns NMIs off (`bank7.asm:228-237`). To avoid doing things twice, **pass 1 already does this:**

- Every table and certificate treats the 96 uncleared bytes (`$01C0-$01FF`, `$07E0-$07FF`) and the first bank as unknown, wherever that costs little.
- E3's change of the lifted machine also gives its power-on a RAM parameter, so that the 61 files that name it are proved again only once.
- Frame contracts hold for a range of stack pointers.

**Early finding (2026-12-25, TESTED on `ratnes` from one state, not reviewed):** with a PPU that keeps running through RESET, each RESET costs the stack three bytes, and old game frames go on running. 32 RESETs
in a row jammed the CPU. With the front loader's wiring the game just boots. So pass 2 is split: **2a** any RAM at power-on; **2b** RESET on a front loader; **2c** RESET on a top loader, if
the user counts it, with a limit on how fast RESET may be repeated.

Then, in pass 2:

1. Core: any RAM at power-on, RESET at any cycle, compared with `ratnes` (which models RESET) and Mesen.
2. What a RESET leaves: bank, registers, PPU and APU state. Decide whether a top loader counts as a US console (proposal: yes).
3. B, C and D again, for what the new starts add.
4. The launch theorem with any RAM, then a start after RESET: "from any state, RESET leads into the family that the invariant covers". Don't change
   `LegalInput`; more than 100 proof files use it.
5. The certificates again with an unknown first RAM. Report of pass 2.

## 5. How we work

- **Order.** At once: A, B1 and B2 (on the corpus first), C1, and E3's spike, because it is the step that can end the proof route. E2 as soon as A2 exists. D needs A5, B and C2.
  E4 needs B's numbers.
- **Each chunk of code** gets its own subagent, its own checks, then fable's review, then a commit, as `AGENTS.md` says. The parent reruns the checks.
- **Reviews of claims, not only of code:** B4, C7, E2 and every CLOSED row are reviewed too.
- **Two witnesses.** A result of our core counts after `ratnes` agrees. A bound found by a tool counts as CLOSED only after a second reading by hand.
- **Failure is recorded:** a dead end gets a line in `NOTES.md` with the reason.
- The todo list mirrors these steps.

## 6. Main risks

| Risk | Answer |
|---|---|
| Deep nesting is reachable in principle and can't be excluded by proof | B early; then either it leads to a witness, or the invariant must cover deep stacks |
| E3 or E4 can't be proved | found before the expensive steps; "partial" with a named gap |
| The invariant is too large for the checker | toy first, estimate at Gate 3; split at bank and routine contracts |
| Untrusted tools agree in the same error | three replayers; planted faults for every alarm; reading by hand |
| The hunt finds nothing and that is taken for proof | labels; only E closes the question |
| Unknown console settings change a witness | replay under every setting |

## 7. Side work

- `ratnes`, branch `bugs`: `ckrun`'s eight errors, each with a test. Then `bin/ckrun` is rebuilt and the lists of known differences go away.
- **Side goal, set by the user: ratnes is correct for Contra** in everything this project uses. It goes along with the steps above and isn't a project of
  its own. What that covers, and when it is met:

  | Part of ratnes | Met when |
  |---|---|
  | The console | equal to our core and Mesen on every Contra input we make, the boss and level 2 included; each difference explained by an outside source and mended on the side that is wrong |
  | `tools/clocked` | the eight errors mended, with tests |
  | `tools/writers` | runs on Contra (C1, C2) |
  | Lifted machine and launch theorem | fit a UNROM game that plays samples (E3, E4), later any RAM and RESET (pass 2) |
  | `liftcheck` | accepts certificates for UNROM (E5, E6) |
  | Its docs | say what now holds for Contra |

  **State on 2026-12-25, after the witness.** With the impossibility proof gone, the project no longer uses `writers` and `liftcheck` on Contra, so those parts stop where they are:

  | Part of ratnes | State |
  |---|---|
  | The console | met: 58 of 58 inputs equal to our core, and to Mesen but for one known rule (N1); honest wins, level 2 and the witness included |
  | `tools/clocked` | met: `33a55315` |
  | `tools/writers` | **not met:** mapper 2 works and is tested, but no round over all of Contra has ended (`writers` branch, `analysis/writers/README.md`) |
  | Lifted machine and launch theorem | met but for RESET: samples and any power-on RAM for UNROM, PROVED, `95ef38d0` |
  | `liftcheck` | **not met:** it doesn't accept certificates for UNROM and doesn't use the new tick gap |
  | Its docs | met for the parts above that are met; they name the open ones |

  Not covered: other games and boards, PAL, tools we don't use, and sound or picture details that can't reach Contra's RAM.
- Nothing is reported upstream before our work is finished.
- Licences of the test ROMs before anything is published.

## 8. Review

Reviewed on 2026-12-25 by fable (`anthropic/claude-fable-5-2:medium`): "ship after fixes". All findings were accepted. The main ones: the scope in time and the breadth of
the goal (section 1); the trap image in place of a changed operand; slack as the number that B has to deliver; the smallest change of the lifted machine in place of a
gauge; frame contracts; controls for the checker and the fuzzer; what pass 1 does for pass 2. **Kept against its advice:** the repair of `ckrun`, because the user asked for it.
