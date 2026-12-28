# The join of all pieces

`join.py` makes every piece from the files of the last commit, asks for every seam by itself, and puts them together. Labels as in `AGENTS.md`. Not reviewed.

**State of 2026-12-28, commits `680a0fe` and `29db981`: all pieces fit, and nothing is assumed any more.** 298 seams, all `joined`, listed by `python3 join.py table` (written to `wt/join/table.tsv`: who has a contract, who relies on it, the verdict, the depths).

| | From RESET, `whole.map` | From the title of a later game, `later.map` |
|---|---:|---:|
| Contracts | 6,412 | 6,478 |
| Rows | 1,374,060 | 1,372,945 |
| Size | 1.1 GB | 1.1 GB |
| Instructions | 7,532 | 7,476 |
| Checks, counted here | 89.1 million | 89.0 million |
| Lowest S | 9D, the floor is 97 | 9D |

**A join shows nothing by itself.** The verdict on the whole is DrawPiece's, on a map that he joined apart from this one, from the same commit: **CHECKED-BY-TOOL**, `accepted rows=1374256 checks=87683007 lowest=9D late=yes`, `shown for=contra-us`, by a `spancheck-proved` with `--contra`:
1,804 s with 20 threads, 5.2 hours of CPU, 4.4 GB (`wt/share/maps/contra-t1/`). The maps of this script went through no full check. Of the one from RESET a part without `flow`, the enemies and the engine did: `piece ok contracts=602 assumed=15 checks=23793922`, 853 s with 6 threads.
`later.map` was accepted as well, and so was a map with both beginnings in one, `both.py`: `flow.md`, section 3.

# T2: the door without hit points, both beginnings in one map

Branch `t2`, commit `8725b2f`, claim `t2.claim` with the two `begin` lines and `again` of `nmi.py claim`. Made with `JOIN_OUT=wt/join-t2 JOIN_CLAIM=t2.claim`; the maps of T1 stay in `wt/join`.

**All 18 maps fit, nothing is assumed:** 299 seams, `both.map` with 6,491 contracts, 1,416,150 rows, 7,483 instructions, 1.4 GB, 91.3 million checks as counted here. **CHECKED-BY-TOOL,** `spancheck-proved-8d2a0429 --contra`, exit 0: `accepted from=reset,C057 rows=1416150 checks=89922961 lowest=9D late=yes`, `hit-points=zero`, 2,936 s with 12 threads, 5.1 GB. Map, claim, verdict and hashes: `wt/share/maps/contra-t2/`.
**Still to do:** the repeat by the main agent, and two false controls (`0578+X=01` in the claim, one row taken out).

- **Found by their owners,** with the files of the branch: `flow` (kept as `wt/share/maps/pieces/flow-t2.map`) and `enemy-types` (kept as `wt/share/maps/pieces/enemy-types-t2.map`). The engine's map is the one of T1 with the new table put into it (`dress`): it was not searched again.
- **All others were searched afresh.** The player closes with the new table as he is: `piece ok`, 29,392 rows, 1.9 million checks at B3-F4, 100 s.

# T3: a level for each handler

`t3.claim` stops an NMI by what the handler finds in `$1B`: a new logic frame below `BD`, a lag handler below `A7`, the one inside of the sound's code below `9C` (`../README.md`, section 1). It needs `spancheck` from ratnes's branch `lag` (`14986892`), since the claim names S.
**No new search and no new row:** the same `both.map` holds. **CHECKED-BY-TOOL,** `spancheck-proved-14986892 --contra`, exit 0: `accepted from=reset,C057 rows=1416150 checks=106470624 lowest=96 late=yes`, `deep=9C stack=67 hit-points=zero extra-stops=4`, 5,766 s with 6 threads on a busy machine; repeated by the main agent with a build of its own, same output.

- **What came on top:** 16,547,663 checks (+18%), all of the two lag handlers and what they call, at 22 (`A7-BC`) and 33 (`9C-BC`) more depths. Nearly all of it is the sound engine.
- **S=96 is the lowest,** so the last push goes to `$0197`, the first byte of the stack's region.
- **Controls, each level one byte lower,** at the depths where that counts: `A6` and `9B` are refused, `why=depth word=0196`. **`BC` in place of `BD` is accepted there,** since `BD` isn't the stack's limit: a logic frame needs 32 bytes, so by this count it could begin down to `B6` (tried at S 96-9D alone, and `BD` is kept). `B5` is refused.
- **A search needs a `spangen` that knows S in a stop.** Those up to `f19710f5` refuse this claim's file.
- `later.map` and the maps of T1 weren't tried with it.

What follows is T1, with the commits and figures of that time.

# The pieces

Time and memory on 6 cores of a busy machine. They depend on the load.

| Piece | Owner | Made by | Rows | Search | GB | Others rely on it in |
|---|---|---|---:|---:|---:|---|
| `engine` | SpanGenerator | `mkpiece.py engine` | 752,069 | his own, some 20 min | | 5 seams |
| `start` | SpanGenerator | `mkpiece.py start` | 4,292 | 9 s | 0.1 | 13 |
| `heads` | SpanGenerator | `mkpiece.py heads` | 152 | 1 s | 0.0 | 23 |
| `nmi` | DrawPiece | `nmi.py map`, no search | 27,924 | 8 s | 0.7 | |
| `nmi-parts` | DrawPiece | `nmi.py parts` | 1,765 | 22 s | 0.9 | 32 |
| `draw-drain` | DrawPiece | `draw.py drain` | 46,448 | 47 s | 0.8 | 22 |
| `draw-scroll` | DrawPiece | `draw.py scroll` | 122,577 | 129 s | 5.7 | 7 |
| `draw-write` | DrawPiece | `draw.py write` | 78,497 | 49 s | 0.6 | 43 |
| `flow` | ContraTable | `flow.py flow` | 128,856 | 1,760 s | 3.3 | 26 |
| `load` | ContraTable | `flow.py load` | 6,712 | 11 s | 0.1 | 6 |
| `enemy-loop` | EnemyPiece | `enemy.py loop` | 49,261 | 61 s | 0.6 | 1 |
| `enemy-types` | EnemyPiece | `enemy.py types` | 109,367 | 562 s | 2.3 | 101 |
| `enemy-makers` | EnemyPiece | `enemy.py makers` | 16,855 | 45 s | 0.2 | 3 |
| `player` | PlayerPiece | by hand | 29,528 | 65 s | 0.4 | 6 |
| `title-sound`, `title`, `title-on` | ContraTable | `flow.py title_sound`, `title`; `nmi.py handover` | 434, 6,688, 6,689 | 9 s, 41 s, none | 0.4 | 9 |
| `nmi-title` | DrawPiece | `nmi.py title`, no search | 19,692 | 6 s | 0.7 | 1 |

The last two lines are only for a later game, `nmi` is only for RESET. `title` stops at `7:C0AB`, a stop that the claim doesn't have; `title-on` is the same map with its way on.

# What nobody has

**Nothing that recorded play ran:** all 6,888 instructions of `contra table --places` lie in a piece, and all 6,843 of `more.tsv` alone.

Of the 7,616 that the static walk reaches with today's table 100 are in no piece. The walk keeps fewer pairs, so it gets to places that the maps show to be out of reach:

| Place | Instructions | What it is |
|---|---:|---|
| `0:8BDF-8C2E` | 32 | the door's routines behind the stop at `7:E740` |
| `1:82E1-830C 8534-8536 8573-85A2 8668-8672 86B1-86B6 87A2-87C6` | 33 | commands that none of level 1's sounds has |
| `7:CC0C-CC29` | 8 | lists with a count, and characters FF: nobody writes them |
| `7:CBB5-CBB7` | 2 | behind a branch that is always taken |
| `7:CF9A-CF9C` | 2 | the demo |
| `7:E1BB-E1D7` | 17 | copied rows of supertiles: not in level 1's screens |
| `7:E814-E817 EAF6-EAFC` | 6 | enemies that level 1 doesn't have |

Why each is out of reach is INFERENCE from the listing; that no row stands there is what the maps say.

# The seams that didn't fit

Each was found here or by the owners, and repaired by its owner.

| Contract | Promises | Relied on it | The word | Repair |
|---|---|---|---|---|
| `load_bank_number` | `start` | six pieces | `07EC<b` | `track 07EC` |
| `play_sound` | `start` | `flow`, enemies, `player` | `A` | each names its own sounds instead of 01-5D |
| `zero_out_nametables` and two more | `load` | `flow` | `0020=05` | `flow` asks for less |
| `draw_the_scores_at_00` | `draw-write` | `flow` | `0706` | the digits are contracts of their own |
| `..._player_bullets_end` | `player` | `flow` | `0060=10` | the caller keeps what the player doesn't write |
| `load_bank_0_exe_all_enemy_routine` | enemies | `flow` | `0021=00`, then `writes 0766` | three pieces, with the list's lengths |
| `supertile_74` and one more | nobody | enemies | | the same |
| `lag` and all that it can interrupt | `heads` | all | `0120=05` | every calm entry and exit says it |

# How it's asked

- **One seam at a time.** `spancheck --join` stops at the first refusal. The script cuts out the head of one contract from both maps, with the sets that it uses, and has only this joined: 298 seams in a minute and a half.
- **Depths** are counted from the `call`s in the maps, beginning with RESET and with a frame at each S from BD on. The lag handlers begin down to the levels of `t3.claim`. "Missing depths" in the table are those at which the owner's own `at` line doesn't try a contract. They don't stop the join, and the check of the whole covers them. Now there are few: the player's are added since, two texts and the scores lack F5 and F6.
- **When only the sound's facts change,** the found maps get the new table without a new search. A search proposes; whether the rows hold with the table is asked by the check.
- **What `mkpiece.py` and `flow.py title` print holds numbers read from the ROM,** and so do all maps. Neither goes into git.

    python3 join.py search
    python3 join.py take engine .../wt/share/sound/engine.map
    python3 join.py table
    python3 join.py map
    python3 join.py size
