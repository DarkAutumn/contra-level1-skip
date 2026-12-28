# Pieces of T1's map, and the contracts that they share

Kept by the owner of `flow`. Format: `docs/span-format.md` of ratnes; the search: `tools/spangen/README.md` there. All pieces use `../table.set` and `../t1.claim`.
**State:** the contracts below are wishes and promises, drafted from the walk in `../reach.py` (`effects.py`), INFERENCE. Only a piece that closes shows one, and only the join shows that both sides mean the same.

| Piece | Owner | Has |
|---|---|---|
| `start`, `heads`, the sound engine | SpanGenerator | `play_sound`, `init_APU_channels`, `load_bank_number`; the two lag handlers; `1:80D5` |
| `nmi` | DrawPiece | the full handler, the idle loop, the start from RESET, sprites (`1:AE9D`), pads (`7:C35B`) |
| `draw-*` | DrawPiece | text, scores, other tiles, supertiles, the drain; the scroll with its columns (`7:C1E9 C1F1 DB9D`) |
| `flow`, `load`, `title` | ContraTable | game and level routines, clearing of RAM; graphics and palettes; the first frame of a title: `flow.md` |
| enemies | EnemyPiece | all under `7:C1C9 C1D1 C1E1 C1D9` |
| player | PlayerPiece | `7:D371 D38B C20F` with the bullets |

# Words that several contracts share

- **Calm:** `i=0 001B=01 0120=05`, at every entry and exit below (`draw.CALM`). `0120`=05 says that no sound slot is being worked on; the lag handler asks for it.
- **The sound's facts** stand in the table, not in rows: `mkpiece.py facts` prints them from the ROM, and they go behind `../table.set`. They aren't in git.
- **Slots** (`SLOTS` in `flow.py`): for each slot i three relations, which the enemies' code needs at the start of each frame and gives back at its end. They aren't in the table, since they fail for some instructions inside it. `flow`, the NMI handler and the
  idle loop carry them.
  1. `0528+i~04B8+i` as in the table, but type 12 only with routines 00-05, type 11 with 01-03.
  2. `0528+i~0598+i`: type 05 only with bit 2 of `0598` clear.
  3. `0324+i~0528+i`: a bridge stands at height 80.
- **Kept by play:** no routine that `flow` calls during play writes `18 19 1A 1C 1D 1F 22 23 25 26 29 2C 2D 30 38 39 3A 3B 6B`, but for `38` by the player, nor the level's place (`40-69 75-77 80-82`), but where its contract says so. Nobody but the enemies writes
  `0324-0333 04B8-04C7 0528-0537 0598-05A7`; `7:C494` clears them.
- **The list for the next NMI,** `21` and `0700-0765`: 21=0 and 0700=0 as a frame's work begins. Who writes it says in his exits which list it is, one exit for each. Who doesn't leaves the bytes out of his `writes`. `draw.py` has all lists. The enemies give it back exactly, one of 108.
- **Where the level is** (`CASES` in `flow.py`): the cases by which a frame begins and ends, with the pairs that the scroll needs (`draw.py`).

# The shared contracts

Entry is calm plus what the column says; exit is calm plus what it says. What a contract writes stands in `flow.piece`.

| Routine | Owner | Relies on it | Entry, as `flow` gives it | Exit, as `flow` needs it |
|---|---|---|---|---|
| `7:C23B` `exe_game_routine` | flow | handler | one of CASES, `0021=00 0700=00`, slots. `python3 flow.py frames` writes them | another of CASES with its list, slots (AFTER) |
| `7:C16B` `play_sound` | start | flow, player, enemies | A is a sound, 01-5D. From flow 26, 2A, 4E, 54 | the same bank |
| `7:C183` `init_APU_channels` | start | flow | | any bank: a lag handler in it may leave bank 1 |
| `7:C139` `load_bank_number` | start | all | Y=00-07 | bank Y |
| `7:C060` lag, lag_quiet | heads | all | `001B`=01 or 81, `t=19456` | the same bank |
| `7:C217 CA61 CAAD CAC1 C1F9` text and other tiles | draw | flow | `draw.contracts`, one for each length of the list before | the list, bank 6, for `C1F9` 2 |
| `7:C9A1 C8C4 C8C6 D064 D081 D105` | load | flow, scroll | `LOAD` in `flow.py` | the same bank for the palettes; `21`=0 for the graphics |
| `7:C1C9` all enemies | enemies | flow | `18`=5, `2C`=4 or 0A, `1C 22`=0, `80`=C8, `81`=E6, slots | slots, one of 108 lists |
| `7:C1D1 C1E1` enemies of the screen, soldiers | enemies | flow | the same, `64` with `82` | the same, bank 2 |
| `7:C1D9` `80 81` | enemies | flow | `18`=5, `2C`=0 | `80`=C8, `81`=E6, bank 0 |
| `7:C1E9` scroll | draw | flow | `draw.SCROLL`, five cases | the place, nothing or a column or attributes in the list |
| `7:C1F1` a column of the level, `7:DB9D` before the first | draw | flow | `draw.contracts` | the same |
| `7:D371` player and bullets | player | flow | `18`=5, `2C`=4, `38`=0, and where the level is: up to the wall, at it, scroll, behind | `38`, `58`, `68`, `75` |
| `7:D38B C20F` sprites in a pause | player | flow | `25` not 0 | bank 2 for `C20F` |
