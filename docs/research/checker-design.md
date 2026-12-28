Reviewed by fable on 2026-12-25 (`claude-fable-5-2:medium`: "accurate after corrections"; the corrections are in, section 8). Sections 2.3, 3.4 and 3.5 were reviewed twice; what the second look asked for is in as well. Read at: this repository `e0ef999` and the
later working copy of `NOTES.md`; `ratnes` `a9a27f96`; `nes-contra-us` `687d651c`, `baserom.nes` SHA-256 `26541a55…`; branch `tick-gap` (`wt/ratnes-tick-gap`), uncommitted: `git diff HEAD` of `Machine.antt` and `Bank.antt` has SHA-256 `6c032cea…`.
The surveys cited are `survey-risky-code.md`, `survey-proof-machinery.md` and `second-reading.md`, beside this file.

# Design for steps E2, E4 and E5: the statement, nested handlers, the checker

Written by reading. Line numbers of `ratnes` are those of `a9a27f96`.
Labels: no label = read at the place named; **[T]** = I ran it (our core only, commands in section 7); **[I]** = INFERENCE; **[D]** = design, nothing of it exists.
`S/`, `P/`, `R/` = `ratnes/crates/lift/{specs,proofs,src}/`; `b7:N` = `nes-contra-us/src/bank7.asm:N`.

## Summary

1. **This design can't show that the skip is impossible. It reduces the question to nested NMIs.** The theorem `wall`: *whoever gets past level 1 has first stood at `$E740` with the door's slot, or at `$E740` in a demo, or started a full handler with the stack below X.*
   The third way is open and is the suspected one: buttons have nested 10 deep [T], and `DeepStack` has read a complete, made-up path past level 1 for stacks with 96 or more bytes left on them (`exe_soldier_generation`'s stores at `2:B52A`, `2:B52F`; `NOTES.md`).
   **If buttons can do that, no proof of impossibility exists,** and only "not without a stack below X" stays true.
2. **Drop the image step** for a **cut theorem** (`till`, 1.4) about the original ROM: before the first boundary at which K holds, the goal is not met. The image step can't be proved from the lifted machine's invariant alone, since the machine doesn't know where sample DMA reads.
3. **X is a parameter and costs no rows.** With the static stack need of 63 bytes X is `$D5`, or `$C4` with a finer test (2.3). That covers 6 or 8 nestings in the worst case, 14 or 19 in the best. The known chain of 10 lies below `$D5` and above `$C4`.
4. "Harmless at any depth" is false: forced chains jam from 18, and the toy's twin leaves the ROM when its stack wraps [T]. A bound from timing looks false: chains can keep themselves going.
5. **Checker: a new top layer for invariants only,** over the existing abstract step, sets and relations, not an extension of the joint books.
6. Two new rules make it feasible: **a handler gives the interrupted state back**, and the **slide lemma** (a contract proved at one stack depth holds at every depth). An NMI at any instruction then costs a test per row, and rarely a row.
7. The toy ROM exists and nests NMIs on its own [T]. Section 4 has its source, its invariant and the false certificates.
8. **Two gaps in the plan:** the title's demos play levels 1 to 3, so the invariant has to cover levels 2 and 3; and four goals on bits 0 to 3 of `$30` cover "`$30` not 0" only if `$30` < 16 is shown.

# 1. The statement (E2)

## 1.1 The trap image

Patch of `baserom.nes`, bank 7 (bank 7 starts at file offset `$1C010`). The bytes at `$F612-$FBFF` are 1,518 unused `$FF`.

| Place | File offset | Old | New |
|---|---|---|---|
| `$E740-$E742` | `$1E750` | `jsr $C183` (`20 83 C1`) | `jmp $F700` (`4C 00 F7`) |
| `$F700-$F722` | `$1F710` | 35 × `FF` | the code below |

```
F700 A4 1C      ldy $1C        ; demo?            F714 A9 40      lda #$40     ; the door, HP 0
F702 D0 18      bne demo                          F716 D0 06      bne set
F704 E0 10      cpx #$10       ; X = the slot     F718 A9 41 bad: lda #$41     ; anything else
F706 B0 10      bcs bad                           F71A D0 02      bne set
F708 BD 28 05   lda $0528,x    ; type             F71C A9 42 demo:lda #$42
F70B C9 11      cmp #$11                          F71E 85 3B set: sta $3B
F70D D0 09      bne bad                           F720 4C 20 F7   stop: jmp stop
F70F BD 78 05   lda $0578,x    ; HP
F712 D0 04      bne bad
```

- **Change against the plan:** the code itself judges the slot and stores a verdict (`$40`, `$41`, `$42`) in place of the slot number. So Lemma A is one goal. With a slot number it would be one goal for each slot and bit.
- `$3B` never holds `$40-$42` otherwise: the game stores 0, 1, `$81`, `$02` (`survey-risky-code.md`, 1.3). Under pass 2's unknown RAM a `$41` can lie there at power-on, so the mark then needs a second byte.
- The loop leaves NMIs on. `$1B` is 1 there, so only the lag handler runs, for ever; it doesn't write `$3B` (b7:355-376).
- Image SHA-256 `e62d1ff810b6f402fca8efd133da81e8aac7768569833f0a571bea0387365e61`.
- **Controls [T]:** `wt/share/w2.pads` (SHA-256 `fa1da6ce…`) destroys the door. On the original `$3B` goes 00>01 at 7:EAF3 in frame 3926 and `$30` goes 00>01 at 7:CF4D in frame 4406. On the trap image `$3B` goes 00>40 at 7:F71E in frame 3926 and nothing follows in 4,653 frames.

## 1.2 The goals

`goal_holds_spec` (`S/Cert.antt:81-83`) takes a list of `{addr, mask, val}` and asks `ram[addr] & mask = val` for all. `Visible` (`P/R1Goals.antt:27-29`) wants addresses below 2048 and outside `$0100-$01FF`; all below fit. Hexadecimal:

| Goal | List |
|---|---|
| G0 to G3 | `(0018,FF,05) (001C,FF,00) (0030,m,m)` with m = 01, 02, 04, 08 |
| G4 | `(0018,FF,06) (001C,FF,00)` |
| Lemma A, on the trap image | `(001C,FF,00) (003B,FF,41)` |
| Control | `(001C,FF,00) (003B,FF,40)`: reached with w2.pads |

**Gap:** `$30` = `$10` would meet none of G0 to G3. Either add m = 10, 20, 40, 80, or list `$30` < 16 as a fact. **Better:** the theorem below the goals, `gauged` (`P/BankBound.antt:36`), takes any `GoalPred` that is `StackSafe`
(`S/R1.antt:184`). One predicate in place of five goals [D]:

```
abbrev pub past : GoalPred
past ram = eqb (get_or ram 24 0) 6 || (eqb (get_or ram 24 0) 5 && not (eqb (get_or ram 48 0) 0))
```

This leaves out the plan's `$1C`=0, so it claims more: demos run under `$18`=2 (b7:810-822) and don't meet it. The checker decides it on a row by the sets of two bytes, or takes a list of goal lists and proves "none of them".

## 1.3 The image step, precisely

```
abbrev Touched : ℕ → Bool     -- an offset in the image: 1E740h-1E742h or 1F700h-1F722h
abbrev Twin : Nes → Nes → Type 0
Twin n m = (n.cart.rom.prg ≡ contra) × (m ≡ record n { cart = record n.cart { rom = record n.cart.rom { prg = trap } } })

image : (n m : Nes) → Twin n m → IsUnromPowerOn contra b n →
    (o : Output) (xs : List Input) (c : Point) → Legal xs → Raw (root n o) xs c →
    ((e : Point) × Raw (root m o) xs e × Twin c.n e.n × (e.out ≡ c.out) × (e.meter ≡ c.meter))
    ⊎ ((before after : List Input) (a : Point) (i : Input) × (xs ≡ before ++ (i ∷ after))
        × Raw (root n o) before a × "the CPU, granted, fetches an opcode at $E740 in the cycle (a, i)")
```

**Existing definitions:** `Raw`, `root`, `Legal`, `Point` (`P/R1Sublevel.antt:26-29`, `S/R1.antt`), `nes_cycle_post` and `nes_cycle_body` (`crates/nes/specs/NesCycle.antt:294, 479`), `cart_cpu_read` (`crates/nes/specs/MemoryMap.antt:92`),
`IsUnromPowerOn` (`S/Bank.antt`), the offset of an address (`place`, `P/Unrom.antt:36`, not exported yet). Useful lemmas: `R1ImageCycle.{cycle,path,at-bus}`, `R1Reply.{read,returned,loaded}`, `R1Opcode.read`.

**Proof plan**
1. One cycle: [I] `nes_cycle_body` uses the image only through `cart_cpu_read`, for the address of the bus owner, and through the store's bus conflict. If that offset isn't touched, both consoles step alike. By unfolding, as `R1ImageCycle.cycle` does for "PRG doesn't change".
2. Induction over `xs`, up to the first touched read.
3. **The first touched read is that fetch.** For CPU reads: from the invariant of the trap image, which has to say for every row which addresses its instruction reads, dummy reads included.
4. For DMA reads: **not available.** The lifted machine has no `$4012`/`$4013` (`S/Machine.antt`, `apply_bus_op` looks at `$4015` only). It takes a new invariant of the console, "the sample address register holds only what the program stored", and a list of those stores in the certificate.
   Contra's table has `$F0` and `$F3`, so `$FC00-$FF10` (`src/bank1.asm`, `dpcm_sample_data_tbl`), outside the patch. But sound code `$FF`, by the author used after level 5's boss, reads past the table (`1:88DB` + `$94`: `03 75 97 18`) and plays `$E5C0-$E740`, 385 bytes, **the last of them the first patched byte.**
[I] 600 to 1,000 lines for 1 to 3, more for 4. And the step ends with a claim about the console's PC, which the trap image was meant to avoid. Hence:

## 1.4 Recommended instead: the cut theorem

State the claim about the original ROM and stop looking at the first *stop*. New file `P/BankTill.antt` [D]:

```
abbrev pub Cut : Type 0                      -- it sees registers and RAM only, so a tick can't change it
Cut = Regs → List ℕ → Bool
abbrev pub Fact : Type 1
Fact = Regs → List ℕ → Type 0

-- A gauge (P/BankGauge.antt) whose runs contain no window that starts at a stop. At a stop, Shown holds.
abbrev pub uncut : Cut → Fact → Gauge
uncut K Shown = record { Mark = ⊤; zero = tt; Asks = λ s. K s.regs s.ram ≡ true → Shown s.regs s.ram;
                         Fits = λ _ s _. K s.regs s.ram ≡ false; next = λ _ _ _. tt }

-- The console stood between two operations at a stop, not later than at c.
record Halted (K : Cut) (Shown : Fact) (n : Nes) (o : Output) (xs : List Input) (c : Point) : Type 0
    before after : List Input ; split : xs ≡ before ++ after
    a : Point ; there : Raw (root n o) before a ; on : Raw a after c ; between : boundary a.n.cpu ≡ true
    stop : K (regs_of_cpu a.n.cpu) a.n.ram ≡ true ; shown : Shown (regs_of_cpu a.n.cpu) a.n.ram

pub till : (k law device img b g d wait G) → (K Shown) → let seed = bank_power_on k img b in
    K seed.st.regs seed.st.ram ≡ false →                                                      -- the RESET window is no stop
    Covers k safe_instr img (both G (uncut K Shown)) seed g d wait → StackSafe g →
    (n : Nes) → (on : Boots k law device img b n) → (R : Reader (family …) G) → R.Inv G.zero n … →
    (o xs c j z y) → Legal xs → LegalInput j → Raw (root n o) xs c → nes_cycle_post c.n z c.out y j →
    changed c.n z ≡ true → g z.ram ≡ true → (d ≤ price wait c j) ⊎ Halted K Shown n o xs c
```

For Contra (`$C060` = `nmi_start`; numbers in hexadecimal):

```
door r m  = r.pc = E740
deep r m  = r.pc = C060  and  m[1B] = 0  and  r.s < X - 3           -- three bytes are already pushed
K r m     = door r m || deep r m
Shown r m = r.pc = E740 and m[18] = 5  →  r.x < 10 and m[04B8+x] = 3 and m[0528+x] = 11 and m[0578+x] = 0 and m[30] = 0
```

- `Shown` says that slot X runs routine 3, has type `$11` and HP 0, in level 1. It doesn't say who brought the HP to 0; by reading only the collision code does (`survey-risky-code.md`, 6.3).
- **Why it can be proved:** at the start of each window the walk over the console's cycles holds `Aligned`: equal RAM and registers (`S/R1.antt:390-396`). It tests K there, when the window is launched and the real `Point` is at hand. If K holds it returns `Halted`, otherwise it goes on as before.
- **What it takes** [I]: 400 to 600 lines. `Flight` is indexed by its `Reader` and carries the `Walk` of G (`P/BankFlight.antt`), and `Reader.keeps` can't give `Fits` for `uncut`. So `launch`, `suspended`, `commit`, `unfinished`, `finished`, and in `P/BankObserved.antt` `Active`,
  `granted`, `call`, `advance`, `last`, `walk`, `project` are copied, or generalised by a test beside the reader. No existing statement changes.
- **RESET:** in the first window the registers come from `RegLink`'s second case, not from the CPU's. Hence the premise on the seed.
- `boundary` (`S/R1.antt:296`): between two operations. An NMI may still come before the instruction at that PC, so `Halted` doesn't say "is fetched next".
- **Any K is sound,** a larger K only claims less. In the checker a row may end the search only if *all* its states satisfy K, and has to show `Shown` if *any* of them may.

Against the image step: one certificate for Lemma A and Lemma B, no sample addresses, no rows behind the stop, and the depth of nesting by the same theorem. The control changes too: the same certificate with K = "never" has to be refused.

**Final statement** (from `till`, section 5, and `unrom-launched`, `P/BankLaunch.antt`):

```
wall : (r p n) → Settings r p → Content r → IsContra r → r.header.mapper ≡ 2 → Reset p n → cart_new r ≡ Ok n.cart → OkState r p n →
    (o xs c j z y) → Legal xs → LegalInput j → Raw (root n o) xs c → nes_cycle_post c.n z c.out y j →
    changed c.n z ≡ true → past z.ram ≡ true → Halted K Shown n o xs c
```

In words: *if a frame ends past level 1, then earlier the program stood at `$E740` with a slot of type `$11`, routine 3 and HP 0 in level 1, or at `$E740` with `$18` not 5 (demos run under `$18` = 2; `Shown` says nothing there), or at a full handler's entry with S < X-3.*

It excludes every other route, wild jumps included, since those states too need an official opcode in ROM and "no goal". **It leaves open** all that follows a `deep` stop, a demo's stop, or the first door stop (the plan's Lemma C), and until pass 2 other RAM and RESET.

## 1.5 Two findings about the scope

- **Demos.** `game_routine_02` plays a level with recorded buttons, levels 1, 2 and 3 in turn (b7:810-822, `set_next_demo_level` b7:1119-1138), with `$1C`=1. So any whole-game invariant from power-on has to hold in the play of levels 2 and 3. The goals exclude
  demos, but the boss of level 2 also reaches `$E740` (`src/bank0.asm:2671`), in the abstraction if not in the game. So K stops there too, `Shown` says nothing about it, and `wall` has the words "or in a demo". To remove them one has to show that the recorded input
  ends first (`src/bank5.asm:100-180`; `$1F` is set at the `$FF`). That is an argument about progress, which sets and pairs can't express. Without a stop there, `level_routine_05` would raise `$30` even in a demo (b7:3257-3272).
- **A cheaper first version:** stop also at `set_next_demo_level` (`7:C41C`) with `$27` ≥ 1. Levels 2 and 3 then leave the invariant, and the disjunct becomes "sat through the first demo". That is easy to do on a console, so it is a step on the way, not the final claim.

# 2. Nested handlers (E4)

## 2.1 The facts

| Fact | Source |
|---|---|
| A full handler ends with `sta $1B` at `$C0AD`, then `pla tay pla tax pla plp rti` at `$C0AF-$C0B5`, 26 cycles. An NMI at one of these seven boundaries finds `$1B`=0 and starts a full handler | b7:336-349, bytes |
| The interrupted handler still needs only the bytes that lie on the stack: 7 before `$C0AF`, 3 before `$C0B5`. So a nesting costs 3 to 7 bytes | bytes |
| Every full handler starts at an NMI, nested or not, so its phase against the tick is always the same but for 0 to about 7 cycles | [I] |
| Second place: from `sta $2000` in the buffer drain (b7:2666-2720) to `inc $1B` (b7:324). It needs the drain to last a whole frame | `survey-risky-code.md` 5.2 |
| Work of a frame: median 15,136, maximum 39,434 in the corpus. Chosen scenes: up to 50,001, and 171 frames in a row over 29,780 | `docs/plan.md` B; `wt/share/heavy.txt` |
| Buttons reached depth 8, confirmed on `ratnes`. From depth 1 a state has about 5 ways to go deeper, from depth 2 about 2: **a chain can keep itself going.** Both pads move the work by 1,500 to 2,000 cycles in 50 to 250 steps | `NOTES.md` |
| Depth 10 by buttons, `depth-10-bridge.pads` on branch `nesting` (SHA-256 `3488ee7e…`): ten handlers suspended in frame 1793, 45 bytes. The chain of 8: 36 bytes | [T] |
| Statically a full handler pushes at most 39 bytes, a lag handler 24, both with the 3 of the interrupt: 63 together | `second-reading.md` 5.1 |
| Forced chains: harmless to depth 17, first jams at 18, `$18`/`$2C` changed from about 24 | `NOTES.md` (a what-if) |
| Lowest push in w2.pads and h-wall.pads: `$01DB`, so 37 bytes below `$01FF`, h-wall with a nesting of depth 1 in it | [T] |
| Below the stack: sound, `$0100-$0185`, and `$0190-$0196`, which the game also writes in ordinary play: `$0195`, `$0196` by the soldier generator (`src/bank2.asm:1701, 1703, 2076`), `$0194` at a level's start (b7:3071), the rest in the end sequence (`src/bank3.asm:1260-1564`) | `src/ram.asm:1190-1325`; `second-reading.md` 5.1 |
| With 96 or more bytes left on the stack those stores overwrite a return address. One path from there past level 1 has been read completely, with a made-up stack | `NOTES.md`, `DeepStack`; not a witness |

**What the lifted machine allows** (branch `tick-gap`). `until_tick` = d at a handler's entry, 28,400 at a tick, max(20,000, d-7) at an NMI's entry (`after_entry`). A pending NMI may wait. So a handler of W cycles, sample DMA not counted, can be hit in its
window if W ≥ d, and the next one starts with d' = max(20000, 28400 - (W - d) - 7). For constant W, starting at 20,000:

| W | 24,000 | 26,000 | 27,000 | 28,000 | 28,200 | ≥ 28,393 |
|---|---:|---:|---:|---:|---:|---:|
| Chain possible | 1 | 3 | 6 | 21 | 43 | no end |

The gauge `stale` (an NMI comes within two operations of its cause; `P/BankStale.antt`, no demand for a silent channel) removes the waiting; then a chain needs about 28,390 in every link. **Neither helps for frames above 28,393**, and Contra has long runs of those.
[I] So on this machine without a cut chains beyond 18 exist, a state that jams is reachable, `SafeAt` fails, and `BankClause` is false for Contra for large d. E3 is necessary and not sufficient.

## 2.2 The four options

| | Add to the machine | The checker needs | What makes it false |
|---|---|---|---|
| **(a) Any depth**, wrapped stack included | nothing | rows with an unknown stack page, sound variables arbitrary; every `rts`/`rti` through damaged bytes | **It is false.** `SafeAt` demands an official opcode in ROM at every state. Forced chains jam from 18; the toy's twin runs code at `$01C0` after its stack wrapped [T] |
| **(b) Exact timing** | an upper bound on the tick: the gauge `snug` (29,780/29,781 cycles; sprite DMA 513/514) without its demand for silence. `BankSnug*`, `BankClock`, `BankPace`, `BankRecent`, 1,060 lines. With samples its two sides differ by U ≈ 305 + 4 for each start, in every frame | a lower *and* an upper number of cycles per contract, and a relation between a frame's work and the state | A frame then links a chain if its work lies in [kT-U-7, kT+26+U]. **Buttons move the work by 1,500 to 2,000 cycles in steps smaller than U,** so for heavy states some choice always fits [I]. Even with U = 0 the search finds links. A bound from this may simply not exist |
| **(c) A weaker argument on runs** | as (b), or nothing if only "light" frames are used | a class C of frames, by a byte such as `$1A`, whose work is below 28,400 (`until_tick` > 0 at the window) or outside the interval of (b). Then depth ≤ the longest distance between two of C | "Light" classes: a run of 171 long frames, longer than any period of 128. "Outside" classes: any chain longer than the period. The chain of 10 already kills periods up to 10. **Cheap test:** the slack of all heavy scenes by `$1A` mod 8, 16, 32; if a class always stays 400 cycles off the window, (c) lives |
| **(d) Up to a depth, the rest open** | nothing | the cut of 1.4 at the entry of a full handler; contracts that hold for every stack depth (section 3) | nothing in the claim itself. It is only weaker: the open part is "S < X at a full handler's entry" |

**Recommendation: (d),** as far as a proof is wanted at all before the hunt has decided. A later bound on the depth, from (b), (c) or an exhaustive search, would remove a disjunct from `wall` without a new certificate. A chain below X turns the rest into the question what such a stack does, and that is `DeepStack`'s.

## 2.3 The number X

`need`: the most bytes that a full handler pushes below its own start, the interrupt's 3 bytes and a lag handler on top included, nested full handlers not. `floor`: the lowest address that a push may touch. X = floor + need - 1, for S before the interrupt's push. Every contract has its own `need`, and starts with S ≥ floor + need - 1.

| floor | need | X | Bytes for nestings | At 7 bytes each | At 3 each | The chain of 10 (45 bytes) |
|---|---:|---|---:|---:|---:|---|
| `$0197` | 63 | `$D5` | 42 | 6 | 14 | below X, so `deep` |
| **`$0186`, with the finer test** | 63 | `$C4` | 59 | 8 | 19 | covered |

- **The finer test [D].** A stack that reaches down to `$0186` runs over `$0190-$0196`. Two rules make that harmless to the proof:
  *Stores:* at depth j of a contract S is at least floor + need - 1 - j. So a store to a fixed address a in `[floor, $1FF]` hits a free cell, and changes nothing that is known, **if a ≤ floor + need - 1 - j.** Where a lag handler may come, need ≥ j + 24, so S ≥ `$19D`, and every store to `$0190-$0196` passes.
  *Loads* there give any byte. The table has the full set for these cells. By reading they are only compared or tested within the claim's scope (`src/bank2.asm:1699, 1897, 2022`, `src/bank1.asm:1310`); the end sequence comes after the first stop.
  It agrees with the what-if: damage begins at 96 bytes left, and this covers up to 59.
- **Why `$0186`:** the highest store of the sound code is `sta $0180,x` at `1:8590`, the only one with a base from `$0180` to `$018F` in code. X is the sound slot, 0 to 5: from the loop at `1:80D5` (`src/bank1.asm:170-206`), or from bits 0-2 of a byte of `sound_table_00` (`1:88E8`), which are 0 to 5 in all its rows. Read from the ROM's bytes.
- Below `$0186` the sound code writes into return addresses in every frame, so this method ends there. Between 59 and 95 bytes forced chains were harmless, but no rule here shows it.
- `need` has to be proved: the checker adds it up (3.5). Depth isn't a number in the certificate; K compares S, so cheap links are covered deeper than dear ones.

# 3. The checker (E4, E5)

## 3.1 Comparison

| | A. Extend the joint books | B. New top layer for invariants (**recommended**) |
|---|---|---|
| Reused | everything | `abs*.rt`, `typed.rt`, `typed_step`, `typed_law`, `typed_effect`, `typed_sum`, `typed_spot`, `typed_copy`, `typed_hint` with their proofs. They speak of one step from one row on one `prg` (`S/TypedStep.antt`, `Case`), and none tests the DMC |
| Must change | the 16 `Typed*` files that name `LStep`, `LRun`, `Quiet` or the ticks: `S/` Typed 183 lines, Edge 43, Gate 136, Joint 51, Place 146, Side 63; `P/` Edge 99, EdgeProofs 128, Gate 100, Joint 211, Line 149, Pass 133, Place 302, Runs 28, SwornProofs 236, Walk 130. Then `typed_{edge,side,line,fast,joint,book,pack,pass,gate}.rt` | nothing of these |
| Trouble | the books end in a v3 certificate (`Passage`, `LRun prg`, `GameBoundSafe`), which is NROM through and through. Two machines would run through all of it, and the Mario proofs must stay green | a second file format and host program |
| Of no use here | price, `d`, frames, gates, bonds, stray exits | - |
| Lost | - | several books over one table. Keep the argument `Own` in the row functions, so that this can be added |

Whole layer today: `S/Typed*` 1,315 lines, `P/Typed*` 6,709, `R/typed*` 5,957.

## 3.2 Files of B [D], sizes [I]

| File | Content | Lines |
|---|---|---:|
| `S/Span.antt` | rows, contracts, what they mean | 250 |
| `R/span_row.rt` | one row: instruction, tick, NMI, call, return, stop. Modelled on `typed_side.rt` (638) | 700 |
| `R/span_bank.rt` | the eight views, and the bank after a store | 120 |
| `R/span_file.rt` | format, on the compact form of `typed_pack.rt`; parts for threads | 300 |
| `P/SpanWalk.antt` | `TypedWalk` with the state's type as a parameter, no cost, and the third way to go on (3.4) | 200 |
| `P/SpanSlide.antt` | the slide lemma (3.5) | 700-1,200 |
| `P/SpanBank.antt` | `BStep` from `LStep` on the view, bank after a store. Uses `BankView`, `Unrom.seen-at` | 150 |
| `P/SpanRowProofs.antt` | `span_row.rt` is right | 900 |
| `P/SpanSound.antt` | all contracts right ⇒ `Closed` (section 5); the slide, step by step (3.5) | 500 |
| `P/BankTill.antt`, `P/BankForever.antt` | 1.4 and section 5 | 550-750 |
| `tools/spancheck` | host program | 300 |

**Changes of what exists,** due to E3 and needed by either design. Without them every row behind the first sample has `min_until_tick` = 0:

| Place | Change |
|---|---|
| `R/abs.rt:674` `next_min_until_tick` | 28,400 after a tick, whatever the DMC; `after_entry` for an NMI |
| `R/abs_step.rt:1052, 1103` | use them; `P/AbsStepProofs.antt` (3,229 lines), the tick and NMI parts |
| `R/abs_bus.rt:259-264` `finish` | no zero for an active DMC; charge `SAMPLE_COST` for a store to `$4015` that may set bit 4. New field `has_sample` |
| `R/fast.rt:877` | today the fast path gives up when the DMC is active, which is always in Contra |
| `R/abs_step.rt:760` `abs_step_rts_rti` | stays. The return rule (3.4) stands beside it |

## 3.3 A row

`Row` of `R/typed.rt` (known bits, sets, relations, limits), and besides:

- **`bank`**: a number below 8. The instruction is checked on `view unrom img bank`. A store at `$8000` or above needs an exact address and value; the new bank is the value AND, on a board with conflicts, the ROM's byte there in the old view
  (`uxrom_cpu_write_board`, `crates/cart/specs/Boards.antt`). Otherwise the row is refused. Same for a read-modify-write there. Whether the board has conflicts is a flag of the run; run it twice.
- **`links`**: pairs (cell now, cell at the contract's entry), cells being RAM, A, X, Y and P. "`$1FB` now holds the A of the entry." A link survives if its cell is not written and moves with loads, stores, transfers, pushes and pulls,
  by the rule of `typed_copy.rt`.
- **`min_until_tick`** as today: a row with 0 allows a tick. Only stretches that must not be interrupted need more: the beginning of a full handler up to the end of the sound code, and the whole lag handler. (Assumption T of `second-reading.md`, 5.4.)
- No `g`, no price.

**Facts of the table** hold in every state, as `Lawful` does (`S/TypedLaw.antt`). All cells from `floor` to `$01FF` have the full set, because at other depths other things lie there.

## 3.4 The interrupt contract

A contract has an entry row, `w` and `puts` as today (`S/TypedEffect.antt`), `need`, and end rows. A **routine** ends at an `RTS`, a **handler** at an `RTI`, both with S as at the entry. For a handler the registers, PC and the stack above come back as they were, the bank too if `keeps`.
Its end row `out` says the rest: the bank if not `keeps` (F: 1), `nmi_enabled`, `nmi_pending`, `nmi_inhibit`, `vblank`, strobe, shift registers, `dmc_active`, `min_until_tick`.

```
-- s: the state that is interrupted. t: the state behind the handler's RTI.
abbrev pub Back : Table → Handler → BState unrom → BState unrom → Type 0
Back w h s t =
    (t.st.regs ≡ s.st.regs)                                                   -- A, X, Y, S, P and PC
    × ((a : ℕ) → 256 + s.st.regs.s < a → a < 512 → get_or t.st.ram a 0 ≡ get_or s.st.ram a 0)
    × Effect w h.w h.puts s.st t.st                                           -- h.w marks floor to 1FFh as well
    × (h.keeps ≡ true → t.cart ≡ s.cart) × (h.keeps ≡ false → t.cart.bank ≡ h.out.bank)
    × OthersIn h.out t.st                                                     -- StateInAbs without registers and RAM

-- Good: SafeAt on the view, Lawful, not the goal, and Shown at a stop. go: an instruction or an NMI from a state that is no stop, or a tick.
abbrev pub Serves : … → Handler → Type 0
Serves img w K h = (s u z : BState unrom) (es : List LEvent) →
    Lawful w s.st → When h s → floor + h.need ≤ 256 + s.st.regs.s + 1 → StepNmi (view unrom img s.cart) s.st u.st → u.cart ≡ s.cart →
    Walk (go img K) u es z →
    Good img w K z ⊎ ((t : BState unrom) × (rest : List LEvent) × (length rest ≤ length es) × Back w h s t × Lawful w t.st × Walk (go img K) t rest z)
```

**For Contra:**

| | Full handler F | Lag handler L |
|---|---|---|
| `When` | `$1B`=0, S ≥ X (else it is a stop) | `$1B`≠0, and the shell's bank |
| Writes | anything the table allows, stack below its start | `$0100-$0185`, `$E0-$EF`, `$07ED`, `$1B` (net nothing), stack below its start |
| `keeps` bank | no; bank 1 is mapped at the end. What it interrupts must not use bank 0 to 6 before it loads one | yes |
| `out` | NMIs on, pending **any**: an edge during its `rti` is taken in the interrupted code | NMIs on, none pending while `min_until_tick` > 0; pads and flag any |
| Calls | L in every row with `$1B`≠0 where an NMI can be pending, **and itself** in its window | nobody, if it ends in 20,000 cycles |

- **One L for each bank, but only its shell.** The bank's number lies on the stack, and the store that restores it needs an exact Y. So L's shell, some 40 instructions, is written once for each of the 8 banks with the number known.
  Its sound code is a routine contract of its own, entered with bank 1 and shared by all shells: it leaves the cells above its S alone, so the number stays known in the shell. No new rule is needed.

**How a row passes with NMIs on.** The test is whether `nmi_pending` may be true and `nmi_inhibit` false (`StepNmi`, `S/Machine.antt:460-463`), whatever `nmi_enabled` and `min_until_tick` say. If so, the checker
1. picks the handler by `$1B` and the bank, and checks the stack sum of 3.5;
2. forgets every byte of `w` and every fact about one, unless `puts` implies it. The only exception: **stack cells above S** keep theirs, by `Back`'s second line: return addresses, pushed registers and the links on them;
3. replaces all fields that `out` speaks of by `out`'s, the bank included if not `keeps`;
4. looks for a listed row that covers the result.

In game code the row itself covers it: NMIs on, pending, flag and pads any, `min_until_tick` 0. So **an NMI adds a test and, as a rule, no row.** A row that knows more, such as "NMIs off, one still pending", needs a second row behind the handler. In the books each NMI successor
must be a listed row of the handler itself (`R/typed_edge.rt:67-88`), and `RTI` needs exact bytes (`R/abs_step.rt:797`).

**In the walk** (`S/TypedWalk.antt`): a row goes on by `Takes` (every event leads to a row) or by `Calls` (it stands at the entry of a contract). New third way, `Stirs`: every event but the NMI as in `Takes`; the NMI enters a handler, and after `Back` the state is in a listed row.
Contracts may already call themselves; the induction is on the length of the run (`P/TypedWalk.antt`, `all_courses`), so F calling F needs no new idea. `step_course` gets a case that looks like `call_course` with one step before it.

**Routines:** only the return address is new. The link "return bytes are those of the entry" replaces the exact address, so one contract serves all callers. The 12 `jsr run_routine_from_tbl_below` pull their own return address and stay as rows of the caller (b7:1918-1933).

## 3.5 Rows shared between stack depths: the slide lemma

A contract is written once, as if it began at S = `$FF`. A real state s that began at S = `$FF` - k is compared with `slide k s`:

| Cells of page 1 | in `slide k s` |
|---|---|
| below `floor` (sound) | as in s, not moved |
| `floor` to S + k | free stack, open. They hold what s holds at the same address, so a load by a fixed address reads the same, even where that cell is in use in s |
| above S + k | those of s, moved up by k |

**No row holds a known bit, set, relation or link on a cell from `floor` to its S.** The checker tests this at every row; so a row behind a `PLA` drops what `abs_step` still knows of the pulled cell. The slide needs it: `u` and `slide k t` below differ in those cells.

```
slide-step : (prg k s e t) → LStep prg s e t → Apart prg s → (no pull beyond the start) → StackIn k s →
    (u : LState) × LStep prg (slide k s) e u × SameButFree u (slide k t)              -- ignores floor to the slid S
    × ((a : ℕ) → 511 - k < a → a < 512 → get_or t.ram a 0 ≡ get_or s.ram a 0)       -- nothing above the start is written
```

- **`Apart`** is a test of each row: opcode not `TSX`/`TXS`, and no effective address, over the set of the index, in `[floor, $1FF]` or its mirrors, but for fixed addresses under the two rules of 2.3. The sound code's `$0100,x` lies below `floor`. Contra has no `TSX` and one `TXS` (b7:240).
- **The root contract isn't slid:** it begins at RESET, k = 0, S exact. It has the `TXS`, and `clear_memory` (b7:442-455) stores to `$0100-$01BF` under it; its rows only need the store clear of the cells above S.
- **The slide is applied step by step** inside `SpanSound`, not to finished contracts: `deep` reads the real S, so K isn't the same for s and `slide k s`. The checker never decides `deep` on a row. For F the premise S ≥ X of `Serves` is "not `deep`" at its entry; for L it comes from the sum below.
- The rows' checks run on `slide k s` with **today's `abs_step`, unchanged**, S exact. That is why a lemma is better than an abstract stack pointer.
- Proof by the addressing mode. For the modes without the stack, `R1Bus.both` (`P/R1Bus.antt:280`), used once for each of the two memories with the same bytes read, gives equal registers, trace and cycles. Seven stack operations (`PHA PHP PLA PLP JSR RTS RTI`) and the NMI by unfolding.
- **The stack sum:** a row at depth j with a push needs `need` ≥ j + 1; a call to a contract h, or an NMI that enters it, needs `need` ≥ j + h.need. F entered from F's window isn't added, because K guards it. And X - `need` + 1 ≥ `floor`.

## 3.6 Where `DmcSilentAt` can go

- `Quiet` (`S/Typed.antt:135`), `Line` (`S/Routine.antt:27`), and the tests in `typed_edge.rt:25`, `typed_line.rt:140`, `typed_fast.rt:182`, `typed_side.rt:263, 432`, `routine.rt:161, 246`, `hold.rt:35`: leave them. They serve the Mario books. B has its own `Good` without it.
- The theorem about the console needs nothing: neither the DMC flag of a certificate nor `DmcSilentAt` is a premise of `BankBound`, and `R1Goals.antt` says the same of its `Clause`.
- Pads: `dmc_active` stays sticky, so reads of `$4016`/`$4017` give any bit 0 (`S/Machine.antt`, `joy_port_exact`). Harmless: Contra's buttons are free anyway.

# 4. The toy (E5)

Built and run [T] with `ca65`/`ld65` 2.18 and our core. `COARSE` and `FINE` tune the delay so that the work of a long frame ends in the window.

| Build (`-D`) | SHA-256 | On our core, A held for 600 frames |
|---|---|---|
| **TRUE**: `COARSE=23 FINE=253` | `182ad5b4…` | nests 298 times, first in frame 4 at 7:C052. Lowest push `$01F3`. The goal byte stays 0 |
| **EVERY**: also `EVERY=1` | `8b7c2c61…` | a chain without end: the stack wraps in frame 69. If A is let go in frame 100, code runs at `$01C0`. If in frame 30, 27 nestings unwind without harm |
| **PEEK2**, **PEEK4**: `PEEK=2` or `4` | `63e730cb…`, `631044e0…` | they differ in one byte of bank 3, read at `$BF00`. PEEK4 writes the goal in frame 3 |

EVERY is the reason why a checker without a cut has to refuse it, and with K = "`nmi` with BUSY=0 and S < X-3" may accept it.

```
BUSY = $10      ; like Contra's $1B                   lda #0                                        rts
IDX = $11       ; 0 to 3                              sta $4016                             nmi:    pha
TURN = $12      ; logic frames                        lda $4016                                     txa
RND   = $13                                           and #1                                        pha
SLOTS = $40     ; 4 bytes                             beq done                                      tya
GOAL = $44      ; the goal: is it 1?                  ldx #COARSE                                   pha
  .segment "B0"                                       ldy #FINE                                     lda $2002
  .byte 0                                     wait:   dey                                           ldy BUSY
  .segment "B1"                                       bne wait                                      bne lag
  .byte 1                                             dex                                           inc BUSY
  .res 15, $FF                                        bne wait                                      ldy #1
sound:  lda #$0F        ; $8010, bank 1       done:   rts                                           jsr setbank
        sta $4015                               .segment "B3"                                       jsr sound
        sta $4010                             banks:  .byte 0, 1, 2, 3                              ldy #2
        lda #$FE                              reset:  sei                                           jsr setbank
        sta $4012                                     cld                                           jsr game
        lda #$01                                      ldx #$FF                                      lda #0
        sta $4013                                     txs                                           sta BUSY
        lda #$1F                                      lda #0                                out:    pla             ; window $C051-$C056
        sta $4015                                     sta BUSY                                      tay
        rts                                           sta IDX                                       pla
  .segment "B2"                               w1:     bit $2002                                     tax
  .byte 2                                             bpl w1                                        pla
  .res 15, $FF                                w2:     bit $2002                                     rti
game:   ldx IDX         ; $8010, bank 2               bpl w2                                lag:    lda $8000       ; the bank's number
        lda #1                                .ifdef PEEK                                           pha
        sta SLOTS,x     ; the indexed store           ldy #3                                        ldy #1
        inx                                           jsr setbank                                   jsr setbank
        cpx #4                                        lda $BF00       ; bank 3, seen low            jsr sound
        bcc keep                                      sta IDX                                       pla
        ldx #0                                .endif                                                tay
keep:   stx IDX                                       ldy #1                                        jsr setbank
        inc TURN                                      jsr setbank                                   jmp out
.ifndef EVERY                                         lda #$80                              .ifdef PEEK
        lda TURN                                      sta $2000                               .res $3F00-(*-banks), $FF
        and #1                                idle:   inc RND                                 .byte PEEK
        beq done                                      jmp idle                              .endif
.endif                                        setbank:                                        .segment "VEC"
        lda #1                                        lda banks,y                             .addr nmi, reset, reset
        sta $4016                                     sta banks,y
```

Header: iNES, 4 × 16 KB PRG, CHR RAM, mapper 2 (`4E 45 53 1A 04 00 20 00`, then zeros). Banks 0 to 2 at `$8000`, bank 3 at `$C000`, unused bytes `$FF`. The three columns are one source file, from left to right.

## 4.1 The true invariant of TRUE

**Table:** BUSY {0,1}; IDX {0..3}; `$40-$43` {0,1}; GOAL {0}; TURN, RND and page 1 any; all other bytes {0}.

| Contract | Entry | Effect and end | `need` |
|---|---|---|---:|
| Root (no end) | reset, any bank | NMIs off up to `sta $2000`. In `idle` bank 1 or 2, `min_until_tick` 0: an NMI enters F0 or F1 by TURN's bit 0 | - |
| `setbank` for Y = 1, 2 | Y exact | bank = Y | 0 |
| `sound` | bank 1 | no RAM; sample cost 4 counted | 0 |
| `game0` / `game1` | bank 2, TURN even / odd | IDX, one of `$40,x`, TURN. `game0` may wait, `min_until_tick` 0 in its loop | 9 / 0 |
| L | BUSY=1, bank 2 | keeps the bank; writes no RAM but its stack; `out`: none pending, `min_until_tick` ≥ 19,000 | 9 |
| **F1** (short) | BUSY=0, TURN odd | TURN even. `min_until_tick` stays above 0 to the `rti`, about 190 cycles after the entry [T], so its window has no NMI; `out`: **none pending**, `min_until_tick` ≥ 19,000 | 8 |
| **F0** (long) | BUSY=0, TURN even | L wherever BUSY=1. In the window TURN is odd, so an NMI enters F1. Behind it the window has a second set of rows: TURN even, none pending, `min_until_tick` ≥ 19,000 - 26 | 17 |

F0's 17 = 3 (interrupt) + 3 registers + 2 (`jsr game`) + 9 of L. With F1 on top it is only 6 + 8. L = 3 + 3 + 1 + 2. So the depth is at most 2, and no cut is needed. For EVERY there is one F, which enters itself; it passes only with the cut.
Used from the design: bank per row, bank store, links of A, X and Y, `Back` with `out`, return rule, slide lemma (F1 at two depths, L at two places), recursion, sample cost.

## 4.2 False certificates, one error each

| # | Change against the true one | Must be refused at |
|---|---|---|
| 1 | **Missing NMI:** the row at `wait` claims `min_until_tick` 1 forever, so no L | the loop's `dey`: the successor has less |
| 2 | **Missing NMI:** F0's window has no handler for the NMI | `$C051` |
| 3 | **Wrong bank:** the row behind `sta banks,y` with Y = 2 says bank 1 | that row |
| 4 | **Bus conflict:** image with `sta banks+1,y`, which for Y = 1 stores 1 where the ROM has 2 | that store, when run with conflicts (bank 0). Without conflicts it must be accepted |
| 5 | **Stack:** `need` of F0 is 16 | the row in `game0` that lets L in |
| 6 | **Stack:** EVERY without the cut, F with any `need` | F's window, `need` ≥ 6 + `need` |
| 7 | **Changed byte at `$8000`:** PEEK2's certificate on PEEK4 | `lda $BF00`: A is 4, IDX leaves its set. A checker that takes `$BF00` from a flat image misses it |
| 8 | **Index:** image with `cpx #5` | `stx IDX`: 4 is outside IDX's set. If the set says {0..4}: the store to `$44` meets the goal |
| 9 | **Register not restored:** image with `nop` for the `tay` at `$C052` | the `rti`: no link for Y |
| 10 | **Write not listed:** L's `w` without the byte that an image with `inc $20` in `lag` writes | that `inc` |
| 11 | **Sample cost:** `min_until_tick` behind `sta $4015` higher by 4 | that row |

**What TRUE doesn't exercise, so a second program is needed** [D, not written]: TRUE with these four changes, its true certificate, and the false ones below.
(i) L does `lda $14 / eor #1 / sta $14`, listed as {0,1}, and `game` reads `$14`. (ii) `game` does `inc $0195`, as the soldier generator does. (iii) `game` is reached as in Contra: `jsr go`, there `jsr pick` with a pointer behind it, and `pick` pulls its return address. (iv) F maps bank 1 again before it clears BUSY, so L comes in two banks.

| # | False certificate | Must be refused at |
|---|---|---|
| 12 | `game`'s row knows `$14` = 0 across an NMI | step 2 of the row test |
| 13 | F0's second set of window rows claims "none pending", with `out` of F1 "any" | step 4 of the row test |
| 14 | image with `tsx`, or with `lda $01F0` | `Apart` |
| 14b | a row behind a `pla` that still knows the pulled cell; a window row behind F with the old bank | the row's test of free cells; step 4 |
| 15 | floor `$0186`, and a `need` of `game` below j + 16 at the `inc $0195` | the store's rule in 2.3 |
| 16 | image that changes its return address (`pla / clc / adc #1 / pha`) before an `rts` | the `rts`: no link |
| 17 | L claims `keeps`, the image leaves out the last `jsr setbank` | L's `rti` |
| 18 | a row ends as a stop though only some of its states satisfy K | that row |
| 19 | a `Shown` that is false at the stop; the goal met at the stop itself | the stop |
| 20 | GOAL = 1 at the start | the start, which isn't in the root's entry |

Must be accepted: TRUE, with and without conflicts; PEEK2; EVERY with the cut; the second program.

# 5. From a closed invariant to every d

```
record Closed (img : List ℕ) (K : Cut) (Shown : Fact) (g : GoalPred) (seed : BState unrom) (I : BState unrom → Type 0) : Type 0
    start : I seed
    keeps : (s t) (e : LEvent) → I s → K s.st.regs s.st.ram ≡ false → BStep unrom img s e t → I t
    safe  : (s) → I s → SafeAt safe_instr (view unrom img s.cart) s.st
    calm  : (s) → I s → g s.st.ram ≡ true → ⊥
    shown : (s) → I s → K s.st.regs s.st.ram ≡ true → Shown s.st.regs s.st.ram

pub covers : Closed img K Shown g seed I → (d wait) → Covers unrom safe_instr img (both G (uncut K Shown)) seed g d wait     -- G = plain
pub never  : ((d : ℕ) → (d ≤ price wait c j) ⊎ H) → H                     -- take d = 1 + price wait c j
```

- **`covers`:** induction over `Walk` (`P/BankGauge.antt:38`). A window is at most a tick, an operation, a tick (`renewed`, `P/BankActions.antt:34-36`); `realize` (`:84`) turns it into a `BRun`. `keeps` serves the first tick and the operation. If the operation arrives at a stop, `keeps` can't take the last tick.
  So a lemma is needed: **a tick changes nothing that is asked.** `tick_state` touches `vblank`, `nmi_pending`, `until_tick`; K, `Shown` and g see registers and RAM, and `SafeAt` depends on registers, RAM, ports and `dmc_active` (`MemAgrees`). `Covers.last` is the same with `finish-run`. About 150 lines [I].
- **`never`:** one line. Without a cut the same argument gives "the goal is never met" from `BoundFrom n g d wait` for all d.
- **`Closed` from the checker:** with recursive contracts I isn't a set of rows. Take I s = "some run without a stop leads from the seed to s". `start` and `keeps` are then trivial, and `safe`, `calm`, `shown` are what the walk theorem says of every run (`Good`, 3.4) for the root contract, which has no end.
  So `keeps` costs nothing and all the work is in `SpanSound`. For `Shown`: at the row for `$E740` it follows from the row's sets, X in 0..15 and the relations of the slot's type and HP; that is Lemma A.
- **Any RAM** (pass 2): the seed becomes `bank_power_on_with unrom img b ram` (branch `tick-gap`), and `start` has to hold for every `ram`. `gauged-with` there has the same shape, so `till` should be written over it from the start.

# 6. How large would Contra's certificate be?

| Quantity | Value | Basis |
|---|---|---|
| Instructions in the source | 14,648 | count over `src/bank0-7.asm` |
| Places that ran | 7,074 (bank 7: 3,815; 1: 1,044; 0: 1,015; 2: 628; 6: 469; 3: 103) | [T] w2.pads and h-wall.pads, from power-on to the first screens of level 2 |
| Places in the invariant | 9,000 to 11,000 | [I] plus game over, continue, levels 2 and 3 in demos |
| Rows per place | 30 to 150 | [I], **the weakest number.** Mario's bonus room, one section: 350,219 rows in 5,042 contracts (`wip/smb-1-1/bonus-room/README.md`). Its number of places isn't known |
| **Rows** | **0.3 to 1.7 million** | product |
| File | 13 to 70 MB | 42 bytes a row (43,061,277 B for 1,028,602 rows, `docs/optimality.md`) |
| Check | 0.5 to 6 minutes on one thread | 93 to 220 µs a row in upstream's runs, plus the NMI test |

**Assumptions:** one contract for each routine, whoever calls it (return rule) and however deep (slide lemma); NMIs add rows only where a row knows more than `out` allows; the 16 enemy slots are one X with a set, not 16 copies; no cycle counts in rows except in the two stretches of 3.3; the lag handler's sound code is counted once, its shell 8 times; relations "type and routine of slot s" as 16 pairs of the table. If the slide lemma fails, multiply by the number of stack depths, some 45 to 90. If slots have to be told apart, by up to 16 in bank 0 and part of bank 7.

**The three things most likely to sink the route**

1. **A chain below X by buttons.** With X = `$D5` it has happened; with `$C4` it takes 15 more bytes. Then `wall` is true and says too little, and no better certificate can help: if `DeepStack`'s path can be made with buttons, the claim is false. The hunt comes first, and this route's value depends on its outcome.
2. **The invariant doesn't close with sets and pairs.** Candidates: the draw list at `$0700` and its length `$21`, with three writers that test nothing (`survey-risky-code.md` 3.2), the same kind of list that keeps Mario 1-1 open; the sound pointers `$E0-$EF` through a script with loops and calls;
   Lead 2, where the lag handler leaves `$07ED` wrong and the bank unknown after `init_APU_channels` (b7:527), so all code behind its callers has to hold for bank 1 too; the demos' levels 2 and 3, where one routine of level 3 advances another slot unchecked (`second-reading.md`, 3). Each can cost a relation that the domain lacks.
3. **Soundness of the two new rules.** The review found the first version of the interrupt rule unsound, so expect more of that kind. The slide lemma goes through every addressing mode, and E3's change reaches into `AbsStepProofs`. Both are ordinary, but large, and nothing can be accepted before they stand. Early test: prove `slide-step` for `LDA zp`, `STA abs,X`, `PHA` and `JSR` before anything else.

Also open: the lag handler, and the full handler up to the end of its sound code (draw list included), have to end within 20,000 cycles *in the abstraction*, although their loops run over lists in RAM and ROM. Otherwise a lag handler runs the sound code on top of itself.

**Order of building:** (1) `till`, `uncut`, `never` with `past`, `door`, `deep`: E2, needs no checker. (2) `slide-step` for the four instructions. (3) E3's changes in `abs*.rt`. (4) `span_*` with TRUE, the second program and the false certificates, written by hand in Python as in `tests/test_lift_joint.py`. (5) `SpanSound`.

# 7. What was run

The files are gone; the listings above are complete (reassembled from this file, the four hashes agree). `contra` = `wt/search/crates/target/release/contra` as of 2026-12-25 15:59. Default console. Nothing was compared with `ratnes`: **repeat the toy there before it is used.**

| What | Command |
|---|---|
| Toy | `ca65 -D COARSE=23 -D FINE=253 toy.s -o t.o`, `ld65 -C toy.cfg t.o -o true.nes`, then `contra replay a.pads --rom true.nes --other-rom --stack --watch 0044-0044`; `a.pads` = 600 lines `01 00` |
| EVERY let go | the same with 100 or 30 lines `01 00` and 50 lines `00 00` |
| Trap image | `contra replay wt/share/w2.pads --rom trap.nes --other-rom --watch 0030-003B --stack`; the original without `--rom` |
| Places, lowest push | `contra replay wt/share/{w2,h-wall}.pads --map FILE --stack` |
| Chains of 8 and 10 | `contra instructions wt/nesting/evidence/nesting/depth-10-bridge.pads --frames 1780-1795`, the lines at `7:C060` and `7:C0B5`: S there is the handler's start - 3 |

**Least certain:** the static `need` of 63, from a draft; that none of the console's invariants gives a sample's DMA address (1.3, step 4); that `BankClause` is false on the new machine (2.1); the sizes in 3.2 and the rows per place in section 6.

# 8. What the review corrected

| # | Finding | Done |
|---|---|---|
| 1 | `Back` was silent on `nmi_pending`, `vblank`, ports, `dmc_active`; as written the interrupt rule was unsound | `out`, and a row test over all fields (3.4). For F "none pending" would be false, so `out` is a row and not a fixed list |
| 2 | The row test refused every row in a routine | cells above S are exempt, pulled ones forgotten (3.4) |
| 3 | floor `$0182` can't be had | those lines are gone. The cause is the stores to `$0190-$0196`; with the finer test of 2.3, found sound in the second look, `$0186` can be had: the stores then hit free cells only. The sound arrays end at `$0185`, not `$0181` |
| 4 | Depth by buttons is 8, not 5, and may lie in `deep` | corrected. Measured: the chain of 8 costs 36 bytes and lies **above** X = `$D5`; the chain of 10, made since, lies below it (2.1, 2.3) |
| 5 | `clear_memory` and the `TXS` against `Apart` | the root isn't slid (3.5) |
| 6 | One L for all banks contradicts the store rule | a shell for each bank, the sound code once (3.4). This needs neither of the two ways that the review offers |
| 7 | K and the slide; which cells move | 3.5: table of cells, slide step by step |
| 8 | `Shown` was weaker than "destroyed" | routine 3 and `$30`=0 added, and `past` without `$1C` (1.2, 1.4) |
| 9 | `till`: late tick, type of `Cut`, RESET window, size, place of the test | 1.4, section 5 |
| 10 | Missing false certificates | 12 to 20, 14b and a second program (4.2) |
| 11 | `BankGauge.antt:46`, hash of the branch's diff | line 38; `6c032cea…` |
| 2nd look | A row could keep facts on free stack cells, on which the slide and the finer test fail | forbidden at every row (3.5) |
| 2nd look | F doesn't restore the bank, but the row behind it kept the old one | `out` has the bank; `Back` and step 3 to match (3.4) |
| 2nd look | step 1 (bank), step 2 (`$07ED` lies above S), "NMIs add no rows", `$18` not 5 | 3.4, section 6, 1.4 |
| 2nd look | the bound of the sound arrays was not checked | checked from the bytes, holds (2.3) |
| - | Demo cut at `set_next_demo_level`; what `wall` leaves open; direction of K | 1.4, 1.5 |
