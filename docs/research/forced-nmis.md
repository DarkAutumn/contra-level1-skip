Reviewed by fable on 2026-12-26 at `706966d`, the code with it; corrected afterwards (section 8), and the corrections not reviewed again. Runs at `8c05c85`, the added ones at the commit that brings this file.

# One NMI more, before every instruction

Step 1e of `docs/proof-plan.md`: where does the proof need cycle counts, if it lets NMIs come anywhere?
2026-12-26, branch `forced`. ROM `baserom.nes`, SHA-256 `26541a55…5519`; places and names from `contra.dbg`.

**These NMIs are FORCED: a what-if on our core, never a witness.** Most of the places are out of a real NMI's reach. `ratnes` can't repeat the runs, since no input makes them.
Labels: TESTED = runs of our core, commands in section 7. READ = from bytes or source. INFERENCE = nothing tests it.

## 1. Answer

**Timing is needed in two stretches of code.** One is code safety, the other the length of the draw list.

| # | No NMI may come | What happens otherwise | Least fact that rules it out | How sure |
|---|---|---|---|---|
| **A** | while a tick of the sound is about to jump through `$E4/$E5`: before one of **ten instructions**, `1:8279 827C 827E 8281 8283 8285` and `1:8497 849A 849C 849F` | the CPU runs data. Jams, and **in 3 runs stage 1 counts as over** (`$2C`=08), two of them with one player, by opcodes that aren't official (section 3) | no NMI from a handler's start to the last such jump of its tick: at most **17,984** cycles after a full handler began, **9,960** after a lag handler | that these ten go wrong: TESTED and READ. That no other place in the tick does: TESTED, and READ for the reason |
| **B** | in the handler's head after the list is drained: `7:C07E-C090` and what it calls, `7:C0F7-C116` | the next frame's list is added to the last one's. One NMI is harmless. **Four on top of each other hang the game** while level 1 is set up | no NMI in the first **8,555** cycles of a full handler (17,984 less the tick's 9,429) | the hang: TESTED. That one NMI is harmless: TESTED for lists up to `$74` bytes. In play of level 1 the worst is `$88` by reading (section 5) |

The bounds come from `second-reading.md`, 5.4: two NMIs are at least 27,497 cycles apart, and a script gave the longest tick. **I did not count them again.** They hold for well-formed sound data and for a list without a count of 0.

**Nowhere else in what ran.** 2,815,842 runs, before 8,693 of the program's 14,640 instructions: outside of A no wild PC, no jam, no hang and no new value of `$18 $2C $30 $3B`, but for the bank race, which is C. The 539,000 added runs (section 6) agree.

| # | Not a matter of timing | Why |
|---|---|---|
| **C** | the bank race in `init_APU_channels` | an NMI can really come there, when a frame overruns. In level 1 it does harm at two calls, `7:E740` and `3:BF81`, both after the door is destroyed. At the other calls that ran, bank 1 stays mapped and nobody minds (section 4) |

**What this changes in the plan** (its section 2, "no cycle counts, except in the handler's head, the sound code and the lag handler"):
- **Lag handler:** only its tick needs a count. Around it, an NMI is harmless before each of the 43 instructions.
- **Head:** not before `7:C11F`. There a nested frame is just a frame more.
- **Sound code:** ten instructions, not all of it. Everywhere else the NMI only spoils the music, and no content of the sound's cells makes a tick run wild (section 3). So the map may leave `$0100-$0185` open.
- **The snag:** to show that no NMI comes before those ten, one has to count through the tick, and its loops end only because the streams of notes are well-formed. **Without facts about the streams there is no bound**, and the facts are lost with the first NMI in a tick. So A costs the streams' invariant too.
- **Decided by Main, 2026-12-26:** T1 counts cycles for A, in a part of its own. That part shows that `$E4/$E5` always holds an address of the two tables at the jumps, and all others rely on it. B is counted only as far as A needs it: a hang of the game is harmless to a claim about safety.

## 2. The table

| At work | Place | NMI does | Places | Runs | Long | Outcome |
|---|---|---|---|---|---|---|
| Idle loop, end of the reset code | `7:C057-C05D`, `7:C0F4 C0F6` | a frame | 6 | 2,491 | 2,491 | a frame more |
| Head before the drain | `7:C061-C06D`, `7:C117-C11F` | a frame | 13 | 25,961 | | a frame more |
| Head, NMIs just switched off | `7:C122` | a frame | 1 | 1,997 | | a frame more, and NMIs are on again for a while (section 5) |
| **Head after the drain** | `7:C07E-C090`, `7:C0F7-C116` | a frame | 22 | 38,638 | | **list up to twice as long** in 97% of the runs, else a frame more. No harm with one NMI |
| **Own tick, the ten** | `1:8279-8285`, `1:8497-849F` | a tick | 10 | 6,992 | 743 | **wild 2,088**, jam 1,415, hang 21, flags 83 |
| Own tick, elsewhere | bank 1, `play_sound`, bank switch | a tick | 690 | 1,016,663 | 65,369 | same or other music |
| Own tick, in `play_sound` | the same | nothing | 190 | 105,279 | 23,898 | same music |
| Game's work | 7,719 places, banks 0, 1, 2, 3, 5, 6, 7 | a tick | 7,719 | 562,917 | 496,137 | a tick more |
| `play_sound` in it | bank 1 and 7 | nothing | 207 | 136,775 | 35,919 | nothing at all |
| `init_APU_channels`, as it was | `7:C183-C192`, `7:C13F-C16A`, `1:8673-8750` | a tick | 78 | 7,102 | 2,963 | a tick more |
| **The same, the tick starts a sound** | | a tick | 78 | 7,102 | 2,285 | **wild 928**, all from `7:E740` and `3:BF81` |
| Pulls at the end | `7:C0AF-C0B5` | a frame | 7 | 13,979 | 693 | a frame more |
| Lag handler around its tick | `7:C061-C06B`, `7:C0B6-C0DB`, `7:C104-C116`, pulls | a tick | 43 | 68,477 | 12,115 | a tick more |
| **Its tick, the ten** | as above | a tick | 10 | 2,026 | 328 | **wild 498**, jam 204, hang 3, flags 70 |
| Its tick, elsewhere | | a tick, or nothing | 717 | 819,443 | 110,692 | same or other music |

- **Wild** = an instruction that isn't in the program: no instruction begins there by `contra.dbg`, or its opcode isn't official. **Flags** = `$18 $2C $30 $3B` take values that they don't have in the run without the NMI. **Hang** = no logic frame ends for 60 frames.
- **At once:** as the interrupted logic frame ends, all RAM is compared with a run in which the same NMI comes at a harmless place: just after the tick, or in the idle loop. "A tick more", "a frame more" mean that **no byte of the game's differs**, but for the exceptions below.
- **Later:** a long run goes on to 600 frames after the frame of the NMI. 756,452 of the runs are long. A run that comes to a state in which another was before (all RAM but dead cells, CPU, PPU, APU, cycle) takes over what became of that one.
- **Not compared at once:** 1.9% of the runs, in which a sample's DMA changed what the game read from the pads, or the next real NMI came to another place, since all is a little later. They were still watched for what is wild.
- **Flags in time order.** In these runs a value of the flags counts as new if the run without the NMI never has it. A value that comes too early was not seen, nor an early end of the stage in a scene that destroys the door later. So I ran the 15 states before and at the wall once more, with every change of a flag compared by instruction and values, and
  "stage 1 over" wherever `$3B` was not set by `7:EAF3` before: **the same two runs of `wall-all` and no other,** and no other change outside of A and C. The command now does this.
- **Left out of the comparison without a count** in the first runs: those whose run to compare with stopped. They count as not compared now. A real NMI whose edge falls into the first four cycles of a forced one is served with it. The stack above the pointer is not compared, only the pointer.
- **Left over:** in 26 runs the stack pointer differs and in 87 the music (head and pulls), all in heavy scenes. I looked at five: the next **real** NMI came to another of the seven places at the pulls, or to the other side of a `play_sound`. INFERENCE that the rest is the same.

**The ten, by instruction** (own tick and lag handler's):

| Before | Runs | Wild | Jam | Hang | Flags | Stage 1 over |
|---|---:|---:|---:|---:|---:|---:|
| `1:8279` | 1,087 | 91 | 3 | 0 | 0 | 0 |
| `1:827C` | 1,087 | 91 | 3 | 0 | 0 | 0 |
| `1:827E` | 1,087 | 350 | 86 | 0 | 3 | 1 |
| `1:8281` | 1,087 | 350 | 236 | 3 | 46 | 0 |
| `1:8283` | 1,087 | 350 | 239 | 3 | 46 | 0 |
| `1:8285` | 1,087 | 350 | 239 | 3 | 46 | 0 |
| `1:8497` | 624 | 189 | 155 | 0 | 0 | 0 |
| `1:849A` | 624 | 189 | 155 | 0 | 0 | 0 |
| `1:849C` | 624 | 313 | 251 | 5 | 7 | 1 |
| `1:849F` | 624 | 313 | 252 | 10 | 5 | 1 |

## 3. A: the sound's own tick

**Mechanism, READ.** A tick (`handle_sound_slots`, `1:80D5`) keeps its state in fixed cells. A tick on top of it uses the same ones:

| Cells | Hold | After a tick on top |
|---|---|---|
| **`$E4/$E5`** | an address for `jmp ($00E4)`. Elsewhere the address of a table of volumes, or a counter | that table's address, or 0 or `$FF` in the low byte |
| `$0120 $0123` | the slot, and its registers | 5 and `$0C`: the lower tick goes on as slot 5 and leaves the others out |
| `$E0/$E1` | the place in the stream of notes | that of another slot |
| `$E6 $E7 $EE $EF $0121` | scratch | another slot's |

- `1:8277` and `1:827C` store the address from `sound_cmd_ptr_tbl`, `1:8285` jumps. The same at `1:8495`, `1:849A` and `1:849F` with `channel_init_ptr_tbl`. An NMI after the first store and before the jump leaves another address. **These are narrower than the known ranges** (`1:8270-8287`, `1:848C-84A1`): before `1:8277` and `1:8495` nothing of the address is stored yet.
- **They are the only two jumps through RAM in the sound code** (all `6C` opcodes of the ROM's code: these, `6:B989`, `7:C86D`, `7:E678`). The other three go through `$02 $04 $08`, which no tick touches.
- Seen: `1:91DD`, `1:9204` (tables of volumes, bytes as code), `1:9100`, `1:8400`, `1:86DD` (one half of each address).

**It reaches `$2C`.** One player before the wall, `wall-all` (`p1`) frame 4118, cycle 122,636,126 or 122,636,130; two players, `screen3-2p-crowd` (`qthree`) frame 3417, cycle 101,759,207. All three go the same way (traced; test `a_forced_nmi_before_the_sounds_jump`):

1. The lower tick has stored an address in `$E4/$E5`: `$86A6` with one player, `$855C` with two.
2. The NMI finds `$1B`=01, so a tick runs on top. One of its pulse slots puts `pulse_volume_ptr_tbl[0]` = `$91DD` there (`1:8159-8161`). It ends with `$0120`=5.
3. After its `rti`, X is 5, and `jmp ($00E4)` goes to `1:91DD`, a table of volumes, which the CPU then runs as code.
4. `1:91DD` is `ORA $06`. **`1:91DF` is `SLO $06`, not an official opcode.** `1:91E1` is `ORA $04`.
5. **`1:91E3` is `SLO ($FF,X)`, not official either.** With X=5 it takes its address from `$04/$05`, which hold `2C 00`. So `$2C` is shifted from 04 to 08.
6. `$04` is the place in the OAM buffer where `draw_sprites` stopped in the frame before (`1:AF92`), `$05` its counter, down to 0 (`1:AEB3`).
7. With one player `1:91E5` then writes into the ROM and maps bank 0. Real code runs for a while, up to a `BRK` at `7:FFD0`, and the CPU jams at `7:FFD2`.
8. With two it stays in bank 1 and jams at `1:91F4`.

- So it takes `$04`=`2C`, `$05`=0, X=5 and the address `$91DD` at once: 3 runs of 9,018.
- **A second way,** with the made-up music of the added runs: `more-player-state` frame 7445, 6 runs. `jmp` to `1:9200`; `SLO $06` at `1:9204`; `SLO ($03,X)` at `1:9208` with X=1, again through `$04/$05` = `2C 00`.
- **It depends on the model of the CPU.** Real NES CPUs run `SLO`, as our core does (`docs/deep-stack.md`). `ratnes`'s safety asks for an official opcode at each step (`SafeAt`, `decode_official`), so it fails at `1:91DF`, or `1:9204`, already, with `$2C` still 04.
- In 46 runs for each of the three last instructions of the first stretch other flags change, `$3B`=01 at `0:911D` or `$18` among them. I didn't look which opcodes lead there.

**So the proof can't do without T:** with NMIs anywhere the CPU runs data in any model, and on a real CPU the claim itself is false. T holds by the bounds above with 9,500 cycles to spare; this is no hint at a real way.

**Why nothing else in the tick runs wild:**
- READ: no other place jumps through RAM, and every index of a store is a slot (0 to 5, or what the sound table names) or a register's offset. The one table that can be read past its end, `percussion_tbl` with 8 to `$0B` and `$0D` to `$0F`, gives sounds `$29 $F0 $C9 $20` and `$18 $B1 $E0`; those from `$5A` on go to the sample channel and write no RAM but `$0122`.
- TESTED: **whatever lies in `$0100-$0185`,** 48,000 runs with random bytes there and no extra NMI: nothing wild, no hang in 30 frames. One-off; a smaller one is the test `whatever_lies_in_the_sounds_cells`, which also compares the game's cells at the end of the first logic frame. Later ones can't be compared, since `RANDOM_NUM` depends on the idle time.
- TESTED: of the ticks with an NMI in them, 1.17 million left other music than an NMI just after the tick, and none of them but those in the ten ran wild.
- While `play_sound` runs, bit 7 of `$1B` is set and an NMI plays nothing. So this part of a tick needs no timing.

## 4. C: `init_APU_channels`

`play_sound` protects `$07ED` with bit 7 of `$1B`. This routine doesn't. If the NMI's tick starts a sound itself, `$07ED` becomes 1 and bank 1 stays mapped at the return (`second-reading.md`, 4.3).
The sound's own coincidence is rare: 7,102 runs as it was, no harm. So each run was repeated with the sound's cells of a moment (`start-1p` frame 631) in which the tick starts a sound, put there as the NMI comes.

| Call | When | With a sound started | Why |
|---|---|---|---|
| `7:C8A8` | title | harmless, 670 runs, 364 of them watched only for what is wild | bank 7 code, then an explicit bank |
| `7:CE4B` | level set-up | harmless, 2,948, 1,876 of them watched only for what is wild | the same |
| `7:CFA3` | game over, a choice made | harmless, 804 | the same |
| `7:CF22` by `jmp`, from `7:CF18` | the game is lost | harmless, 670. `$07EC` is 1 instead of the caller's bank, and nobody reads it before it is written | the frame ends |
| **`7:CF22` from `3:BF81`** | end of the level, `$2C`=09 | **wild in 696 of 804**, at 63 of 78 places: on into the fill of bank 1 at `1:BF84`, then into the reset code. `$18`=00, the title | `rts` to `3:BF84` with bank 1. As `second-reading.md` inferred |
| **`7:E740`** | the door is destroyed | **wild in 232 of 1,206**, at 63 of 78 places | the enemy loop reads its table from bank 1. It depends on which slots are left |
| `7:DDEC` | boss screen of level 2 or 4 | **didn't run.** READ: harmless. All up to the `rts` at `7:DE13` is bank 7's code and tables, but for the graphics, which map their bank themselves. The next call maps bank 0 (`7:CEFA`) | |
| `0:A83F AD49 BD4C`, `4:BAD1` | levels 5, 6, 8, credits | didn't run | |

- The 63 places go from `7:C155`, the first after `sta $07ED`, to `7:C161`, the last before `ldy $07ED`, the called routines between them included.
- **For the proof:** no count helps. The map has to allow `$07ED`=1, `$07EC`=1 and bank 1 after the return, at the harmless calls. At the two bad ones the door is destroyed, so K has stopped before.

## 5. B: the handler's head

**READ.** `7:C11F` switches NMIs off, the drain empties the list, `7:CC25` switches them on, `7:C090` sets the flag. In between the flag is clear, so an NMI runs a whole frame, which writes its own list. The lower handler has its drain behind it, so its frame adds to that list.

| | TESTED |
|---|---|
| One NMI | 36,000 of 38,638 runs end with another list than two frames one after the other; the longest has `$74` bytes. In a few the game does something a frame later, since `$21` is above the guard: it loads alternate tiles only below `$10`, for example (`$6C-$70`). For the other cells that differ (39 in all, in scenes of level 2, of its demo and at the wall) the same reason is INFERENCE |
| **NMIs on top of each other,** each in the head of the last one's handler | level 1 while it is drawn, `w1` frame 580: `$3A`, `$74`, `$AE`, `$E8` bytes with 0 to 3, and with **4 the list runs over into itself and the drain never ends**, with NMIs off. Test: `forced_nmis_in_one_head_on_top_of_the_other` |
| The same in play, `w1` frames 700 and 1300, up to 9 of them | at most `$64` bytes, harmless (one-off) |

- **How long can it get in play of level 1?** READ: `$88`. The largest list of one frame is `$66` (`second-reading.md`, section 2). In the frame on top of it only the writers without a guard add something, a column (33) and the last 0: enemies write below `$40` only, alternate tiles below `$10`. So it stays below `$07C0`, where the
  palettes begin. TESTED with the 450 longest lists of play in the corpus, one NMI in the head of the frame: the longest was `$43` and became `$45`, no harm (one-off).
- **The stop "too deep" doesn't cover this.** Four such NMIs use some 40 bytes of stack, and L is expected at 66.
- The longer list could reach `$07EC/$07ED` only at a length of `$EC`. In a one-off run with 8 NMIs `$07ED` was `$FC`, and the game hung.
- **An NMI right after `7:C11F`** (the edge came before the store): its handler leaves NMIs **on**, so the lower one runs its sprite DMA, colours and the start of the drain with NMIs on, up to the next store to `$2000`. That needs two impossible NMIs. TESTED: harmless at each of the 12 to 20 places in 11 frames; the test `a_forced_nmi_that_leaves_nmis_on` keeps two.
- `7:C082-C084`: if the nested frame takes `PPU_READY` from 1 to 0, the lower one makes it `$FF`, and the picture stays dark for 255 frames. READ. It touches the picture and the pause only.
- **A cheaper fact than cycles?** None found. The list's length needs "at most one frame since the drain", and only time gives that.

## 6. How complete is this?

**The argument that covers what didn't run,** for an NMI while the flag is set:
1. A tick writes only `$0100-$0185`, `$E0-$EF`, `$07ED`, `$1B` (no net change) and free stack. READ, from the operands of all stores in it.
2. No instruction outside of the sound code, `play_sound` and `init_APU_channels` names one of these cells but `$1B`. By a script over all 14,640 instructions. Indexed bases from `$D0` on in the zero page take a player number, 0 or 1 (`second-reading.md`, 1.4); the clear at `7:C483` writes 0 to `$E0-$EF`, which are dead then.
3. Registers and bank come back from the stack.

So the game's work is safe at **any** place, in all levels, from any number of such NMIs one after the other. The runs agree at all 7,719 places that they reached.

| Gap | What it means |
|---|---|
| **5,947 instructions had no NMI before them** in the library's runs | the table below |
| In the sound code, 85 didn't run (50 of them never do, by the source's comments: unused routines, the `$FE` in a table of volumes, vibrato) | READ: none jumps through RAM |
| **One** NMI for each run, but for section 5 | several in the game's work: argument above |
| Bosses in demos | the demos never get there: in 7,700 frames level 1's reaches screen 4, those of levels 2 and 3 screen 1. The bosses ran in play, level 1's wall only |
| One console phase for each input, RAM zero at power-on | - |
| Our core leaves out the picture. Exact for Contra, **not for wild code** that reads `$2002`, `$2004` or `$2007` | that a run went wild is certain, how it ended less so |
| Stack | no run here says anything about S |

**The 5,947.** 241, all in bank 7, ran only where no NMI can come: reset, `7:CBC9-CC8F` (the drain), loading graphics. The rest never ran, and that isn't only levels 4 to 8, since the demos of levels 2 and 3 stop on the first two screens:

| Never ran, bank 0 | |
|---|---:|
| Levels 5 to 8 | 2,516 |
| Levels 2 and 4 | 852 |
| Level 3 | 606 |
| Enemies of several levels, level 1 among them | 81 |
| Level 1 only (`exploding_bridge_routine_01`, the list is full) | 2 |

Elsewhere: bank 1 112 (27 are data that decodes), bank 2 71, bank 3 87, bank 4 266, bank 6 130, bank 7 983. (By the enemies' tables of routines.)

**Added after the review:** 14 more states (`crates/corpus/more-states.tsv`), found by which input of the corpus runs a missing place first: 538,828 runs, 174 more places, 2 to 3 seconds of play each: water, red turrets, the code for 30 lives, the end of a pause, a stopped demo. And 5 states with poked RAM (items barrier and falcon,
a full score, 98 lives, a second run of the game): 49 more places. **Nothing new:** wild only in the ten. That leaves 5,724.

**Code that level 1 uses and that still had no NMI before it,** by routine, with the reason why it didn't run (READ, from the branch before it):

| Routine | Left | Needs |
|---|---:|---|
| `add_player_score`, `add_enemy_score_set_enemy_routine` | 13 | a score code `$0A`, which no enemy shot here has, or a full counter |
| `soldier_routine_03`, `soldier_apply_vel_check_solid_collision`, `generate_soldier`, `create_default_soldiers` | 11 | a solid wall, or level 5 |
| `flying_capsule_*`, `set_flying_capsule_x_vel` and `_path` | 26 | a level that scrolls up |
| `weapon_item_*`, `enemy_bullet_routine_01`, `weapon_box_routine_04`, `rotating_gun_routine_03_continue` | 27 | another level's kind, or a full list |
| `check_players_collision`, `set_enemy_collision_box` | 122 | an enemy to stand on, of which level 1 has none (`second-reading.md`, section 2), or fire beams and spiked walls, of levels 6 and 7 (collision code `$0F`) |
| `handle_jump`, `player_state_routine_00`, `set_edge_fall_code`, `scroll_player`, `auto_scroll_player`, `player_walk_out_of_water`, `set_player_water_sprite_and_state` | 13 | rare places of the player |
| `bullet_enemy_collision_test`, `bullet_collision_logic`, `find_bullet_slot`, `explosion_sound_hide_enemy`, `get_rotate_dir_for_index`, `aim_and_create_enemy_bullet` | 21 | no free slot, or another level's enemy |
| `konami_input_check`, `player_mode_change`, `draw_player_num_lives`, `draw_game_over_tex`, `show_game_over_screen`, `level_routine_05` | 18 | wrong buttons, a player who is out, level 9 |
| `update_supertile_palette`, `update_nametable_tiles` | 160 | a supertile off the grid. Whether level 1 has one I didn't find out |

**They rest on the argument above.** It needs no run: whatever the place, an NMI's tick touches nothing that it uses.

**States:** the library's 52, and 13 new ones (`crates/corpus/states.tsv`): power-on, title, level 1's set-up, and the demos of levels 1, 2 and 3. For the demos the corpus has a new input, `demos`, 7,700 frames without buttons, whose RAM is equal on `ratnes` and `ckrun` in every frame.

**Which sites got a run:** each one in `init_APU_channels` and in lag handlers. In the head, the tick, `play_sound`, bank switches and the pulls: of each place the first 12 in a state and every 30th after that. Of the game's work each one in two frames of a state. Beside that, of up to four sites of each place that a state gives, in all 600 frames, two over all states (`--tries`).

## 7. Commands

```sh
cd crates && cargo build --release --offline && cd ..                    # needs nes-contra-us/ with contra.dbg
C=crates/target/release/contra; D=wt/states
$C states crates/corpus/states.tsv $D
$C forced crates/corpus/states.tsv $D OUT --jobs 6                       # 64 minutes and 1.5 GB on a busy machine
$C forced crates/corpus/states.tsv $D OUT --reach 1:849F,7:C101          # some places only, in minutes
$C states crates/corpus/more-states.tsv $D; $C forced crates/corpus/more-states.tsv $D OUT2        # the 14 added states, 37 minutes
$C replay $D/w1.pads --frames 0-1379 --poke 1379:05B7=06 --save 1379 $D/falcon.state               # a poked state: the falcon. Needs a line in a table of its own
```

The result of the run behind this file is in `wt/drafts/forced-nmis/`, not in git. The command prints the summary by what was at work and by routine, and writes `OUT/places.tsv` (a line for each place), `OUT/examples.tsv` (the first run of each bad kind, with the way there) and `OUT/not-forced.tsv`. The same for the same options on any number of threads.
The tables here are from commit `8c05c85`. Code: `crates/core/src/forced.rs` (the probe), `crates/cli/src/forced.rs`, `crates/cli/src/symbols.rs`.

**Least certain:** the bounds of `second-reading.md`, 5.4, on which A and B rest, since one script gave the longest tick; and whether the ticks' loops can be bounded in the checker at all.

## 8. What the review corrected

| Finding | Done |
|---|---|
| There is no `ASL $2C`: `$2C` changes by an unofficial opcode through a pointer | verified by a trace, steps in section 3, and in the test's comment |
| "Mostly levels 4 to 8" | split in section 6, level 1's routines named, 14 states and 5 poked ones added |
| "One NMI is harmless" is tested to `$74` only, the worst would be `$CC` | said so. But the guards of the writers keep it at `$88` in play of level 1; the 450 longest lists tried |
| Values of the flags were not compared in time order | the command does it now; the walls run again |
| The test with random music compares the first logic frame only | said so |
| Skipped comparisons, merged NMIs, the stack, `--tries`, the runs that were only watched, three more indexes of `percussion_tbl` | a line each |
