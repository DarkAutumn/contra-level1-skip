# T1, T2 and T3: the claims and the table of facts

**T3 is the result.** T2 is T1 and one thing more: the door has no hit points left. T3 is T2 with a narrower exception for interrupts on top of each other (section 1). What T1 is:

T1 as the user set it that day: any number of one-player games started before the demo, with game over, CONTINUE, END and the title in between. **Game over is no stop.**

| File | What |
|---|---|
| `t1.claim` | the claim, in the words of `docs/span-format.md` of ratnes |
| `t2.claim` | T2: the same, and the door has no hit points left at `7:E740` |
| **`t3.claim`** | T3: T2, and an NMI is too deep by what its handler finds in `$1B`, not below one level for all |
| `table.set` | 42 lines of facts and 77 pairs: what holds at every instruction from `7:C029`, behind the clearing of RAM, to the first stop |
| `rest.set` | what holds beside it while the game waits in `7:C057`: a guess at a map's row there. `when` and `still` are not words of a map |
| `more.tsv`, `walls/` | 240 one-player inputs by seed, and five that `contra search` found, up to the wall and through the door |
| `title/` | seven one-player inputs for paths that the others don't take: see section 3 |
| `without.py` | leaves out one fact after the other and sees what else breaks |
| `program.py`, `reach.py` | a decoder, and a static walk with a set of values for each register and byte |
| `risky.py`, `local.py` | make two lists, `risky.tsv` and `writers.tsv`; the notes for places that need more than the table |
| `suspicious.md` | the places that looked like a bug, by how near they come to ending the stage, and what shows that they don't |

**Two lists aren't in git,** since they hold instructions and values read off the ROM. `risky.tsv` has every indexed store, table jump, `jmp` through a pointer and bank switch that T1 can run, with what makes it safe. `writers.tsv` is the other way round: who can write each byte with a fact.
Make them in one to two hours on a machine that does nothing else (a walk that takes longer than 25 minutes is cut off, and says so) with `python3 proof/risky.py PLACES CACHE`: PLACES comes from the second command of section 3 with `--places`, CACHE is any folder outside git. They land in `proof/`.

Labels as in `../DETAILS.md`. **The verdicts** (2026-12-28, CHECKED-BY-TOOL, exit 0 each):

| Claim | Begins at | Rows | Checks | Checker |
|---|---|---:|---:|---|
| `t1.claim` | power-on | 1,374,256 | 87,683,007 | `spancheck-proved-c9e6c4ca`, run twice |
| `t1.claim` | power-on, or a title | 1,381,635 | 87,680,289 | `spancheck-proved-8d2a0429` |
| **`t2.claim`** | power-on, or a title | 1,416,150 | 89,922,961 | `spancheck-proved-8d2a0429`: `hit-points=zero`, run twice |
| **`t3.claim`** | power-on, or a title | 1,416,150 | 106,470,624 | `spancheck-proved-14986892`: `hit-points=zero`, `stack=67`, run twice. The same map as T2's |

**With "or a title" the checked claim has three lines more than the file:** `begin reset`, `begin C057 FF ...` with the 25 bytes of E, and `again C057 ...`. They hold numbers read off the ROM's sound data, so they aren't in git. In `pieces/`: `python3 mkpiece.py facts > sound.facts`, then `python3 nmi.py claim t3.claim`; it gives the checked file byte for byte (SHA-256 `331eb7e6...`; TESTED for all three claims).

**So with any buttons, up to the first stop, stage 1 doesn't end before `7:E740` is reached, and the door has no hit points left then.** T2's was run twice, and has two false controls: asked for 1 hit point in place of 0, the check refuses the same map at `7:E740`; with one row taken out it refuses at the instruction before that row.
**From a title** means one at which 25 bytes hold what a list allows (E, `pieces/flow.md`, section 3); the other bytes may be anything. **That they do is an assumption,** READ and TESTED: true behind RESET and END, **false** behind a demo that ran out and within 344 frames of a game over without a continue left.
It says nothing behind the first stop (section 1): after a demo, a two-player game, a destroyed door, or an NMI too deep on the stack (`t1.claim` and `t2.claim`: S below `BD`; `t3.claim`: section 1); nothing about RESET or about games before a recording began. It holds for the model of the console in `ratnes` and for this ROM.
What else stands in these files carries its own label. Fable reviewed on 2026-12-28: `contra table`, `without.py`, `risky.py`, `local.py`, `evidence/title-sound/`, and of `reach.py` only how it reads the table. Not reviewed: the rest of `reach.py`, `program.py`, `pieces/*.py`. Nothing rests on them but the search: the checker refuses a wrong map. **`table.set` is the accepted T2 map's own table** (TESTED by a script: all 150 bytes and 77 pairs are in it with the same meaning; the map has the sound's facts besides).

# 1. The stops

| Stop | Why there | Labels |
|---|---|---|
| `C2B1`, the demo starts | the first instruction of `game_routine_02`. Only the table at `7:C24D` leads there, and only with `$18`=2. If Start or Select is pressed in the one frame between, `7:C3E7` goes back to the title, so the demo hasn't begun: such a run goes on | READ. TESTED: `demos`, `c27` and `c28` stop there in frame 649; `title/last-frame-start` and `-select` run `7:C3E7` and go on |
| `C3D6 0022=~00`, a two-player game starts | Start on the title. The only place from which a game begins, and `$22` can't change once `$18` is 3 or more. `~00` and not `01`, so that nobody has to exclude the 2 that `$22` holds for some instructions at `7:C3DB` | READ. TESTED: all 32 two-player inputs stop there, `w2` in frame 33 |
| `C060` with S too low: in `t1.claim` and `t2.claim` below `BD`, whatever the handler finds. In `t3.claim` by what it finds in `$1B`: 0, a new logic frame, below `BD`; 81, the last frame was setting up a sound, below `9C`; 1, any other slow frame, below `A7` | the stack would leave its region, `$0197-$01FF`, or nearly | READ; TESTED: `evidence/one-player/` gets to S=`E1` and `D6` |
| `E740`, last | the door, as `contra_claim` builds it. `0578+X=*`: hit points are asked for in `t2.claim` and `t3.claim` | TESTED: `w1` in frame 3967, `p1` in 5261, with its `show` |

**How deep that is** (`t3.claim`). S is that of the handler's first instruction, with the interrupt's 3 bytes pushed. READ off the accepted map:

- **A handler that finds `$1B` not 0 does no logic frame.** With 81 it only saves the registers and goes back: 6 bytes. With 1 it plays the sound too: 17 bytes. So from `9C` and `A7` on it writes nothing below `$0197`, and one byte lower it would write `$0196` (CHECKED-BY-TOOL, both ways). No other NMI comes on top: at least 19,456 cycles are left at its first instruction, and it takes at most 16,180.
- **A logic frame** needs 32 bytes, so `BD` leaves 7 to spare. One that begins at S brings the next handler down to S-35 at the lowest, inside of the sound's code, and to S-30 elsewhere. 
- **In bytes of chain,** which is what earlier frames have left on the stack: a first frame begins at `FC`, so a new frame below `BD` takes 64, and the other two take 62 and 56. With the one level `BD` for all it took 29 by the map. TESTED on our core, five inputs: a logic frame's own calls hold up to 27 bytes while `$1B` is 1, and up to 32 while it is 81, which gives the same 56 and 62. One player has reached 27 bytes of chain.
- **Controls:** `A6` for `A7` and `9B` for `9C` are refused. `BC` for `BD` isn't: that level has slack, `B5` is refused (`pieces/join.md`).

`spancheck --contra` takes the file for Contra's claim (TESTED: it prints `contra`, then refuses the empty map).
If game over is ever a stop again: `7:DA06` is the earliest place. The only store of 1 to `$38` follows it, and with one player `7:CF0A` comes in the same logic frame.

# 2. The facts

"Needs it" is READ unless it says TESTED. Writers that only clear memory (`7:C12C`, `7:C483`, `7:C494`) are left out.

| Byte | Values | Made true by | Who needs it |
|---|---|---|---|
| `18` | 0-5 | `7:C305`, `7:C30E` | the goal; table jump `7:C24A` |
| `2C` | 0-7, 0A | `7:CE7B CEC2 CF27 CF67 CFAF` | the goal; table jump `7:CE32` |
| `30`, `3B` | 0 | no writer in reach but `7:CE65 CF14` (0) | the goal; `7:CF4D` and `7:CF27` with 8 behind `3B` (TESTED: they run if `3B` is left out) |
| `1C` | 0, 1; 0 once `18` is 4 or 5 | `7:C2CD C451 C8B7` | no goal. It spares a map the demo's branches at `7:CE80 CEB6 CF70 D038 C4A2`, `1:AFC2` |
| `22` | 0-2 | `7:C3DB C3E4` | loop from it at `7:C455-C469`, stores to `32,x` (TESTED: without it they hit `39 58 91 AA`) |
| `39` | 0, 1 | `7:C45F` | keeps player 2 out of `7:D3E0`: with 0 there `7:D3D0` stores 2 to `DF`, and `7:D511` counts `91` up (READ) |
| `1B` | 0, 1, 81 | `7:C090 C0AD C170 C180` | which handler |
| `40 41 76 77 D0 D4` | 0 | the level's header, `7:CE6D`; `7:D48A` | indoor and vertical code; one pixel a frame |
| `68` | 0, 1 | `7:D386 D3B6 DA4A DC6D` | one column or attribute a frame, so `21` and `65` |
| `58 64 75` | 0B or FF; 0-0C; 0-60 | `7:CE6D E152`; `7:DC7C DBAB`; `7:E14E DC65` | the screen is the index of the table of enemies, `2:B42B` |
| `82` | 00, 03, 04, 06, 07, 09, 0C, 0F, 12 | `2:B4AC`, `7:DC8D` | place in a screen's enemies, so the types |
| `80 81` | 0 or C8, E6 | `7:E690 E695` | table of level 1's enemies, `7:E67F` |
| `90 91 DF` | 0-2; 0; 0 | `7:D511 D568 D9FD`; `7:D3D0` | table jump `7:D4B0`; player 2 |
| `AA` | 0-4, 10-14 | `7:E33E DAD3` | table jump `6:B43E` |
| `0388-0397`, `0438-0447` | 0-5; 0-2 | `6:B58F BBEA`; `6:BA42 BBF3`, `7:E3CF` | `jmp ($0008)` at `6:B989` |
| `0448-0457` | 0 | `6:B587 BBF6` | the player's number at `7:C4B2 C502`: a wrong one hits `3B` |
| `83`, `79` | 0-0F; 0-2 | `7:E62B`; `2:B545 B643 B732` | all stores into slots; table jump `2:B534` |
| `0528-0537`, `04B8-04C7` | see section 3 | `2:B478 B6F3 B752`, `7:EAC8 F2EB`, `0:82F1`; `7:E793 E80B E81F E99F EAD0 EE49`, `0:82EC` | `jmp ($0004)` at `7:E678`; the door |
| `0598-05A7` | 00-0F, 80-8F | `7:EE75 E75E EADA EB1B`, `0:8009` | nobody can stand on an enemy, so `D4`=0 |
| `05A8-05B7` | low three bits at most 4, bit 7 clear | the level's data, `2:B482`; `7:EA0D` would set bit 7, with a falcon | T2: no falcon (6, 7) and no barrier (5) at `7:E309-E316` |
| `B0 B1` | 0 | `7:E320` alone stores more, for a barrier; `7:DAFF` stores 0 | T2: only a bullet takes hit points from the door |
| `04B8+i` with `0598+i` and `0578+i` | 32 pairs with `unless`: a slot of width 0C, the door's, in routine 03 or above has no hit points | `7:E3ED` before `7:E99F` | T2: `0578+X=00` at `7:E740` |
| `36` | 00, 10, 20 | `7:CCB5`, `7:D083`, `7:D169` | how many colours an NMI loads (`7:CC81`): its time |
| `FC` | 00, E0 | `7:C9C8`, the scroll | the picture's height in the NMI |
| `0548+i` with `0598+i` | a pair, 16 lines | see `table.set` | the enemies' code |
| the sound's cells, `0106-0185` | 45 lines, not here: `pieces/mkpiece.py facts` prints them from the ROM | the sound engine | the sound engine; some hold only `unless` the slot is silent |
| `21` | 0-66 | the writers of the list | `7:C142`: behind it lie `07EC 07ED` |
| `60 62 63 69` | 0-20; 0-20; 0, 20, 24; 0, 40 | `7:DBF4-DC12`, `7:DC9E-DCBB` | `60`: how many bytes a column writes (TESTED). The other three: section 6 |
| `0120`, `0123` | 0-5; 0, 4, 8, 0C | `1:80DC 80DF` | indexes of the sound's stores: a wrong `0120` reaches the stack. See section 6 |

**Left open on purpose:** `07EC` and `07ED` keep RAM from power-on until their first store, so no fact can hold from `C029` on. A map says `07EC<b` between store and load. Also open: `0190-0196` (`0195/0196` are only compared), `23-29`, `65`, `FF`, `0700-07BF`,
the sound's cells but for the two above, positions, timers, hit points. None of the facts rests on the clearing at power-on for `00-27`, `F0-FF`, `0100-02FF` or `0700-07FF`, which a new game doesn't clear.

# 3. Held against recorded play

`contra table` checks each write, so each fact at every instruction, the pairs with `unless` among them. **TESTED on 2026-12-28 with the `table.set` of the accepted map for T2, the 45 lines of the sound's facts behind it, and `t2.claim`:** no fact of these or of `rest.set` broken, no goal reached.
Up to that day the tool couldn't read `unless`; until then the pairs for the door had been held against play only once a frame, by `spancheck --table`.

| Inputs | Frames before the first stop |
|---|---|
| `crates/corpus/seeds.tsv`, 57 inputs. The states of the library lie in them | up to 30,000 each. 20 of them, all with one player, reach no stop |
| `more.tsv`, 240 inputs of 20,000 frames, in all six phases. A third choose END, so they have further games | 4 stop at the door, 236 never |
| `walls/`, 5 inputs, other parts of the wall first | all stop at the door |
| `title/`: Select twice, then Start (`7:C3E4`); the same with pad 2 alone, which then plays; both pads in play; Start after the scroll ended by itself (`7:C27F`); Start and Select in the one frame with `$18`=2 (`7:C3E7`); 20,000 points and the extra life (`7:C502`, frame 41,809) | 4,180 to 44,000 each. `last-frame-start` stops at `C2B1` in 976, the others nowhere |
| Three rebuilt from the recording's story: `tools/video/inputs/game4.pads`, `evidence/second-game/string-1` and `string-6` | 3,100, 13,922 and 14,121, no stop |
| `traces/random.trace` with `spancheck --table`, code that shares nothing with ours | 20,000, once a frame |
| an accepted T1 map's own table (148 bytes, 76 pairs, the sound's among them) with `spancheck --table`: `p1` up to `E740`, `m001`, `m002`, `m004`, `game4`, `string-1`, `string-6` | 96,390, once a frame, nothing broken. Behind the stop, in `p1` from frame 5261 on, 16 facts break, as they should |

**A slot's type and routine:** routine 0 is a free slot.

Seen on 2026-12-27, with T1's table (`--seen`, not run again):

| Type | Seen | Allowed | | Type | Seen | Allowed |
|---|---|---|---|---|---|---|
| 00 item | 1-3 | 1-3 | | 06 sniper | 1-9 | 1-9 |
| 01 bullet | 1-4 | 1-4 | | 07 turret | 1-9 | 1-9 |
| 02 box, explosion | 1-8 | 1-0B | | 10 bomb turret | 1-6 | 1-6 |
| 03 capsule | 1-3 | 1-3 | | 11 door | 1-3 | 1-3 |
| 04 gun | 1-0A | 1-0A | | 12 bridge | 1-6 | 1-6 |
| 05 soldier | 1-3, 5-0B | 1-0B | | | | |

Commands, from the folder of the repository, which needs `nes-contra-us/` built (`AGENTS.md`), with `C=crates/target/release/contra`:

```sh
$C table proof/t2.claim proof/table.set crates/corpus/seeds.tsv --rest proof/rest.set                                  # a minute
$C table proof/t2.claim proof/table.set proof/more.tsv --rest proof/rest.set                                          # 15 minutes
$C table proof/t2.claim proof/table.set crates/corpus/seeds.tsv --rest proof/rest.set --shake 200000                   # made-up states
```

`--places PLACES` and `--seen SEEN` write down the indexes and values that came up. With them the tool can't skip the idle loop, so `more.tsv` takes hours.
With the sound's facts: put what `python3 proof/pieces/mkpiece.py facts` prints behind a copy of `table.set`, outside git.

# 4. Which facts I doubt to be inductive

`--shake` takes a state at rest, fills open bytes at random and the others within the facts, half of them 0, 1, `FF` or an edge of the fact, and runs until the game waits again, at least two frames. **A what-if.** What broke shows where the table alone isn't enough. The list at `0700` is left as it was (`still`), so the first line below isn't tried by that.
**With today's files nothing broke in 200,000 states** (2026-12-28): 131,302 came to rest again, 1,630 came to a stop, 366 did neither in 24 frames, and the others didn't fit the facts.
Before, 14 of 150,000 did break: a slot with the door's state width that isn't the door, and a soldier whose width belongs to another type. T2's table rests on the slots' relations of `pieces/flow.py` (`SLOTS`), and `rest.set` lacked two of the three. It has them now, and with them nothing broke in 200,000 states.

| Fact | Why it doesn't follow from the table | What would do |
|---|---|---|
| `21` ≤ 66 | with a made-up list the drain is longer than a frame, and the next NMI comes before `7:C090`, where `1B` is still 0: a whole frame's work on top, and the list begins behind its own (TESTED) | **cycles**, and for them a **new kind of fact:** the list at `0700` is well formed and ends within 66 bytes. Then `21` is 0 at `7:C090`, and sets by place do the rest |
| `$E4/$E5` at `1:8285`, `1:849F` | an NMI between `1:8277` and there plays the sound again and stores another address | the two bytes known in the **rows**, and **cycles**: no NMI in the sound's tick |
| type and routine, `12`:06 | the bridge's routine 6 exists for a few instructions, from `0:8D0E` to `7:E81F`. At a dispatch it would run data (TESTED) | a **slot fact:** the table's pair everywhere, `rest.set`'s stricter pair in the rows from `7:E626` on, and behind the dispatch the type and routine of the one slot in `83` known. An NMI in between doesn't dispatch, so its handler gives the bytes back. No cycles |
| `64` with `82` | the last screen's offset stands beside the new screen from `7:DC7C` to `7:DC8D` | a **pair**, stricter in the rows up to `2:B43B`; in the five instructions between, the rows know `64` |
| `64` ≤ 0C, `75` with `65` | three bytes at once: on screen 0B with `58`=0B, `65` is at most A0 | the **pair** `75 65`, and rows apart (`split`) for `58`=0B and FF |
| `64` ≤ 0C after a lost game | if the last life ended during the scroll to the wall, `68` would stay 1 and the picture scroll on behind the wall while `29` counts down | the **pair** `65 29` in the rows with `2C`=0A and `64`=0C. It can't happen, but it's easier to allow: see below |
| `0123` | `1:8546` with slot 5 stores there. It needs bit 0 of `0129`, hence the pair `010B 0129` | that **pair**, and a fact about ROM: each sound for slot 5 begins with a byte below 30 |
| `60 62` | while the level is drawn, `61` says where it ends | the **pair** `60 61` in the rows with `2C`=3 |

**How much time there is** (TESTED on 2026-12-27, with T1's table, and not measured again; `contra table` prints it). A frame has 29,780 cycles:

| From an NMI to | At most |
|---|---:|
| `7:C090`, the list is drawn | 1,854 |
| `7:C09A`, the sound is done | 6,676 |
| `7:C0D1`, the sound is done in a frame that runs over | 4,433 |

No NMI came before that, ever. So these two facts have more than 23,000 cycles to spare, and a coarse bound will do. A stop "an NMI during the drain or the sound" could take the place of cycles for a time, to be barred by another part.

**The last life lost during the scroll to the wall: no real bug.**
- It can't happen, by 3 logic frames (READ). The scroll takes 96 (`7:E14E`, `7:DC65`), and only a player who is alive starts it (`7:DA13`). From a death to `7:D9FD` it takes at least 98: 33 until the speed set at `7:D560` reaches 2 by `7:D9EF`, one more that sees it at `7:D5C5`, and `$40` from `7:D5DD`. A pause stops both. The shortest of 12 deaths in recorded play took 99 (TESTED).
- **Forced on our core, in each of 95 frames of the scroll** (a what-if): the picture goes on for up to 96 frames, `65` comes to 5F at most on screen 0C, then the game over screen comes and the next game clears it. `18` and `3B` keep their values, `2C` goes 0A, 5, 6 as always.

# 5. The risky places

**The figures here are of T1's table, of 2026-12-27.** With today's table the walk itself was run again (2026-12-28) and is complete: 7,561 instructions, 17 fewer. The lists weren't made again. The walk takes the pairs with `unless` for unknown.

`risky.tsv` had 715 rows. It comes from the walk in `reach.py`: 7,578 instructions, all that T1 can run if the table holds. The walk keeps no pairs but for the slots, leaves NMIs out, and takes return addresses and the banks to go back to for granted. So every verdict is **INFERENCE from a tool that nobody reviewed**, a guide for the map's owners.
All 6,888 places that recorded play ran are among the walk's (TESTED), but for the 15 of `run_routine_from_tbl_below`, which is one step to it.

| Kind | Rows | Safe by | |
|---|---:|---|---|
| Indexed stores | 65 | anything | no index reaches a byte with a fact, the stack or `07EC 07ED` |
| | 417 | own code | X or Y is a constant, a masked value or a counted loop |
| | 120 | the table | 107 by a fact, nearly all by `83`; 13 by `21` |
| | 72 | a **local** fact | the note says which |
| Table jumps | 6 | own code or the table | `18`, `2C`, `90`, `79`, `AA` |
| `jmp` through a pointer | 4 | **local** | `1:8285`, `1:849F`, `6:B989`, `7:E678` |
| Bank switches | 20 | own code | `ldy #` right before |
| | 11 | **local** | the bank saved in `07EC`, `07ED` or on the handler's stack |

The local ones in groups. The notes are READ; no tool checked them:

| Places | What the owner has to show |
|---|---|
| `6:B54B-B88D`, new bullets | X from the search `6:B569-B57B` stays within 0-0F: X against its counter `00` |
| `7:E3CF E3D4`, a laser that hit | X against `08` in the loop `7:E3BB-E3C5` |
| `7:C4B2-C50C`, points | Y from `17`: 0 all the way from `7:E3D8` |
| `7:D0AE D0B8`, colours | X against `02`, `cpx` by equality |
| `2:B478 B4AC` | screen with offset, section 4 |
| `2:B4A4 B725 B784`, `7:EAE4 EE10 EE19 F30C` | that X isn't `FF`: a free slot was found |
| `7:E793 E81F EE34 EE75`, `6:BA42`, `7:C305 CE7B CEC2 D511 D568 C3DB C45F E33E CE6D C170` | the state that a table jump or the code has just read; for `EE75` the table that goes with the type |
| the list's writers, `7:C591-C6B4 CAB7 CB0D CB8C-CBBF CD0A DE85-DEA9 DF6B-DF7B`, and their ends `C5CC CBC3 CD13 DEBB DF93` | the length of the list, `21`: else they reach `07EC 07ED` |
| `7:DBF4-DCBB`, `7:DA4A`, `1:8546` | section 4; at `DA4A` that `98` is 1 or 0 |
| banks, `7:C149 C1A3 C1B6 CA5B E198 E1A3` | `07EC` holds the caller's bank from `7:C13C` on |
| banks, `7:C164 C179 C18D` | the same with `07ED`. In `7:C183` nothing keeps a lag handler off |
| bank, `7:C0D3` | the bank that the interrupted code had, from the handler's own stack |

# 6. Which facts are needed

`without.py` leaves out one line after the other and starts 40,000 made-up states (100,000 for groups). A WHAT-IF by chance: "something broke" shows a need, "nothing broke" shows nothing by itself.
**The results are of T1's table, of 2026-12-27,** and weren't repeated: T2's lines (items, `B0 B1`, the narrower `0598`, the pairs with `unless`) aren't among them, and a line that was needed then still is.

| Lines | Result |
|---|---|
| facts `18 2C 30 3B 22 39 40-41 76-77 68 64 82 80 81 90 D0 D4 AA 0388 0438 0448 79 0528 04B8 60`; pairs `18 22`, `18 39`, `2C 80`, `2C 81`, `64 82`, `75 65`, and type with routine | **needed:** another fact or a jump broke (TESTED) |
| fact `58` | needed: `75 64` broke, once (TESTED) |
| facts `75`; pair `75 58` | needed: facts of `rest.set` broke on which `64` ≤ 0C rests |
| facts `83 21` | needed (104 and 13 stores by the walk). They are set anew in each frame before their use, so a state at rest can't show it |
| fact `0598` | needed: with bit 6 a player can stand on an enemy, and `7:E280` changes `D4` (READ) |
| `39` with `DF` and `91` | without all three, player 2's code runs and jumps wild (TESTED). With `39` kept, **`DF` and `91` can go:** `DF` is read right behind its store |
| facts `62 63 69`, pair `60 62` | **can go:** `62` and `63` are data for the picture's address, a wrong `69` ends the loop at `7:DF91` sooner (READ), and nothing broke |
| facts `0120 0123`, pair `010B 0129` | the pair is needed for `0123` alone (TESTED). All three **can go if the rows know the two bytes** from `1:80DC` on: by the walk no store needs the facts |
| fact `1B` | only "0 or not" is needed. With another value than 1 or 81 the game hangs, which breaks no goal |
| `1C` with its pair | no goal. It spares the demo's branches |
| pairs `18 2C`, `75 64`, `64 58` | nothing broke. Not looked at further, so kept |

They are still in the table: a fact too many does no harm but for its checking, and the owners of the pieces build on it.
