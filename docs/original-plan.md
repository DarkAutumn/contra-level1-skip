# Contra level 1: can the boss wall be skipped? A ratnes proof project

Handoff for a local coding agent. Host: Arch Linux, zsh, x86-64. Everything lives in subfolders of
this folder; the Contra (US) ROM is `contra.nes`. Progress is in `NOTES.md`.

Everything marked **[source]** was read in the two repositories at the commits below. **[plan]** is a
proposal that nobody has carried out. ratnes changes hourly, so re-check anything marked [source]
after a `git pull`.

| Repo | Commit read | Role |
|---|---|---|
| `github.com/mikolalysenko/ratnes` | `a9a27f961646adcd0bff1a8ce755232cd8376a13` (2026-12-25) | The console model, the theorems, the analysis tools |
| `github.com/anthropics/rattle` | `3237c1496bb7566637d2bacf51c67d8c984d4e56` (pinned by ratnes) | The language, compiler and proof assistant (AnTT) |
| `github.com/vermiceli/nes-contra-us` | `687d651c021fd7020f10d05b970ccb62663c94bd` | Labels, and a byte-identical rebuild of the ROM |

## 1. Goal

Decide this, for the US cartridge from power-on:

> Can any controller input reach level 2 without the level 1 boss wall being destroyed by the
> game's normal door-destroyed path?

We do **not** need a complete run, a fast run, or a frame-count bound. There are three acceptable results:

1. **Witness.** A movie that does it, replayed on `ratnes`. The skip is a real software bug.
2. **Proof.** A machine-checked invariant that no input does it. Given the model's assumptions, the runner's
   2014 skip was then not caused by the game's code.
3. **Partial.** A written list of exactly which obligations remain open.

Never report result 2 from testing, fuzzing, or an untrusted tool. Label every claim
PROVED, CHECKED-BY-TOOL (untrusted), TESTED or ASSUMED.

## 2. How the technique works

1. **Model.** `ratnes` is an NES written in Rattle. Its behaviour is tied by proof to a formal console
   specification, with hardware uncertainty as explicit parameters.
2. **Reduce.** The console is too big to reason about, so a smaller "lifted machine" keeps only what the
   game's code can see: CPU registers, 2 KB of RAM, NMIs, arbitrary pad bytes. A theorem says every
   console run is covered by a lifted run. So "never happens on the lifted machine" implies
   "never happens on the console".
3. **Find an invariant.** An untrusted program proposes, for each code address, a set of possible RAM and
   register values. ratnes calls the file a *certificate* or *book*.
4. **Check it.** A small *proved* checker confirms the start state is in the set, and that every
   instruction and interrupt leads from the set back into the set. If no state in the set satisfies the
   goal, the goal is unreachable.

Mario's warps came from search plus exact replay, not from step 4. Step 4 is for impossibility claims,
which is what a negative answer here needs.

## 3. What bank switching blocks

Contra is mapper 2 (UNROM): eight 16 KB banks, one switchable at `$8000`, the last fixed at `$C000`.

| Piece | Contra today | Evidence [source] |
|---|---|---|
| `ratnes` emulator | Works | `crates/cart/src/board/uxrom.rt` |
| `tools/clocked` (`ckrun`), fast replay | Works; matched `ratnes` on 25,000 Contra frames | `docs/second-game.md` |
| Reduction theorem, console to lifted machine | **Proved for UNROM**, merged 24-25 December | `crates/lift/proofs/{Unrom,BankBound,BankLaunch}.antt` |
| `liftcheck`, the certificate checker | **Rejects it: mapper 0 only** | `validate_nrom_ntsc_rom` in `tools/liftcheck/src/main.rt` |
| `tools/writers`, lists every store in a game | **Rejects it: mappers 0 and 1 only** (confirmed by running it) | `tools/writers/image.py` |
| `tools/banked` (`fuzz`, `walk`, `layers`) | NROM and MMC1 only | `docs/second-game.md` |

So the hard mathematics exists and the program that would use it does not. The docs say so:
`BankClause`, which states what a certificate must show, "is not decided by any program yet".

### Two traps

- **Contra plays DPCM samples** (`play_dpcm_sample`, `src/bank1.asm`). The tighter timing theorems
  (`clocked`, `prompted`, `BankTight.tightened`) require a silent sample channel. Upstream recommends
  `tightened` for games, but it does not fit Contra as it stands. **Start from the ungauged
  `BankBound.lower` / `unrom-from-file`.** It lets NMIs arrive more freely than hardware does, which is
  sound for "never happens" but can produce false alarms.
- **The theorems are stated for a bound `d`** ("not within d frames"). "Never" means proving
  `BankClause` for every `d`, that is, an inductive invariant with no frame counter in it.

`unrom-from-file` also assumes NTSC, RAM zero at power-on, and `safe_instr` at every step: PC in
`$8000-$FFFD`, interrupt-disable flag set, no `BRK`, no read-modify-write on `$4016`. Contra executes
`sei` at reset, but these are obligations to discharge, not facts to assume.

## 4. The Contra code that matters [source]

| Address | Label | Meaning |
|---|---|---|
| `$18` | `GAME_ROUTINE_INDEX` | 05 = in a game |
| `$1B` | `NMI_CHECK` | Non-zero while a frame's work is unfinished |
| `$1C` | `DEMO_MODE` | Demos cycle through levels 1-3, so they set `$30` too |
| `$21` | `GRAPHICS_BUFFER_OFFSET` | Write offset into `$0700` |
| `$2A/$2B` | `DELAY_TIME_LOW/HIGH_BYTE` | Delay used by routine 08 |
| `$2C` | `LEVEL_ROUTINE_INDEX` | 04 = playing |
| `$2D` | `END_LEVEL_ROUTINE_INDEX` | Step of the end-of-level sequence |
| `$30` | `CURRENT_LEVEL` | 0 = level 1, 1 = level 2 |
| `$3B` | `BOSS_DEFEATED_FLAG` | The flag everything hangs on |
| `$04B8`, `$0528` | `ENEMY_ROUTINE`, `ENEMY_TYPE` | Per-slot arrays |

### The intended path

    plated door (enemy type 11 hex) destroyed
      -> boss_defeated_routine ($E740, bank 7)
      -> level_boss_defeated: $2A = FF, $3B = 01
    level_routine_04 sees $3B != 0  -> $2C = 08
    level_routine_08 waits          -> $2C = 09
    level_routine_09, sequences 00-02 -> $3B = 81, then 02, then $2C = 05
    level_routine_05: if $3B != 0, INC $30 -> level 2
                      if $3B == 0, GAME OVER

### Every direct write to $3B

| Where | Value | When |
|---|---|---|
| `bank7.asm:3070` | 0 | `level_routine_00`, level init |
| `bank7.asm:3228` | 0 | `set_to_level_routine_05`, game over |
| `bank7.asm:8389` | 01 | `level_boss_defeated`. **The only one that can start a level end** |
| `bank3.asm:1270`, `1539` | 81, 02 | Inside the end sequence, already in routine 09 |

`level_boss_defeated` has four call sites: `bank7.asm:7569` (`boss_defeated_routine`, the level 1 path)
and `bank0.asm:7029, 7793, 10485` (other bosses).

### Corrections to the earlier research report

- It said a flip of `$2C` from 04 to 05 would advance the level. It would not: `level_routine_05` checks
  `$3B` and shows GAME OVER when it is zero.
- `$2C = 08` with `$3B = 0` does advance, because the end sequence sets `$3B` itself. That agrees with
  the community's finding. 04 to 08 is two bit flips; any single flip in `$3B` starts the same path.
- It said the nested-NMI theory was the most promising software cause. The code makes it narrower: when
  an NMI interrupts unfinished work, the handler sees `$1B != 0`, runs only sound and scroll code,
  restores the bank and returns. It does not run game logic.

## 5. The statement to prove [plan]

A RAM-only goal cannot say "the boss was not destroyed", because `$30 = 1` is also reached normally.
Split the claim in two.

**Lemma A, the front door.** In level 1, `level_boss_defeated` runs only when called from
`boss_defeated_routine`, for an enemy slot of type `11` hex that got there through the normal
door-destroyed transition. This covers corrupted enemy types, routine indexes and pointers.

**Lemma B, no other way in.** Make an *analysis-only* image in which the operand of `lda #$01` in
`level_boss_defeated` is `00`, so destroying the wall never sets the flag. Prove that this image never
reaches

    $18 = 05  and  $1C = 00  and  $2C = 04  and  $30 = 01

Any original run that never executes that instruction is also a run of the changed image, **provided
the changed byte is never read as data**. Prove that side condition too.

A and B together answer the question. **B alone does not**: the changed image hides a glitch that
reaches `level_boss_defeated` by a wrong route, which would be a genuine skip. Keep the changed image
out of every replay and witness claim.

### Obligations for the invariant

| # | Obligation | Notes |
|---|---|---|
| O1 | No indexed store hits `$2C`, `$2D`, `$30` or `$3B` unintentionally | 229 zero-page-based and about 1,400 other indexed store sites (regex count over the source) |
| O2 | Clears that sweep `$2C-$3B` run only where intended | `clear_memory_3` starts at `$28`; `clear_memory_starting_at_x` is called with `$40` in routine 05 |
| O3 | The three `sta (zp),y` stores have bounded pointers | `bank7.asm:448, 1223, 2981` |
| O4 | `$0700` graphics buffer writes stay in bounds | Mario's glitch was a display-buffer overflow |
| O5 | All five `jmp (zp)` targets are known | `bank7:1933, 7410`, `bank1:543, 930`, `bank6:1299` |
| O6 | Table indexes stay in range | `run_routine_from_tbl_below` has no bounds check |
| O7 | Stack depth is bounded | NMIs nest. Check the gap between `sta NMI_CHECK` (0) and `rti`, where a full handler can start again |
| O8 | The re-entrant handler cannot disturb interrupted work | It must preserve `$00-$0F` and `PREVIOUS_ROM_BANK`; check `init_sound_code_vars` and the bit-7 guard in `play_sound` |
| O9 | The right bank is mapped at every call to `$8000-$BFFF` | Now provable, since the bank is part of the state |

O4, O6, O7 and O8 are the best places to look for a real bug.

## 6. Setup

### 6.1 Packages

`base-devel git curl python bubblewrap rustup` from pacman, and `cc65` from the AUR.

ratnes and Rattle pin Bazel 9.3.1 in `.bazelversion`, and Arch's `bazel` wrapper refuses to run any other
version. So the official 9.3.1 binary is in `bin/bazel`, and the system's package stays as it is. Pass
`BAZEL=../bin/bazel` to ratnes's `make check`.

### 6.2 Sources and ROM

ratnes's `MODULE.bazel` names `../rattle/rattle`, so `ratnes/` and `rattle/` have to be side by side.

```zsh
cd contra
git clone https://github.com/mikolalysenko/ratnes
git clone https://github.com/vermiceli/nes-contra-us
git -C ratnes checkout a9a27f961646adcd0bff1a8ce755232cd8376a13
git -C nes-contra-us checkout 687d651c021fd7020f10d05b970ccb62663c94bd
# The user's dump has a NES 2.0 header. The disassembly expects plain iNES; the 128 KB behind it are the same.
{ printf 'NES\x1a\x08\x00\x21\x00\x00\x00\x00\x00\x00\x00\x00\x00'; tail -c +17 contra.nes; } > nes-contra-us/baserom.nes
md5sum nes-contra-us/baserom.nes   # 7bdad8b4a7a56a634c9649d20bd3011b
(cd nes-contra-us && ./build.sh && cmp baserom.nes contra.nes && echo IDENTICAL)
```

Use `nes-contra-us/baserom.nes` for every run, trace and claim, so that all of them name one hash.

Stop if the hash or `cmp` fails. Never commit or upload the ROM, or anything derived from its bytes.

### 6.3 Tools that need no Rattle: do these first

```zsh
cd ../ratnes
make -C tools/clocked OUT=$PWD/../bin
../bin/ckrun      # prints its usage line
```

`ckrun` options: `--watch LO-HI` prints each instruction that changes that RAM, `--reach BANK:ADDR`
prints the first frame that runs a place, `--trace` and `--compare` handle 2,048 bytes per frame. Input
is one line per frame, `p1 p2` in hex, A = bit 0 to Right = bit 7.

### 6.4 Rattle and ratnes

```zsh
tools/rattle-source.sh ../rattle          # pinned source only, checked by hash
(cd ../rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd ../rattle/rattle && ./bootstrap.sh)   # hours; leaves build/rattle
make dev RATTLE=../rattle/rattle          # fast, checks NO proofs
make test RATTLE=../rattle/rattle
make check BAZEL=../bin/bazel             # Bazel, checks every proof
```

- **Never run `tools/preview-toolchain.sh`.** It downloads a *prebuilt compiler binary from a third
  party* (`aarondcarr/rattle-automata`). The user decided to bootstrap from Anthropic's source instead.
  That still trusts the official Rust nightly and Bazel binaries, and no theorem covers `build/rattle`.
- The prebuilt's published SHA-256 is `f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0`.
  Compare ours with it and note the result. A difference blocks nothing.
- `tools/sandbox.sh` binds `/etc/alternatives`, a Debian path. On Arch, change that `--ro-bind` to
  `--ro-bind-try`. Not tested on Arch.
- `make dev` output is never evidence for a proof. Only `make check` is.
- `tools/prove.sh` and `tools/builder.sh` use the author's remote builder. `prove.sh` also **publishes the
  tree to a public branch**. Do not run either one.
- Read `AGENTS.md`, `docs/proving.md`, `docs/semantics-r1.md` (section "A cartridge that switches
  program banks") and `docs/second-game.md` before writing any proof.

## 7. Milestones

**M0. Baseline.** Section 6 done, all commits and hashes in `NOTES.md`.
*Accept:* ROM rebuilds identically; `ckrun` and `ratnes` agree on a Contra trace of at least 5,000 frames.

**M1. Confirm the state machine.** Play or script a run through level 1. Use `ckrun --watch 2C-3B`.
*Accept:* every change to `$2C`, `$30` and `$3B` matches section 4, or section 4 is corrected.

**M2. Teach `tools/writers` about UNROM.** Extend `Image` (`maps`, `rom`, size limits) and the engine's
bank tracking to mapper 2. Bank stores are `sta prg_rom_banks,y` in `set_rom_bank_to_y`; the board has bus
conflicts. Add synthetic-ROM tests beside `tests/test_writers.py`.
*Accept:* existing tests pass; no store seen in an M1 run is missing from the list.

**M3. First real answer.** List every store that can reach `$2C`, `$2D`, `$30`, `$3B`, and close as many
O1-O6 items as possible with `claims`.
*Accept:* a table of each store, why it is safe, or OPEN. **This is the most valuable early result: it is
either a short list of suspects or strong evidence that there are none.** It is still untrusted.

**M4. Hunt.** For each OPEN item, try to break it: fuzz with random two-player input from saved
level 1 states, with rules for "`$3B` became non-zero with no door destroyed", "PC left known code" and
"stack below its bound". Aim at long, laggy frames, and at death and respawn, since the runner's skip followed
a death. `tools/banked/fuzz.c` shows the method but does not support mapper 2; build on `tools/clocked`.
*Accept:* a movie confirmed on `ratnes`, or logged coverage and a shorter OPEN list.

**M5. A checker for banked games.** Build the missing program: one that decides `BankClause` for UNROM
and is itself proved sound in Rattle. Start with tiny synthetic UNROM programs.
*Accept:* it accepts a true toy certificate, rejects deliberately false ones, and `make check` passes.
This is open research and may take far longer than M0-M4. Check upstream first, because the author is
actively working in this area.

**M6. The Contra proof.** Certificates for Lemmas A and B, holding for every `d`.
*Accept:* the proved checker accepts both. Report the exact theorem, ROM hash and assumptions.

**Dropped: a side check of the recording's fault** by flipping RAM bits. The user decided that it doesn't matter which malfunction
caused the skip in the video. The question is only whether working hardware can do it.

## 8. What counts as working hardware

The claim has to hold for every healthy US console and cartridge, so these are **in scope**:

- Any buttons on both controllers at any time, opposite directions included.
- Every power-on alignment and every chip revision.
- **Any RAM at power-on.** `unrom-from-file` assumes zeros, so M5 has to widen it. Contra helps [source, `bank7.asm:226-275`]: its
  reset code clears `$0000-$01BF` and `$0200-$07DF`. Only `$01C0-$01FF` (stack) and `$07E0-$07FF` keep what was there: scores,
  `$07EC/$07ED` (previous bank) and the marker at `$07F0-$07FF`. Show that none of these 96 bytes matters before it is written.
- **The RESET button at any time.** INFERENCE: it runs the same code with RAM left over from play, so a proof for any RAM at
  power-on covers most of it. What else survives a reset (the board's bank, PPU and APU state) has to be checked.

Out of scope: dirty contacts, a tilted or worn cartridge, power dips, cheat devices, changed ROMs.

## 9. What a negative proof would not cover

- Hardware faults, dirty contacts and worn cartridges. Those are what would remain as the explanation, whichever it was.
- PAL and Japanese versions, and non-standard controllers.
- Errors in the trusted base: Rattle's front end, AnTT, and the console specification itself.

## 10. Rules for the agent

- Take addresses from `contra.dbg` or the source, never from memory.
- Never weaken a theorem, add an axiom, or mark something `#[partial]` to get a pass.
- Do not push, open issues or publish anything without the user's approval.
- After each milestone, update `NOTES.md` with what is PROVED, CHECKED-BY-TOOL, TESTED and ASSUMED.
