# The piece `flow`, and with it `load` and `title`

`flow.py` writes all of them. Labels as in `AGENTS.md`; nothing here is proved, and none of it was reviewed.

# 1. What it is

`flow` is the work of a frame, `7:C23B`: game routines 00 to 05, level routines 00 to 0A, clearing of RAM, level header, pause, game over, CONTINUE and END. `load` has the loading of graphics (`7:C9A1`, `C8C4`, `C8C6`) and palettes (`D064`, `D081`, `D105`).
Every neighbour is an assumed contract: see `README.md`. The code covered is all that the static walk (`../reach.py`) knows of these routines, but for the demo's `7:CF9A`.

**The cases.** `7:C23B` has one entry for each case (`CASES` in `flow.py`), and each exit fits one of them again. So what the scroll and the enemies need is carried from frame to frame:

| Case | When |
|---|---|
| `begins` | `18`=00: a game begins |
| `title` | `18`=01, 02 |
| `waits`, `clears` | `18`=03, 04 |
| `level_0`, `level_1_2`, `level_3` | level drawn anew: `2C`=0, 1 or 2, 3 |
| `play`, `play_wall` | `2C`=4: up to the wall, and from the scroll to it on |
| `over`, `over_wall` | `2C`=0A, the 96 frames of a lost game, in the same two places |
| `level_5`, `asks` | `2C`=5; 6 or 7, CONTINUE or END |

**The goals:** `30` and `3B` are 0 by the table, so `7:CF4D` and `7:CF25` are never run. That is where `18`=6, `30`≠0 and `2C`=8 would come from. The only store of 1 to `3B` in reach is behind the stop at the door, in the enemies' piece.

**State** (CHECKED-BY-TOOL, `spancheck-proved-6e414fec --piece --deep BD`, the commit that says "what the scroll leaves before the enemies"):

| Piece | Verdict | Contracts | Assumed | Rows | Depths | Search | Check |
|---|---|---|---|---|---|---|---|
| `flow` | `piece ok` | 107 | 39 | 129,013 | `B7-F6` | 11 min | 14 min, 8 threads |
| `load` | `piece ok` | 12 | 2 | 6,710 | `B1-F4` | 7 s | 15 s |
| `title` with `title-sound` | `piece ok` up to the stop `7:C0AB` | 67 | 0 | 7,118 | `FC`; the sound `BD-F6` | 40 s | 3 s |

The join of `flow` with `load` was accepted, and that of `flow` with the entries of the next frame. DrawPiece joined `title-sound` (it has to come first), `title`, the end of the title's frame, the NMI handler and an earlier `flow`: `piece ok` at all depths, 204,138 rows.
**So silent slots with any pointer are carried:** the title's frame says nothing of `0112-011D`, and the table's pairs hold where the slot's code is 0.

# 2. What it took

- **The list for the next NMI** goes through as one exit for each of the 108 lists that the enemies can leave. `0021 0701 0719 0722 0724` tell all lists apart.
- **Pairs that a routine doesn't read** are lost at its entry in the search. Then the contract has to be stated (`clear_memory_from_40`).
- **A lost game's countdown:** only rows apart for each value of `29` at `7:D031` show that it isn't 0 behind the `bne`. With the lists that makes 21,000 of the rows.

# 3. The title: which RAM a game may begin with

The map is to begin at any title too: the idle loop with `18`=0, `1B`=0, S=`FF`, before the NMI that sets the title up. List E, beside these two. The last column says who alone writes the byte, in all eight banks (READ, from a listing of the whole ROM):

| Cell | Set | Why it is needed | Who writes it, and why that is so at each title |
|---|---|---|---|
| `22` | 00, 01 | how many players; the search has to tell its values apart at the stop `7:C3D6` | `7:C3DB`, `7:C3E4`: from 0 to 1 and back. RESET clears it |
| `23` | 00 | the kind of list that the NMI draws; the title's text needs 0, and nothing sets it before | see the ways below |
| `0700` | 00 | the list that the first NMI draws | see the ways below |
| `36` | 00, 10, 20 | how many colours the first NMI loads (`7:CC81`): with more it takes too long | `7:CCB5` and the clearings (`7:C483`, RESET) store 0; `7:D083` and `7:D169` store 10 or 20, as all nine calls of `7:D081` say, and the code before it, which runs on into it with 20 (`7:D07F`). The source has a tenth, `bank0.asm:7504`, only for Probotector: it isn't in this ROM |
| `0106-010B` | 00 | silence, so that old pointers don't matter: `0112-011D` may be anything | see the ways below |
| `015A-015F` | 00-04 | `play_sound` doesn't set it, and a loop at `1:83E0` runs that often | `1:8560` alone, behind `cmp #$05`, `bcs` (`1:855C`) |
| `011E`, `011F` | lists of numbers, from the sounds' data | the same: `play_sound` doesn't set the number of the volume envelope | `1:8546` alone, from the data of slots 0 and 1. `mkpiece.py facts` prints the numbers in the data of all 93 sounds. Checked by a second reader with a walker of its own: at a title only 00, 12-14, 84, 87 and 00, 12, 15, 85-87 can stand there, since only songs write these bytes, and before each return to `18`=0 the game over tune has had a tick (`7:CF86`) or a demo ran, in which no song plays |
| `0148-014B` | 00-5F | how often a part was played; the end of an endless part must not be reached | `play_sound` stores 0 (`1:884C`), the engine counts up and back to 0 (`1:84C6`, `84D3`, `84EA`); no part of the 93 sounds is played more than 96 times, but for the endless ones, which don't count. The title's frame doesn't need these bytes, but the table's pairs with `0120` have to hold as it hands over: without them the checker refuses `7:C0AB` (`why=entry word=0120`, tried). Checked by a second reader (`evidence/title-sound/`): between two ticks at most 0F, 0F, 5F and 4F, TESTED with a walker, the engine's own code and 3 million random ticks |
| `0120` | 00, 05 | the slot being worked on; each tick ends with 5, and behind power-on it is 0 up to the first tick | `1:80DC` alone, but for RESET |

The only other code that can write `0100-0185` is RESET's clearing (`7:C12C`); 0 is in each of the sets. The other stores with a base below, such as `sta $00CE,y`, have the player as index. Two hits of the listing, `1:9CFE` and `1:A5E0`, are the sounds' data. `mkpiece.py` follows the 93 sounds from their beginnings; the second reader's walk agrees that nothing is missing. A sound that is cut off leaves a value of its data too.
**TESTED on the core,** all of E but the silence: the titles behind 24 games (one and two players: END in each of the 8 levels, and Start 3, 100, 250 and 360 frames after a game over without a continue; later levels by a poke of `$30` as the level begins, and in levels 3, 6 and 8 the death by a poke of `$32 $33 $90 $91`), 9 titles behind demos, and 2 of the corpus. None broke it. The silence fails behind a demo and in the first 344 frames after the last game over, as the table below says.

All else may be anything (READ): `7:C47F` clears `28-EF` and `0300-06FF` in that frame, `7:C9C6-C9CA` set `21 FC FD`, `7:C8B7` sets `1C`, `1:80DC/80DF` set `0120 0123`, `7:C26B` sets `FF`; `07EC 07ED` are written before they are read; `012F 25 26 20 FE F9 1A 1D 19 1F 24 27 0194-0196 07E0-07E5` can't do harm.
**Facts of the table that need not hold at such a title:** all about `28-EF` and `0300-06FF`, those of `1C 21 FC 0123`, and the pairs with one of these cells. Those of `18 1B 22 0120` hold by E, and the sound's by E or since the slot is silent (`unless`).
They don't hold before the clearing. So that frame is a piece of its own, `title`, up to `7:C0AB`; from there on all of them hold.

**The verdict** (2026-12-28, `spancheck-proved-8d2a0429`, CHECKED-BY-TOOL): **`accepted from=reset,C057 rows=1381635`, exit 0.** One map holds for power-on and for every title that fits E, with nothing assumed (`both.map`, made with `both.py`; claim by `nmi.py claim`; both with the verdict in `wt/share/maps/contra-t1-title`, not in git). `later.map`, the title alone, is accepted too (`begun C057`).
**What `again C057 0018=00 0106-010B=00` adds:** a later title without a stop before it, at which the sound is silent, fits E again by the map. So E has to be believed for one title that the video shows being reached by END: the one behind game 3 (picture 11,188), or behind game 1 or 2. Not the one before game 1, which lies before the first picture. Behind a stop (a demo, a two-player game, a destroyed door) it has to be believed anew. A title at which a sound still plays isn't derived, but the run through it is covered.

**Every way to such a title** (READ, `7:C30E` with A=0 and RESET are the only stores of 0 to `18`):

| Way | Place | `22` | `23`=0 | `0700`=0 | Sound |
|---|---|---|---|---|---|
| RESET, power-on | `7:C00F` | cleared | cleared | `7:C04B` | silent, `7:C051` |
| END after a game over, any level, one or two players | `7:CFA1-CFA8`, `CFDC` | yes | since `7:CF1D`, which each game over passes (`7:D035`) | the frame draws nothing | silent, `7:CFA3` |
| Start after a game over with no continue left | `7:CFE1-CFE5` | yes | the same | the same | **`4E` may still play,** with percussion `02` (TESTED: `c33`, frame 16,543) |
| A demo ends because its player is lost | `7:CF9A`, `C2BD` | yes | `7:C2C3` | the frame draws nothing | silent, since `7:CF22` |
| A demo ends by its time | `5:B3CF`, `7:C2BD` | yes | `7:C2C3` | **not always:** the demo's last frame of play ran before, and its list stays, now to be drawn as text | **any of the demo's sounds** (TESTED: codes `19`, `0C` in `traces/none.pads`, frame 2320) |

`22` has only the writers `7:C3DB` and `7:C3E4`, which go from 0 to 1 and back; so "yes" everywhere.
- **The ending after level 8** doesn't lead to a title: `4:BB92` counts `18` from 6 down to 5 and `30` is 0, so the next round of level 1 begins.
- **A demo stopped by Start or Select** goes back to `18`=1 by `7:C3E7-C3F6`, not through 0. That title isn't covered. It could be a second beginning at `7:C057` with `18`=02 instead: in the next frame a button leads there, or the CPU stands at the stop `C2B1`. But then E can't say `0700`=0 or `23`=0 in a running demo. Not worth it for the recording.
- **So E covers** the titles after RESET and END always. Not covered: a title within 344 frames of a game over without a continue, if Start brought it, and a title behind a demo that ran out (its sounds play on, 9 of 9, and its list may be left). **In play that began earlier,** both are ordinary states of the map.
- **The recording:** the titles before games 2, 3 and 4 came by END, as the video shows, and E fits them in the input rebuilt from it (TESTED, `evidence/title-sound/title-check.py`). Nobody can know how the title before game 1 was reached. If a demo ran out before it, E is false there.
