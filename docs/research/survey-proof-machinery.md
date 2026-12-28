Reviewed by fable on 2026-12-25; read at ratnes `a9a27f9`. (`claude-fable-5-2:medium`: "accurate after corrections"; they were checked against the source again and are in, listed at the end.)
Two branches go further. **`tick-gap`** (`wt/ratnes-tick-gap`): **uncommitted when written**, on top of `a9a27f9`; `git diff HEAD` of `S/Machine.antt` and `S/Bank.antt` had SHA-256 `6c032cea…`, and `make check` hadn't run. **`contra`** (`wt/ratnes-writers`): `1472a2a9`; `tools/writers` is the same at `6a8b218d`.
Text without a branch name is about `a9a27f9`, and so are its line numbers.

# What the proof machinery of ratnes offers for Contra

# Summary

- **The plan's starting theorem does not fit Contra.** After the first `$4015` write with bit 4 set, the lifted machine lets frame ticks come with no gap, for ever (Q2). INFERENCE: NMIs then nest without limit, the stack wraps, `SafeAt` fails, and `BankClause` is false for every large `d`.
  **On `tick-gap` this is mended:** a tick sets `until_tick` to 28,400 and an NMI's entry leaves at least 20,000, whether or not a sample plays. Contra still nests, because its frames can be longer than that (`checker-design.md`, 2.1).
- The tighter gauges can't step in: `clock`, `prompt` and `snug` need a silent sample channel. INFERENCE: a tick gap that holds with DMC active has to be proved first. On `tick-gap` the machine itself has it, so no gauge is needed for that; the three gauges still ask for silence.
- **Every contract book also demands DMC silence**, unconditionally (Q4). INFERENCE: this is a second blocker, inside the checker. It stands on both branches.
- "Never" is close. The theorem behind `--joint` has no frame bound, and (INFERENCE) an exit-free contract is an inductive invariant.
- The abstract step is proved for any program list `prg`. Feeding it one 32 KB view per bank looks like the cheapest reuse (INFERENCE).

I ran nothing. Unmarked statements are read from source; my conclusions are marked INFERENCE. Qn is section n of this report. `P/`, `S/`, `R/` = `ratnes/crates/lift/{proofs,specs,src}/`; `D/` = `ratnes/docs/`; `W/` = `ratnes/tools/writers/`.

---

# 1. The statements and their premises

**`BankClause`**, `P/BankBound.antt:60-61`:
```
BankClause k img b c d = BankBoundSafe k safe_instr img b (goal_holds_spec c.goals) d c.wait_for_start
```
**`BankBoundSafe`**, `S/Bank.antt:126-130`:
```
(es : List LEvent) (s : BState k) → BankPath k img b es s →
(g s.st.ram ≡ true → d ≤ frames_after_start (not wait) es)
× (frames_after_start (not wait) es < d → SafeAt check (view k img s.cart) s.st)
```
So it has two duties: no goal before `d` frames, and every state before `d` passes `safe_instr`.

**`BankBound.lower`**, `P/BankBound.antt:63-67`:
```
(k) (law : Laws k) (device) (img) (b : k.Reg) (c : Cert) (d : ℕ) → Visible c.goals →
BankClause k img b c d → (n : Nes) → Boots k law device img b n →
BoundFrom n (goal_holds_spec c.goals) d c.wait_for_start
```
It holds for any bank `b` at power-on. `unrom-lower` (`P/BankLaunch.antt:58-62`) is the UNROM instance.

**`unrom-from-file`**, `P/BankLaunch.antt:114-117`:
```
(r : Rom) (p : PowerOn) (n : Nes) → Settings r p → Content r → r.header.mapper ≡ 2 →
Reset p n → cart_new r ≡ Ok n.cart → OkState r p n → (c : Cert) (d : ℕ) → Visible c.goals →
BankClause unrom r.prg (uxrom_new r.header.submapper) c d →
CallsFrom n (goal_holds_spec c.goals) (d + unit (not c.wait_for_start)) c.wait_for_start
```

| Premise | Content | Where |
|---|---|---|
| `Settings r p` | `zero : p.ram ≡ RamInit.Fill 0`; `alignment`, `ane_magic`, `lxa_magic` < 256; region NTSC; PRG nonempty; PRG bytes < 256 | `P/R1Startup.antt:18-25` |
| `Content r` | CHR and trainer bytes < 256 | `P/R1Cartridge.antt:30-31` |
| mapper | `r.header.mapper ≡ 2` | `P/BankLaunch.antt:115` |
| `Reset p n` | `n.cpu` is the power-on CPU | `P/R1Cartridge.antt:33-34` |
| `cart` | `cart_new r ≡ Ok n.cart` | as above |
| `ok : OkState r p n` | success clause of `Nes::power_on`: clock, counters, PPU, APU, ports, DMA, buses; RAM is zero **if** the fill is zero | `ratnes/crates/nes/specs/Launch.antt:19-33` |
| `visible` | each goal address < 2048 and outside `$0100-$01FF` | `P/R1Goals.antt:27-29`, `S/R1.antt:178-179` (`Outside`) |
| `clause` | `BankClause`; **no program decides it** | `D/semantics-r1.md:993` |

- `Nes::power_on` itself ensures `OkState` and the CPU/cartridge facts (`ratnes/crates/nes/src/lib.rt:285-318`). INFERENCE: the real work is `clause`.
- **`safe_instr`** (`S/Safety.antt:57-63`): `32768 ≤ pc`, `pc ≤ 65533`, I flag set, no `BRK`, no read-modify-write on `$4016`. `SafeAt` (`:27-30`) also wants an official opcode, for every pad and every open-bus byte. It is a duty of the certificate, "never an assumption" (`:19-20`).
- `uxrom_new`: bank 0, bus conflicts unless submapper 1 (`ratnes/crates/cart/specs/Boards.antt:83-87`).

**What the conclusion says** (`P/FlatBound.antt:54-58`): for every output buffer, every legal input list with one pad pair **per CPU cycle**, and every trace of `nes_cycle_post`: if a cycle changes the vblank count and the goal holds in RAM after it, then `limit ≤` completed frames.
- The goal is tested **only at frame ends**. The clause itself covers every instruction boundary of the lifted machine.
- `d` is fixed. "Never" needs the clause for all `d`.
- Goals are conjunctions of masked RAM bytes (`S/Cert.antt`, `goal_holds_spec`). Lemma B's goal fits. A goal can't name a PC, so "this code runs only when..." doesn't fit as it stands. Lemma A fits in the form that the plan gives it (`docs/plan.md`, section 1): the trap image sets a mark in RAM. `checker-design.md`, 1.4, proposes a new conclusion instead.
- INFERENCE: for a changed image the theorem speaks of that image. The step back to the original ROM is a separate argument that nobody has formalised.

**On `tick-gap`:** `BankBoundSafe` is `BoundSafeFrom … (bank_power_on k img b)` (`S/Bank.antt:126-133`), and `BankPath` is gone. `BankClause` is at `P/BankBound.antt:98-99`, `lower` at `:101`, `unrom-lower` at `P/BankLaunch.antt:59`, `unrom-from-file` at `:115`.

---

# 2. The lifted machine for UNROM

**State.** `BState` = `LState` + chip registers (`S/Bank.antt:72-74`). `LState` (`S/Machine.antt`, field list ending at `:174-175`): registers, 2 KB RAM, `nmi_enabled`, `vblank`, `nmi_pending`, `nmi_inhibit`, controller ports, `dmc_active`, `until_tick`. The UNROM register is `bank` plus `bus_conflicts`.

**Steps** (`S/Bank.antt:88-106`, `S/Machine.antt:405-496`):

| Step | Rule |
|---|---|
| Instruction | One official instruction on the 32 KB `view` of the current bank; then all its bus operations go to the chip in order (`port`, `S/Bank.antt:62-64`, `79-83`) |
| Tick | Only if `until_tick ≡ 0` (`S/Machine.antt:442`); sets `vblank`, and `nmi_pending` if NMIs are on |
| NMI | Needs `nmi_pending` and not `nmi_inhibit` (`:460-463`); pushes 3 bytes; leaves the bank alone |
| IRQ | Only with I clear (`:478`), so excluded by `safe_instr` |

- **Bank store:** any store at `$8000+` sets the bank to the value, ANDed with the ROM byte there if the board has conflicts (`Boards.antt:100-113`). The bank number is reduced modulo the size only on reads (`P/Unrom.antt`, `place`).
- **When an NMI may arrive:** at any boundary once pending. It can also wait for ever (`D/semantics-r1.md:1029-1030`).
- **Pads:** each instruction event has its own valid pad pair. Shift registers are exact while `dmc_active` is false (`S/Machine.antt:249`); bits 1-4 read 0, bits 5-7 are arbitrary.
- **Oracle bytes:** `$2000-$3FFF`, `$4000-$4015` and `$4018-$7FFF` return any byte (`:259` ff.). A `$2002` read clears `vblank` (`:309`), but its value is arbitrary.
- **Cartridge RAM** is not modelled (`D/semantics-r1.md`, end of "Gauges").

**Timing that remains in the ungauged theorem.** One rule: a tick needs `until_tick = 0`. It is set to 20,000 at each tick and NMI (`:438`, `:456`) and falls by instruction cycles, plus 514 for a sprite DMA (`:398-401`).

**With DMC active even that rule is gone:**
- `dmc_active` is sticky: set by a `$4015` write with bit 4 (`:333`) or by a next PC in `$4000-$401F` (`:393`). No step clears it.
- From then on `until_tick` is 0 after every instruction, tick and NMI (`:401`, `:438`, `:456`), and both shift registers are arbitrary (`:394-397`).
- Contra writes `$1F` to `$4015` in `play_dpcm_sample` (`nes-contra-us/src/bank1.asm:1752-1753`).
- Its short NMI path never turns NMIs off (`nes-contra-us/src/bank7.asm:355-376`; `$2000` is rewritten from `PPUCTRL_SETTINGS`, `:427-428`).

INFERENCE, the main finding of this report:
1. After the first sample, tick, NMI, tick, NMI... is a legal run of the lifted machine, with no instruction between them.
2. Each entry pushes 3 bytes, so about 86 entries wrap the stack. 256 is not a multiple of 3, so later returns read misaligned addresses.
3. A state that fails `SafeAt` is then reachable, and `BankClause` is false once `d` allows some 90 frames past the first sample.
4. O7 (stack depth) can't be proved on this machine. `NOTES.md` says that the open timing rules "can't harm the soundness of a proof on ratnes's lifted machine". That is right, but the clause it leads to can't be met.

**On `tick-gap`** (uncommitted when written; `S/Machine.antt`):
- `until_tick` becomes `TICK_GAP` = 28,400 at a tick (`:473`). At an NMI's entry `after_entry` takes the old count less 7, but at least 20,000 (`:486-496`). It falls also while a sample plays (`:446`); an instruction pays 4 cycles more if it stores to `$4015` with bit 4 (`SAMPLE_COST`).
- `dmc_active` no longer touches `until_tick`; only the shift registers become arbitrary (`:428-432`).
- So the run of point 1 isn't legal: two ticks are 28,400 counted cycles apart. `P/BankNested.antt` proves both sides: `before`, that a small UNROM program had such a run under the old rule; `now`, that no program on any chip has one any more. An NMI without a tick needs a store to `$2000` while `vblank` is set.
- INFERENCE: O7 is then a question about the program: an NMI nests only if the handler still runs 20,000 cycles after its entry. In Contra it does.
- `R/abs*.rt` and all of the checker are unchanged: `next_min_until_tick` still gives 0 for an active DMC (`R/abs.rt:674`). `D/semantics-lift.md` says so: "The checker does not use that yet".

**Which gauges survive an active DMC** (field `Asks`):

| Gauge | Needs silence | Where |
|---|---|---|
| `clock`, `prompt`, `snug` | yes, `s.dmc_active ≡ false` | `P/BankClock.antt:80`, `P/BankPrompt.antt:83`, `P/BankSnug.antt:83` |
| `flag`, `stale`, `awake` | no | `P/BankFlag.antt:68`, `P/BankStale.antt:65`, `P/BankAwake.antt:42` |

- `BankBound.gauged` (`P/BankBound.antt:36-48`) takes any gauge that has a `Reader`, so `both flag stale` can be used as it is. INFERENCE: it doesn't help here, because `stale` ties an NMI to a recent tick but doesn't limit ticks.
- Usable console facts: two ticks are at least 29,780 cycles apart, stolen cycles included and with no silence premise (`P/R1Length.antt:54-55`); a window lasts at most 1,694 cycles with DMC active (`D/semantics-r1.md:623-624`).
- **Missing** (INFERENCE: I found none): a bound on the cycles that DMC steals over a whole frame. `P/R1Dmc.antt:1-5` says it uses no rate table. INFERENCE: with one fetch per 8 output bits the loss is small, and a gauge that restores the 20,000-cycle gap would be enough.
  **On `tick-gap` the bound exists:** at most 1 cycle in 100, and 4 for each start through `$4015` (`P/R1Toll.antt`, `P/R1Levy.antt`, `P/R1Timing.antt`).

---

# 3. RAM at power-on, and RESET

**Where zero RAM enters:**

| Place | Role |
|---|---|
| `S/Machine.antt:209-211` | `l_power_on` fixes `replicate 2048 0` |
| `S/R1.antt:111` | `IsNromPowerOn'`: `n.ram ≡ replicate 2048 0` |
| `P/R1Startup.antt:19`, `P/R1Power.antt:50,77`, `P/R1Parsed.antt:65` | the setting `Fill 0`, and the constructor |
| `P/BankLaunch.antt` (`launched`), `S/Bank.antt:76-77` | passes `cfg.zero` on; `bank_power_on` uses `l_power_on` |
| `P/BankFamily.antt:175`, `P/FlatBound.antt:125` | `ram = sym on.3`, start of the simulation |
| `P/R1BusRange.antt:49`, `P/R1Bytes.antt:29`, `P/R1Writes.antt:116` | RAM bytes are bytes |
| `S/Cert.antt:1101-1105`, `P/CertProofs.antt:59`, `R/cert.rt:814-843`, `R/state.rt:151` | the certificate's first member covers zero RAM |

**What would change for any RAM** (INFERENCE):
- Give `l_power_on`, `bank_power_on` and `IsBankPowerOn` a RAM parameter, with "length 2048, all bytes" as its premise.
- `P/R1Record.antt:25-37` already shows that the registers after RESET don't depend on RAM, so the simulation core should need little.
- 61 files name `l_power_on`. A second, parametrised definition beside it avoids most edits.
- `RamInit` has only `Fill(u8)` and `Stripes` (`ratnes/crates/nes/src/lib.rt:29-37`). Truly arbitrary RAM can be stated at `BankBound.lower` level, not through `Nes::power_on`.
- `OkState` gives the length for any fill, but not that every byte is < 256. That needs a new `ensures`.
- The checker side is easy: a first row with unknown RAM.

**On `tick-gap` the theorem's side is done:** `l_power_on prg = l_power_on_with prg zero_ram` (`S/Machine.antt:234-253`), `bank_power_on_with`, `AnyRam`, `IsBankPowerOnWith`, `BoundSafeFrom` (`S/Bank.antt:76-160`), `BootsWith`, `gauged-with`, `bound-with`, `AnyClause`, `lower-any` (`P/BankBound.antt:38-118`),
`unrom-any-from-file` (`P/BankLaunch.antt:126`). No new `ensures` was needed: the theorem takes `AnyRam ram` as a premise and speaks of `record n { ram = ram }`. It starts in bank 0 (`uxrom_new`). The certificate's first member still covers zero RAM only (`S/Cert.antt`, `R/cert.rt`, `R/state.rt:151`), and there is no start after RESET.

**RESET.**
- The lifted machine has no reset event; `LEvent` has four constructors (`S/Machine.antt`, ending at `:490`).
- The theorem forbids it: `LegalInput i = (i.reset ≡ false) × ...` (`S/R1.antt:118-120`) and `n.reset_held ≡ false` (`:113`).
- The executable console does model it: `do_reset` resets cartridge, PPU, APU and DMA (`ratnes/crates/nes/specs/NesCycle.antt`, `nes_cycle_body`; edge at `:255-257`). `Cart::reset` lists the boards that react (`ratnes/crates/cart/src/lib.rt:1370-1398`). UxROM isn't among them, so the bank stays.

INFERENCE, a start after RESET needs a new predicate beside `IsNromPowerOn'`, for these reasons:
- The registers are no longer `power_on_raw_regs` (`S/R1.antt:113`, and `ready` in `P/R1Initial.antt` tests each one). A, X, Y and S are left over.
- `ReadyCpu`, `ReadyPpu` and `ReadyBus` (`S/R1.antt:41-106`) describe power-on latches, beam and DMA.
- The bank is arbitrary, which `BankBound.lower` already allows.
- To allow RESET *during* a run, prove "from any state, RESET leads into the after-reset family" and use the invariant for that family. `LegalInput` appears in 93 proof files, so don't change it.

---

# 4. `liftcheck` today

**Kinds of input and what each decides**

| Kind | Decides | Where |
|---|---|---|
| RLFT v1 | Members = known bits per byte + number `h`; every successor is covered and `h` falls by at most the frame cost | `D/semantics-lift.md:214-392` |
| v2, v3 | The same, `h` plus a price on 8/16/24-bit counters | `:836`, `:1263-1432` |
| `--contracts 1` | Reusable subroutine triples P, Q, W; **no interrupts inside** | `:1562-1606`, `:1581` |
| `--book` (RLTB) | Rows with value sets and relations of two bytes | `:1628` |
| `--joint` (RLTJ) | Several books, one shared table: a set per RAM byte, global pairs, limits on sums; every fact has an owner | `:1700-1803`, `:1915` |
| `--also/--hand` | Tables that lead back to each other | `:1525-1560` |
| `--gates` (RLTG) | Books with different tables joined at gates | `:2056-2166` |

**Structure and proof.**
- `R/abs_step.rt` over-approximates one step, and `P/AbsStepProofs.antt` proves it. `check_certificate` ensures `GameBoundSafe` (`R/cert.rt:1800-1806`, through `check_certificate_core`, `:1750-1765`).
- Theorem R3 is `r3_certificate_implies_game_bound_safe` (`P/CertProofs.antt`), by induction on the run length.
- The books' theorem is `joint` (`P/TypedJoint.antt:201-206`).
- Unproved: the host program `tools/liftcheck/src/main.rt`.

**Sizes**

| File | Lines | | File | Lines |
|---|---:|---|---|---:|
| `R/pot.rt` | 5,298 | | `P/AbsStepProofs.antt` | 3,229 |
| `R/cert.rt` | 1,859 | | `P/Invariants.antt` | 2,629 |
| `R/cert_v3.rt` | 1,842 | | `P/CertCheckProofs.antt` | 1,893 |
| `R/abs_step.rt` | 1,207 | | `P/AbsProofs.antt` | 1,458 |
| `R/fast.rt` | 898 | | `P/CertProofs.antt` | 350 |
| `R/typed_side.rt` / `typed_sum.rt` / `typed_step.rt` / `typed_joint.rt` | 638 / 669 / 575 / 531 | | `P/Bank*.antt` | 405,466 bytes in 49 files |

All of `R/` is 850,696 bytes; the host is `main.rt`, 1,629 lines, plus four small files.

**Speed** (upstream's figures): a 1,028,602-row book beside a 161,186-member certificate in 95.8 s and 1,133 MB (`D/optimality.md:313`); 5,018,208 rows in 1,103.7 s (`:315`).

**Where mapper 0 is assumed**

| Place | Assumption |
|---|---|
| `tools/liftcheck/src/main.rt`, `validate_nrom_ntsc_rom` | mapper 0, 16 or 32 KB, clean header; called for every mode |
| `R/witness.rt:95`, `:281-283`, `:323-346` | the same in the proved witness check |
| `R/state.rt:84-89`; vectors at `:155-156`, `:217-218` | address modulo `prg.len()`, one flat image |
| `R/abs_step.rt:65-68`, `:91-92`, `:492`, `:703`; `R/fast.rt:512-513`; `R/pot.rt:374-375` | reads from that image |
| `R/abs_bus.rt:224` (`write_rom_noop`), and `write`, which has no case for `$8000+` | a ROM store has no effect |
| All specs of runs: `LRun prg ...`, e.g. `S/Typed.antt`, `P/TypedJoint.antt:204` | `prg` is fixed for the whole run |

The step functions hold for any nonempty `prg`: the only thing that a function of `R/abs_step.rt` requires of it is `0 < length prg.now`, and its `ensures` speak of that `prg.now`. Only the run-level theorems fix one image.

**What can carry "never"**
- **`--joint`, best.** `joint` concludes, for a run of any length: every state obeys the table and the last one is quiet, **or** the first book left at one of its exits (`S/TypedJoint.antt`, `Outcome`). INFERENCE: with no exits only the first case is left, so it is an unbounded invariant. The checker accepts a leading contract without exits; only helpers *must* have none (`R/typed_joint.rt:262`).
- **v1, in effect.** INFERENCE: if no member can meet the goal, all can carry the same `h`, and a loop back to itself passes. The claim is then limited only by the 32-bit field, about 4.29 billion frames. `CertAccepted` has the bound inside, so "for every `d`" needs a new lemma.
- **`ring` and gates** are inductions on run length too, but their statements are frame bounds.
- INFERENCE: the bridge "closed invariant ⇒ `BankClause` for every `d`" is a short induction over `BRun`.

**What stops Contra in the books**
1. **DMC.** `Quiet = SafeAt × DmcSilentAt × no goal` (`S/Typed.antt:135-137`). Enforced at `R/typed_edge.rt:25`, `R/typed_side.rt:263` and `:432`, `R/typed_line.rt:140`, `R/typed_fast.rt:182`, `R/routine.rt:161` and `:246`, `R/hold.rt:35`. v1 to v3 check it only if the flag asks (`R/cert.rt:1451`).
2. **NMI anywhere.** A row's NMI successor must be a listed row or an exit (`R/typed_edge.rt:67-88`). `RTI` needs an exact stack pointer and exact return bytes (`R/abs_step.rt`, `abs_step_rts_rti`). INFERENCE: the handler's rows are repeated for every interrupted address and stack depth. That needs a new rule: "an interrupt contract returns to where it came from and keeps what it doesn't write".
3. **Stack pointer** must be exact for every push, pull, `JSR` and `RTS` (same file). INFERENCE: rows multiply by stack depth.

---

# 5. The untrusted generators

**Two families:**
- `tools/lift/{abs,vsa,gap}`: C programs, NROM only (`abs/rom.c:100`, `vsa/rom.h:44`, `exact/lift.c:45`, `gap/lifted.c:37`). **The checkers of `vsa` and `abs` were found unsound and their bounds withdrawn** (`D/lift-invariant.md`, "Audit notice"; `D/lift-abstract.md`, "The checker is unsound"). Use them for ideas only.
- **The book writer**, which makes the files that `liftcheck` accepts today: C++ in `ratnes/wip/smb-1-1/joints/writers/bw96i.cpp` (993 lines) and variants, driven by a hand-tuned settings file. The generator of the older v1/v3 certificates is private (`D/semantics-lift.md:613`).

**How the writer works** (`bw96i.cpp`): a work list per contract, deepest stack first; states with the same key are joined until nothing changes (`join`, `:271`); timers are widened in stages given by the settings (`:258`).

**Form of the invariants**
- A 256-bit **set** per byte and register, for the whole table (`TOP`, `:67`) and per row (`Fact`, `:106`).
- **Relations** of two bytes as full 256×256 tables (`Rel`, `:59`).
- **Limits on sums** of table values over up to 16 places (`Lim`, `:73`; format at `D/semantics-lift.md:1915-1982`).
- No intervals as such; v1 has known bits only. `vsa` also had the difference of two bytes, `RelDiff` (`D/lift-invariant.md:185`).

**Indexed stores.** The index has a set, by splits and branch refinement. The checker then
- handles an exact index exactly and a partly known one by updating every matching slot (`R/abs_step.rt:223`, `R/abs_bus.rt:191`);
- accepts `(zp),Y` stores with an unknown pointer only if the pointer lies below `$1F00`, so that the range stays in RAM and its mirrors, and the range spans at most 2,048 bytes (`abs_step_izy_ram_range`, `R/abs_step.rt:609-642`);
- otherwise refuses, so the writer must split on pointer and index. It always does so for a store (`bw96i.cpp:298`) and stops with "split too large" above 1,500,000 combinations (`:357`). Its limit of 4,096 (`:69`) is for loads and other operands (`:298`, `:313`).

**Indirect jumps.** `JMP (ind)` needs both pointer bytes exact (`R/abs_step.rt:856-866`), so the writer splits on the two pointer bytes (`bw96i.cpp:300`) and gets one successor per table entry. Relations keep low and high byte together. `vsa` recognised the return-address dispatcher by its byte pattern (`D/lift-invariant.md:181`).

**Lessons from Mario**
- "No non-trivial whole-game invariant exists in a per-byte value-set domain" (`D/lift-invariant.md:95`): the display buffer, a staircase counter and a vine counter need relations. INFERENCE: Contra's `$0700` buffer (O4) is the same kind of problem.
- The current writer assumes that the NMI interrupts one waiting loop (`waitpc`, `inframe`, `bw96i.cpp:286`). INFERENCE: Contra breaks that.
- Level 1-1 is still open after much hand work (`ratnes/wip/smb-1-1/README.md`).

---

# 6. `tools/writers`

**Domain** (`W/domain.py:1-11`). A value is a set of bytes, optionally tied to one **seed** byte by a 256-entry table, so two values with one seed stay correlated. Flags work the same way. Pointers are listed as pairs, up to 1,024 (`W/engine.py:37`, `pair` at `:83`). There is no general relation between cells, and the stack page isn't tracked (`tracked`, `:442-449`).

**Method.** One summary per routine, mapping and NMI state (`enter`, `:365`; `call`, `:652`). Where NMI may be on, the handler is called between any two instructions (`interrupt`, `:882`). A handler counts as not interrupted for its first 64 instructions (`FRESH_LIMIT`, `:36`, `:872-874`).

**Assumptions** (printed as TAKEN and STOPS):
- no store changes a return address; `TXS` keeps them in place (`:964`);
- the length of some jump tables is guessed by "code ends it" (`:853`);
- a wild store doesn't switch NMI on (`:1116`) or the bank (`:1119-1120`);
- IRQs stay off; config items such as `jumps`, `tables`, `same_bank`.
- INFERENCE: the 64-instruction rule is **false on the lifted machine once DMC is active** (Q2). On a real console it is plausible. On `tick-gap` it holds on the lifted machine too, unless the handler turns NMIs on through `$2000` with `vblank` set, or spends 20,000 cycles in those instructions.

**Output.** Per store: place, instruction, basis (`fixed`, `index`, `pointer`, `any`, `unknown`), addresses, index set; optional comparison with recorded runs; `--reach LO-HI`; a stack bound or the circle of calls that prevents one (`W/writers.py:1-41`, `depth` at `:139`).

**MMC1 banks.** The mapping `(mode, bank, ram)` is part of every place. Five serial writes are followed bit by bit (`register`, `W/engine.py:582-628`). An unknown bank becomes a STOP. If the deciding value came in a register, the routine is followed once per value (`split`, `:630`).

**Mapper 2: done on branch `contra`** (`1472a2a9`, "writers: UNROM, with its bus conflicts"). At `a9a27f9` the tool knows mappers 0 and 1 only.

| Place on `contra` | What it does |
|---|---|
| `W/image.py:76`, `92-98` | size limit for mapper 2; `maps()` gives `(3, bank, False)` for each bank. `rom()` needed no change |
| `W/engine.py:632-685`, `bank` | a store that can reach `$8000+` goes on once for each bank that can follow, masked by the number of banks and, with conflicts, by the ROM's byte. An unknown pointer or bank is a STOP |
| `W/engine.py:1202-1214`, `reached` | splits on the index, value by value, as Contra's `sta prg_rom_banks,y` (`bank7.asm:474-475`) needs. `register` still returns early for mapper 2 (`:596`) |
| both writes of `INC` and the like | on MMC1 only the first counts (`W/engine.py:596-597` at `a9a27f9`). On UNROM both count in order, the second ANDed with the ROM's byte of the bank that the first one left (`S/Bank.antt:57-64`) |
| `same_bank`, `"start"` | unchanged; on UNROM the last bank is always fixed |
| `W/writers.py` | new section SWITCHES: the stores that can reach the bank register, and the banks that can follow (`:205`). TAKEN also names the 64-instruction rule (`:213`). `--reach` ends with status 3 if there are STOPS (`:278`) |
| `tests/test_writers.py:159, 213` | `unrom_game`, `unrom_store`, and seven tests `test_unrom*` |

At `a9a27f9` a store that may reach the mapper was named as TAKEN on MMC1 only (`W/engine.py:1119-1120`). Lines of `W/engine.py` behind 219 have moved on `contra`: `enter` 366, `tracked` 443, `register` 583, `split` 695, `call` 717, `interrupt` 960, `depth` in `W/writers.py` 140.

INFERENCE: Contra restores its bank from `$8000`, from the stack, and from `$07EC/$07ED`. The first two are followed exactly. The third depends on what the summaries keep of those two bytes, so expect STOPs there first.

**`claims`.** `"claims": {"AAAA": "00-0F 20"}` says what a RAM cell holds at any time.
- The tool runs twice, without and with the claims (`W/writers.py:259-260`). In the second run every read of an unknown cell uses the claimed set (`W/engine.py:455`, `:465`).
- Each store that may write another value into a claimed cell is listed under CLAIMS (`:573-578`). An empty list makes the claims inductive by the tool's rules.
- INFERENCE, two gaps: I found no check of the **initial** value against a claim, nor of pushes into a claimed stack cell. Check both by hand.

---

# 7. Options for deciding `BankClause` for UNROM

**Needed in every option** (INFERENCE, as are the risks in the table):
1. **A tick-gap gauge that holds with DMC active**, with its `Reader`, used through `BankBound.gauged`. New: a bound on stolen cycles per frame. Reuse: `R1Length.gap`, `R1Latency`, the `Bank*` files as a pattern. The clause becomes `Covers` (`P/BankGauge.antt:54-63`) instead of `BankClause`.
   **On `tick-gap` this is done in the machine, not as a gauge:** the clause stays `BankClause` (or `AnyClause`), and `gauged-with` takes any further gauge.
2. A bridge "closed invariant ⇒ for every `d`".
3. RAM parameter and after-RESET start (Q3). The first exists on `tick-gap`, the second doesn't.

| Option | Reused | New | Main risk |
|---|---|---|---|
| **A. Extend the joint books to banks** | Abstract step and proofs, called with one of 8 prepared 32 KB views (`P/BankView.antt:33-57` has the lemmas); table, owners, sums, compact format, threads | Bank in each row; bank update after a store; `LRun` → `BRun` in the `Typed*` theorems; `Quiet` without DMC silence; an interrupt contract; a new writer | Size of the proof change (41 `Typed*` files in `P/`, 19 in `S/`; 8 of them name `LRun` directly), and row count from NMI anywhere × stack depth |
| **B. A small new checker for invariants only** | `abs_step`, `abs_bus`, the set and relation code; ideas of `TypedJoint` | A closed table of rows by (bank, PC, depth), no price, no frames; its own soundness proof over `BRun` | Second code base; it must win back speed and precision that the books already have |
| **C. One table per bank view, joined like `ring`** | v1/v3 or books per view, almost untouched; the idea of `P/Ring.antt` | `ring` for different `prg` per table; a rule that every `$8000+` store is a hand-off | Contra switches banks inside most frames and inside NMIs, so routines are cut in the middle |
| **D. Extend the v1 members** | Parser, checker, theorem R3 | Bank field, `BRun` | Known bits only, no sets or relations: INFERENCE, hopeless for O1, O4 and O6 |
| **E. Untrusted answer only** | `tools/writers` with mapper 2, `claims`, fuzzing | nothing: the tool can do it on `contra`; a config and a run | Not a proof; its assumptions fail on the lifted machine |

**Recommendation (INFERENCE):**
1. Do **E** first. It is cheap, and its table of sets is the natural seed for the shared table of A or B.
2. Before any checker work, prove the DMC gauge, or show that it can't be had. Everything formal depends on it.
3. Then choose between **A** and **B** on a toy UNROM program that has a bank switch in its NMI handler, a nested NMI and an active sample channel. If A's interrupt contract fits the `Called` rule (`S/Typed.antt`) without upsetting the price theorems, take A; otherwise B.
4. Lemma A is a goal on RAM with the trap image and needs no new conclusion then; what it adds is the image step.

**Since then:** `checker-design.md` works out points 2 to 4. It takes B, and a cut theorem in place of the image step.

**Open points I could not settle by reading**
- Whether Contra's short NMI path always ends within 20,000 cycles. The gap only helps if it does.
- How many rows Contra needs. No estimate in the docs applies to a game with nested NMIs.
- Which other `R/` files test DMC silence: my search listed 20 of 24 files.

# What the review corrected

| Where | Was | Now |
|---|---|---|
| Q1, Q7 | Lemma A can't be a goal | it can, by the plan's mark in RAM |
| Q2 | `dmc_active` is set by `$4015` only; a quotation that isn't in `NOTES.md` | also by a PC in `$4000-$401F`; quoted right |
| Q3 | `LegalInput` in more than 100 proof files; `Cart::reset` read in part | 93; read to its end, UxROM isn't in it |
| Q4 | contract of `check_certificate` cited inside `check_certificate_core` | lines of both |
| Q5 | `(zp),Y`: range below `$1F00`; the writer's one limit | the *pointer* is below `$1F00`; two limits, 4,096 and 1,500,000 |
| Q6 | "on UNROM the last write wins"; four sources of the bank; a list of what to change for mapper 2 | both writes count in order; three sources; what branch `contra` does |
| Q7 | "some 25 `Typed*` files" | 41 and 19, of which 8 name `LRun` |
| all | some conclusions without a mark, line numbers slightly off, sizes in round KB | marked, mended, bytes |
| all | nothing on the branches | `tick-gap` and `contra` |

Two points of the review were not taken as they stood. It counts eight tests `test_unrom*`; there are seven (`tests/test_writers.py:334, 354, 361, 385, 395, 401, 444`). And "the step functions hold for any nonempty `prg`" is not marked INFERENCE: the contracts in `R/abs_step.rt` say it.
**Not checked by the review:** the behaviour of `tools/writers` on Contra, the two gaps under `claims`, what the certificate formats decide beyond the cited lines, whether the `tick-gap` tree goes through the prover, and the judgements in Q7.
