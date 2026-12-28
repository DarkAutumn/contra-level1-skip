# State

**The result (2026-12-28) is in `docs/report.md`; the verdicts in `proof/README.md`.** In one-player games of Contra (US), stage 1 can't end before the boss door is destroyed with no hit points left, up to the claim's limits: T3, CHECKED-BY-TOOL by a PROVED checker.

| Claim | Beginnings | Verdict | Where |
|---|---|---|---|
| T1 `proof/t1.claim` | power-on | twice, 87,683,007 checks, ratnes `c9e6c4ca` | `wt/share/maps/contra-t1/` |
| T1 | and a title | twice, 87,680,289, `8d2a0429` | `wt/share/maps/contra-t1-title/` |
| T2 `t2.claim`: hit points 0 | both | twice, 89,922,961, `8d2a0429`; controls `0578+X=01` and one row removed refused | `wt/share/maps/contra-t2/` |
| **T3 `t3.claim`: narrower exception** | both | twice, 106,470,624, `14986892`; controls `A6`, `9B`, `B5` refused, `BC` not (67 bytes has slack and is kept) | `wt/share/maps/contra-lag/`, the map is T2's |

- **The checked claims with a title** are the files in `proof/` with three lines more, `python3 nmi.py claim t3.claim` in `proof/pieces/` (first `mkpiece.py facts > sound.facts`): byte for byte the files in `wt/share/maps/` (TESTED for all three). Not in git: numbers read off the sound data.
- **ASSUMED:** E at a title, 25 bytes (`proof/pieces/flow.md`, section 3): READ and TESTED behind RESET and END, false behind a demo that ran out or while the game over tune plays.
- **The exception of T3:** an NMI handler begins at `C060` with S below `BD` and `$1B`=0, below `A7` unless `$1B`=81, or below `9C`. For T1 and T2: below `BD`, whatever `$1B` is.
- **ratnes:** branch `contra` = `lag` = `14986892` has the proved checker, `make check` green, once without any cache (225 actions), binary SHA-256 `319d866e...` (`wt/share/maps/contra-lag/spancheck-proved-14986892`; not in `wt/share/bin`, where `join.py` takes the newest). `patches/` is made from it. `gen` `60ec6942`: its `spangen` can't read a stop with S; merge `contra` into it before a new search.
- **One player and the depth (TESTED, no bound):** controller 1 only, normal pad, pad 2 at 00. Best 4 links, 27 bytes, S=`E1`, a lag handler at `D6` (`evidence/one-player/lag-27.pads`, equal on `ratnes`). T3 takes 56 bytes at least (27 bytes of a logic frame's own calls while `$1B` is 1, measured on five inputs and the same by the map), 62 with `$1B`=81, 64 for a new logic frame: 8 links or more. T1's and T2's exception takes 29.
  The reason once given for shallow lag handlers ("the deep calls are over before a lag NMI can come") is wrong: it can come in the middle of the enemies' part.
- **Can a bound be proved?** `WorkModel`, draft `wt/drafts/one-player-scenes.md`, section 11, not reviewed: in 125 logic frames in a row some choice of buttons ends in the window or over the frame's end (TESTED), so there's no argument "one frame in every N is out of reach" below that; chance limits the chains, no rule found in the code. **Left there by the user's decision (2026-12-28).**
- **`contra table`** reads today's `table.set`, reviewed by fable; nothing broken in some 5 million frames and 200,000 made-up states. `table.set` is the accepted T2 map's own table. Not run again: `without.py`, `risky.py`'s lists, `--seen`.
- **Commit hashes of this repository in the notes** speak of the history before it was flattened to one commit on 2026-12-28; branch `history`, not published. Not merged and not needed: `payload`, `writers`.

**README** is the user's own text, final and fact-checked on 2026-12-28; its point 4 is T3's exception. He writes, we check. **Published on 2026-12-28** as one commit, under MIT but for `crates/` and `patches/` (`DETAILS.md`).
- **The film** (recording, recreation with `$3B` changed, recreation): `https://youtu.be/cn5TkLCBpn8`, linked in README. Source: `video/glitch-comparison.mp4`, made by `wt/youtube/film.py` and `box.py` (neither in git).
- **Where things are:** worktrees of this repository in `wt/*`, those of `../ratnes` in `wt/ratnes-*`; maps, inputs and tools in `wt/share/`. `wt/ratnes` and `wt/rattle` are links, so that both kinds find their neighbours.
- **If folders move again:** `git worktree repair` in both repositories, the links in `wt/`, the path in `wt/bazelrc`; Bazel's outputs belong to the path (a new full build).

**The recording is the only evidence (the user, 2026-12-27).** The run is more than six years old. Nobody's memory counts as a fact, the runner's included, and there is nobody to ask: every statement has to cover all that the video leaves open, above all what was played before it.

**The recording** (`docs/proof-plan.md`, section 0; branch `video`): settled up to a last repeat of the search, reviewed twice by fable ("the claim holds").
- **TESTED, by `VideoReplay` and again by my own scripts (2026-12-27):** one input from power-on (`tools/video/inputs/game4.pads`, branch `video`; dot offset 2, get first 1) agrees with every picture of game 4 from the title (video frame 11303) to 14373, 3,071 in a row.
  The checked `ratnes` plays it with `$3B`=0 throughout, all RAM equal to our core's in 3,100 frames. At 14374 the recording stands still for one frame and the model doesn't.
  With `$3B` set to 01 before console frame 3098 and nothing else changed, all pictures from 14374 to 14700 agree too (landing, pit, death, STAGE 2). Set one frame earlier or later, exactly one picture is wrong.
  **This speaks of one input history and one start state, not yet of all.**
- **For watching: movies for Mesen** (`docs/video-replay.md`, section 9; the movies lie at the top of the repository, inputs `tools/video/inputs/{game4,whole}-mesen.pads`). TESTED: game 4 agrees with all 3,071 pictures, games 1 to 4 in one go with 13,978 of 14,374; RAM equal in Mesen 2.1.1 and MesenCE in every frame.
- READ/TESTED so far: the capsules are the entry `10 43 40 b4` of screen 9; the level's music stops while he is in the air, about 5 frames before he lands. `$3B` set from outside there gives the same sequence (TESTED on our core).
- TESTED on our core, 794 starts: after game over, END and Start almost nothing carries over that is read before it's written: `$0195/$0196` (about 10 cycles, once), `$1A`, `$22`, `$24`, the high score. S is the same each time.


**As of 2026-12-26 (`docs/first-report.md`):** With two players the wall can be skipped by buttons alone (`evidence/skip/`). The speedrun that started this had one player; what he saw follows from
"boss defeated" (`$3B`) being set too early, cause unknown. **Next, decided by the user:** a proof that the game's own code can't end stage 1 early, whatever the buttons, except after deeply nested frames.
The plan is `docs/proof-plan.md`. A small program like Contra comes first, with an early stop if it turns out unfeasible.

**Stage 2 of the proof has begun (2026-12-27): three pieces of the real Contra. No demo in any version of the theorem (the user's decision).** Stage 1's report: `docs/proof-stage-1.md`. State of 2026-12-27, 03:00:
- **PROVED,** in ratnes's branch `contra` (`9d4c383f`, full `make check` green): maps that are `Accepted` in the sense of `crates/lift/specs/Span.antt` give Contra's claim on the console model, in every CPU cycle, from the cartridge file on
  (`SpanWall.mapped-last-from-file`; for several maps that rely on each other `SpanSplit.mapped-parts-value`). It includes the rule for handlers that interrupt themselves (`SpanSound`) and the time lemma (`SpanClock`).
- **Out of date since 2026-12-28 (the checker's theorem is proved, see the top):** not proved that `spancheck` accepts only maps that are `Accepted`. The checker is a prototype (branch `span`, `85f37f5a`): CHECKED-BY-TOOL at most, reviewed twice, its proof build is red.
- **CHECKED-BY-TOOL:** both versions of the small program (`mini/`) have maps in two parts, accepted at L=`$A7`. Maps with SHA-256 in `wt/share/maps/`, claims and settings on branch `gen` (`tools/spangen/mini/`).
- **The broken limit:** about 75 hint lines by hand, 20 were planned. `SpanGenerator` is working on it with the small programs only (review: static pass over the code, facts at `BASE+X`, orders with a reach).
- **Blind test** (`wt/share/blind`, key in `wt/share/blind-key`): a planted bug found, a correct but suspicious program cleared.
- **The claim counts from `$C011` on:** leftover RAM may hold `$18`=6 for the first two frames (TESTED on our core).
- **Where the proof has to count cycles** (`docs/research/forced-nmis.md`): one extra NMI does harm only before ten instructions of the sound code (`$E4/$E5`). TESTED on our core, a what-if. 5,724 instructions had none, some of level 1's among them; reading covers those.
- Demo hazards: `docs/research/demo-hazards.md`. Two are ruled out by the bytes, the dragon's arm (level 3) is a real bug.
- Shared proof cache: `wt/bazelrc`.

**M0 is met.** The Rattle compiler is built from source, and `ratnes` (`make dev`) reproduces both `ckrun` traces.
`make test`: 2,473 tests, 159 skipped, one error. That one is a mistake in the test (`test_run_writes_state_and_key` calls
`harness.need` without the test case), which only shows when the test ROMs aren't fetched. **`make check` passes** in 19
minutes: 201 of 201 steps, the UNROM theorems (`Unrom`, `BankBound`, `BankLaunch`) in `//crates/lift` included. So those
theorems are PROVED here, given the trusted base (AnTT, Rattle's front end, the console specification).

**`ratnes` is the primary reference from now on.** `ckrun` is the quick check.

`ckrun` is mended (ratnes's branch `bugs`, `33a55315`, merged into `contra`), reviewed, and `bin/ckrun` is built from it: no known difference is left.

**Use the checked binary,** `../ratnes/bazel-bin/ratnes`, for every witness.

**Our own Contra core is done** (`crates/`, `3e892a0`; plan in `docs/core-plan.md`). Don't use anything older than `81b13fd`. TESTED, every byte of RAM in every frame: all 58 inputs (554,582 frames)
are equal on `ratnes`, and on Mesen with its rule for an NMI in a taken branch. The table with all counts is in `crates/UPSTREAM.md`.

What it can't tell us is in the report's list: `crates/UPSTREAM.md`, and "timing rules" below. For Contra, two things matter most:
- **The sample timer's first tick after power-on** isn't known. All 61 values tried on input 1 gave other RAM, by frame 142.
- **The late byte:** 16 of 44 inputs get there, and the RAM changes in all 16 if it is kept.

`w1.pads` and `w2.pads` in `crates/corpus` destroy the door and play on in level 2, with one player and two. `contra search` finds such inputs, `contra states` makes a library of 65 states.

**No `.nes` file is in git** (the user, 2026-12-28): test programs are fetched (`crates/core/fetch-test-roms.sh`), our own are made (`evidence/ckrun-bugs/programs.py`). The history before the flattening has some, so it must not be published.

## Pinned

| What | Version or hash |
|---|---|
| ratnes | `a9a27f961646adcd0bff1a8ce755232cd8376a13` |
| Rattle | `3237c1496bb7566637d2bacf51c67d8c984d4e56`, tarball checked by `tools/rattle-source.sh` |
| nes-contra-us | `687d651c021fd7020f10d05b970ccb62663c94bd` |
| `baserom.nes` | MD5 `7bdad8b4a7a56a634c9649d20bd3011b`, SHA-256 `26541a5550ee22deeb3d5484e4a96130219b58cff74d068fb1eb6567fa5e5519` |
| `contra.nes`, the user's dump | SHA-256 `1f4a9b3f04e2f828688512c0b83611a87c3fc1bd4f85ed91da1b19abc5816d73` |
| Rust, for AnTT | `nightly-2026-08-15`, rustc 1.99.0 (`d453bdd8f`) |
| `rattle` compiler | our bootstrap, just under 4 hours, stages 4 and 5 equal: SHA-256 `f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0`. The published prebuilt has the same hash |
| `ratnes`, proof-checked build | SHA-256 `752975ab44158ce7e728613772d0e11195ff7d06e6d39d5c6daab0e02f8944ef` |
| `liftcheck`, proof-checked build | SHA-256 `5356febc3f442d0181d3edc8bbb6b3a36d796c5fade01b348c346986bef0d4eb` |
| Bazel | 9.3.1, SHA-256 `7f775b54bbec487efaf0f49ccda1d2ed02cd34f582edfdd6aeeec76e39ef585c`, signed by key `71A1 D0EF CFEB 6281 FD04 37C9 3D59 19B4 4845 7EE0` |
| cc65 | AUR 2.19-1. Its tools print 2.18, and the AUR recipe's commit as theirs |

## Findings

- **TESTED:** the disassembly rebuilds `baserom.nes` byte for byte.
- **TESTED:** `contra.nes` and `baserom.nes` differ in four header bytes only (NES 2.0 against iNES).
- **ASSUMED:** the board has bus conflicts. `ratnes` takes them for submapper 0 too, and marks that UNPINNED.
- **TESTED, `ckrun` only:** `random.pads` starts a game: `$2C` goes 00 to 04 in frames 390-640. The first life is
  lost at frame 16515. `$30` and `$3B` never change in its 20,000 frames.
- **TESTED:** `ratnes` and `ckrun` have the same RAM in all 6,000 frames of `none.pads` and all 20,000 of `random.pads`.
- **Two bugs in `ckrun`** (`ratnes/tools/clocked/clocked.c`), found by our core. TESTED: `ratnes` disagrees with `ckrun` on
  both programs in `evidence/ckrun-bugs/`, and agrees with the mended copies there in every frame.
  1. If a `$2000`-`$2002` access is the first event after the dot that an odd frame leaves out, `plan()` isn't called
     again, and that frame's NMI is judged one dot late. 4 of 1,800 synthetic runs differ because of it. It never came
     up in 54 Contra runs.
  2. An NMI that rises while sample DMA holds the third cycle of a taken branch within a page is taken one instruction
     early. Seen in all six phases of a program made for it.
- **Six more errors in `ckrun`** around sample DMA, found by our core's synthetic programs: `evidence/ckrun-bugs/dma-six/`.
  - **One changes Contra's RAM:** a `$4015` write "stops" a sample that is already over, and the CPU loses cycles to a DMA
    nobody asked for. Our core had it too, so the two agreed, until `81b13fd`. TESTED: in corpus input 41
    (phase 1/1), `ratnes` differs from `ckrun` from frame 9179 on, and equals the mended copy in all 10,000 frames. Our author
    reports it once in 480,000 frames.
  - The other five haven't changed Contra's RAM so far. TESTED on `ratnes`: it equals the mended copy for four (B, D, E, F).
    For C our author reports that our core equals `ratnes` in all 400 frames of its program.
  - `all.c` there is a proof, not a finished mend. D and F cover only absolute addressing, B lacks a guard for reads of
    `$4016`/`$4017`, and an NMI in a taken branch with two DMAs is still wrong.
- **Timing rules that no source outside `ratnes`, `ckrun` and MesenCE supports** (fable's review of our sample timing; the
  table goes into `crates/UPSTREAM.md`). ASSUMED: the sample timer's first tick after power-on; what happens to a byte
  whose fetch ends after the sample was stopped (NESdev leans against our choice, and Contra reaches this in about 2 of
  432 restarts of a playing sample); one half of the load delay's rule; an NMI that rises during a sample DMA.
  - TESTED: no test ROM we have decides about the late byte; all pass with it kept and with it dropped. The core has it as
    a setting (`PowerOn::keeps_late_byte`), beside `late_chip`, `slow_load` and the first tick.
  - They matter for a **witness**: replay it under every variant, and say which it needs.
  - They can't harm the soundness of a proof on ratnes's lifted machine. **But the ungauged theorem (`BankBound.lower`) can't be
    used for Contra as it is:** once a sample has started, `dmc_active` stays set and ticks may follow each other with no gap
    (`crates/lift/specs/Machine.antt`), so NMIs nest without limit there. `docs/plan.md`, steps B and E3-E4.
- **Nested NMIs happen in plain play** (TESTED on our core, corpus; `ratnes` still to confirm). Two-player scenes of level 1 overrun a frame for up to 77 logic
  frames in a row, and random input hit the 23-cycle window once (c41, frame 8030, depth 1, harmless). They can be chained: `docs/nesting.md`.
- **The normal end of level 1** (TESTED): the six flags change 26 times, in the same order with one player and two. Beside the direct stores, `clear_memory_3` (`7:C483`) clears `$2C` and `$30` too;
  table 1.3 in `docs/research/survey-risky-code.md` leaves that out.
- A crowd of soldiers needs a scroll just before; seven is the most (slots 0-6). That is what makes frames long enough for chains.
- **THE WALL CAN BE SKIPPED, by buttons alone (TESTED, 2026-12-25).** `evidence/skip/skip-1.pads` and `skip-2.pads` go from power-on into play in level 2; the door is never created. Same on the proof-checked `ratnes`, on Mesen
  started in the same phase, and on our core. So the impossibility proof is dropped. `skip-2` presses no opposite directions. Limits: one power-on timing each; no real console tried; **no fable review** (the
  request was refused by a usage-policy filter). How it works: `evidence/skip/README.md`. The way there: `docs/deep-stack.md`, `docs/nesting.md`.
- After frame 600 the pads leave Start out. Otherwise the game can stay paused, and a long run tests nothing.

## Traces (`ckrun`, default phase)

| Pads | Frames | SHA-256 of the RAM trace |
|---|---|---|
| `none` | 6,000 | `3587bfe71df57cb14f170e9ea6331f0faeaa2407f679ffb279cf6e1a78e3fd8b` |
| `random` | 20,000 | `b7d41ed84c47fbc5780ab8f1db3082264eebc67ba2aded2d053c24514b65dbf7` |

## Milestones

| | State |
|---|---|
| M0 | Met: the ROM rebuilds identically, and `ckrun` and `ratnes` agree on 26,000 Contra frames |
| M1-M6 | Replaced by `docs/plan.md`, then by the new plan |

`docs/plan.md` was the plan until the two-player skip was found; its hunt is done and its proof was dropped.

Decided by the user: a proof about the game's code, not about faults of the hardware. The question is whether **working** hardware can do it.
