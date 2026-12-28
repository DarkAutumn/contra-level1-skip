# Working in this folder

We are deciding whether controller input alone can get past Contra (US) level 1 without destroying the boss
wall. `README.md` says what came of it, `docs/proof-plan.md` is the plan. `NOTES.md` is the state: what is
done, exact commits and hashes, and what is PROVED, CHECKED-BY-TOOL, TESTED or ASSUMED. Read them first,
**and `AGENTS.local.md` if it is there:** the rules of this machine and its owner. It isn't in git.

The agent keeps this file and `NOTES.md` current. When a command, path, rule or finding here turns out wrong,
fix it in the same piece of work.

## Review before every commit

**If you are not Fable, a `fable-reviewer` subagent has to review each finished chunk of code before it is
committed.** You and your subagents write; it reviews.

1. Finish the chunk and get its own checks green.
2. Spawn `fable-reviewer` once. Give it the base to diff against, what the change is meant to do, and which
   claims rest on it. It starts without our conversation.
3. Verify each finding yourself. Fix the real ones, and say why the others are wrong.
4. Rerun the checks, then commit. Review again only after very large follow-up changes.

**Research written for later use is reviewed too, before it goes into `docs/research/`.** Drafts live in `wt/drafts/`. The reviewer checks the
claims against the sources they name, since whoever reads the file months later will take them as facts. Each file says when it was reviewed
and at which commits.

Other documentation and notes don't need it. Proof statements, specs, checkers and analysis tools always do:
there a wrong statement is worse than a failed build.

## Layout

| Path | What | Ours to edit |
|---|---|---|
|`README.md`|Written by the owner, by hand. We check its facts and report; we don't edit it|no|
|`DETAILS.md`|What else belongs in a README: Mesen movies, layout, build, thanks, licences|yes|
|`contra.nes`| The user's dump, NES 2.0 header. Never change it | no |
| `nes-contra-us/` | Labelled disassembly. `baserom.nes` is the ROM that every run and claim uses | no |
| `crates/` | Our Contra-only NES core and its command line, `contra`. `crates/UPSTREAM.md` has the evidence for each rule | yes |
| `scripts/` | `compare.py`: the core against `ratnes`, Mesen or `ckrun` | yes |
| `evidence/` | Programs and inputs that show errors in other tools | yes |
| `bin/` | `bazel` (official 9.3.1) and `ckrun` | no |
| `traces/` | Inputs (`.pads`) and RAM traces | generated |
| `proof/` | Claims, table of facts, scripts that write the parts of the map | yes |
| `patches/` | Our changes to `ratnes`, for others. Made anew when its branch `contra` or `gen` changes | generated |
| `../ratnes/` | NES model, theorems, checker, search. It has its own `AGENTS.md`; see below | yes |
| `../rattle/` | Rattle and AnTT source, pinned. The compiler is `../rattle/rattle/build/rattle` | no |
| `wt/` | Not in git: worktrees of both repositories, tools, accepted maps (`wt/share/maps/`) | yes |

`contra/`, `ratnes/` and `rattle/` lie side by side: ratnes names `../rattle/rattle`, our scripts `../ratnes`. The two are shared with other
projects, so nothing of Contra's goes into their folders but by a branch of ratnes.

## Repositories

- **This folder**, branch `main`. It ignores the ROMs, traces, maps, `bin/`, `wt/` and what scripts read off the ROM.
- **`../ratnes/`**, from the commit in `NOTES.md`. Branch `bugs`: fixes for errors in ratnes and its tools, nothing else, so that
  they can go upstream one day. Branch `contra`: our work on its theorems and the checker, with `bugs` merged in. Branch `gen`: the search. Its `main`
  follows upstream. After taking in upstream changes, update the commit in `NOTES.md` and rerun the checks.
- **We may improve ratnes, its lifted machine, theorems and checkers included.** It is a side goal that ratnes ends up correct for
  Contra in everything this project uses, and no more than that (`docs/plan.md`, section 7). A change of the console specification needs hardware
  evidence. `make check` has to stay green.
- **Report nothing upstream:** no issue, no pull request. **Push nothing anywhere** unless the owner has said so for that push.

## Commands

From `../ratnes/`:

```sh
make dev  RATTLE=../rattle/rattle         # compiles, checks NO proof
make test RATTLE=../rattle/rattle         # tests of that build
make check BAZEL=../contra/bin/bazel      # checks every proof; the only evidence for one
make -C tools/clocked OUT=$PWD/../contra/bin  # ckrun
```

`bin/ckrun nes-contra-us/baserom.nes PADS [--watch LO-HI] [--reach BANK:ADDR] [--trace F] [--compare F]`

### The Contra core

```sh
cd crates && nice cargo test --offline                # needs nes-contra-us/baserom.nes, and core/fetch-test-roms.sh once
cd crates && nice cargo build --release --offline     # crates/target/release/contra; `contra help` lists everything
scripts/compare.py ratnes corpus                      # then: mesen corpus, ckrun corpus, ckrun clocked 300, ratnes programs 0-599
```

- `contra replay PADS`: `--trace`/`--compare` (`ckrun`'s format), `--watch LO-HI`, `--reach B:AAAA`, `--poke`/`--flip FRAME[.CYCLE]:ADDR...`,
  `--save FRAME FILE`, `--from FILE`. `contra instructions PADS --frames A-B` finds the cause of a difference.
- **Before you believe a finding,** run `contra consoles PADS --reach ...` (144 consoles) and `contra consoles PADS --ticks 1712 --reach ...`
  (every first tick of the sample timer). Report the console line and the `rare:` line with it, and say so if it rests on
  `LateByte`, `HeldInterrupt`, `ReadSprites`, `ReadVideo` or `ReadAudio`.
- After a change to the core's timing, run all five comparisons and check the counts against `UPSTREAM.md`.
- **`ratnes` is the reference and Mesen the independent witness.** Agreement with `ckrun` alone proves little: it has eight known
  errors, and our core once shared one of them through two code reviews.
- `contra corpus ... --update` only after `ratnes` has run the new inputs.

The compiler comes from `../rattle/rattle/bootstrap.sh`, which takes hours. Don't delete `../rattle/rattle/build/`.

A `make check` that is to count as evidence runs on a commit in a worktree that nobody edits: `wt/ratnes-check`, `git checkout --detach COMMIT` there. In a shared worktree
it reads half-finished files (it happened on 2026-12-27).

### Where ratnes's own AGENTS.md doesn't apply

It is written for the author's setup. Follow its rules on code shape, proofs and hardware sources, but here:

- We do compile locally, with the commands above.
- **Never run `tools/prove.sh`:** it publishes the tree to a public branch.
- Never run `tools/builder.sh`: it uses the author's remote machine.
- **Never run `tools/preview-toolchain.sh`:** it downloads a stranger's compiler binary.

## Rules

- Never commit, upload or paste a ROM or anything made from its bytes. That includes traces, savestates,
  extracted assets, maps, and parts of maps that hold values read off it. **No `.nes` file and no video is in git at all**, also not ones that may be:
  scripts fetch them or make them.
- Never weaken a theorem or test, add an axiom, or use `#[partial]` to get a pass.
- Fuzzing, `ckrun`, `writers` and `make dev` give evidence, never proof. Label each claim accordingly.
- Take addresses from `nes-contra-us/contra.dbg` or the source, never from memory.
- A witness counts only when it replays on `ratnes` with the unchanged ROM.
- Leave the system's `bazel` package alone; use `bin/bazel`.

## Subagents

- They start without context: give each one its files, the facts it needs from `NOTES.md`, and what counts as done.
- One owner per file. Good slices: one obligation (O1-O9), one tool, one crate.
- Their claims are unverified until you have checked them. A claim that an obligation is closed needs its
  evidence: the store, its bound, and why it holds.
