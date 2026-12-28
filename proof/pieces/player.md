# The player

One player in level 1, for a frame of play and for a pause: his states and the jump by them, running, jumping, water, death and coming back, lives and the game over flag, the background under and beside him, weapons, the 16 bullets, his sprites, the start of the scroll to the wall, points and the extra life.

**CHECKED-BY-TOOL** (`spangen-5e5f017c`, `spancheck-proved-8d2a0429`, the table with the sound's facts behind it, L=BD): `piece ok`. Not reviewed.

| Instructions | Lines in settings | Rows | Contracts | Entries at | Search | Check at all of them | Checks |
|---:|---:|---:|---:|---|---|---|---:|
| 1,744 | 35 | 29,524 | 273, 9 of them entries | B3-F4 | 65 s, 0.4 GB | 74 s, 0.1 GB | 2.0 million |

6 threads on a busy machine. The search gives itself 35 more orders, for the most part which bytes to follow. Pushes go down to `01A0`, 19 bytes below the lowest entry.

**The join** (TESTED with `spancheck --join`): the four contracts of `7:D371`, and `7:D38B` and `7:C20F`, keep what `flow` assumes of them. `start` keeps what is assumed of it here. All seams: `join.md`.

**False controls:** with 05 allowed as a weapon (`AA`) the search stops at the store of the bullet's kind, `6:B58F`: kind 06. Three times one row was taken out of the map, and three times the proved checker refused it at the instruction before that row.

# Entries

All with `i=0 001B=01 0120=05`.

| Contract | Called by | What it asks for beyond the table |
|---|---|---|
| `set_frame_scroll_draw_player_bullets_{on,wall,auto,end}`, `7:D371` | flow | `18`=5, `2C`=4, `38`=0, and where the picture is: up to the wall, on its screen, while it scrolls there, behind it |
| `draw_player_bullet_sprites`, `7:D38B`; `load_bank_2_set_players_paused_sprite_attr`, `7:C20F` | flow, in a pause | nothing |
| `add_player_score`, `7:C4A8`; `add_player_low_score`, `7:C4A0` | the enemies | Y=0, the player |
| `kill_player`, `7:D54A` | the enemies | X=0, `90`=1 |

The last three nobody has to join: the enemies' piece goes through the same code itself.

# What is shown

1. **Indexes stay in their tables.** The player's number is 0 throughout, from `DF`=0. A bullet slot is 00-0F at each store. The jump at `7:D4B0` takes 0 to 2, the one at `6:B43E` 0 to 4, `jmp ($0008)` at `6:B989` the 15 routines of kinds 1 to 5. Of `risky.tsv` the piece has 254 places, 31 of them with a local reason.
2. **Stores.** A frame of play writes these bytes of RAM and no others:
   - the player's own, with player 2's `A3` (always 0) and `DF`; `2F`, `73`, `8E`; `32` and `38`; `68`; on the wall's screen also `58` and `75`
   - `0300 0302-0309 031A 031C-0323 0334 0336-033D 034E 0350-0357`, his sprite and the bullets'
   - `0368-04B7`, the bullets' arrays
   - scratch `00-17`, and what the sound and the bank switch use: `1B E0-EF 0100-0185 07EC 07ED`
3. **Never written:** `18`, `2C`, `30`, `3B`, the list and its length, the enemies' slots. Points go to `07E0-07E3` and `3C 3D`, only when the enemies give some, and never to `3B`.
4. **The stack** comes back even on every way out.
5. **What the next frame needs:** at most one of "game over" and "walked on" in a frame (`38`=1 only with `68`=0, but for the scroll by itself). The scroll to the wall starts at pixel A0 of screen 0B and nowhere else, with `75`=60 and `58`=FF together.

# Taken for granted, and from whom

- The table (ContraTable). It matters most here that `D0`, `D4`, `40`, `41`, `3B` and `DF` are 0 and `39` is 1 in play, and that `AA`, `0388-0397` and `0438-0447` keep their sets.
- `play_sound` for the sounds 03, 0A, 0C, 0E, 10, 12, 20 and 52, and `load_bank_number` (`start`): X and Y come back, the latter with `07EC` holding the bank before.
- The two lag handlers (`heads`).

**No bound is given on the pictures:** the numbers in `0300` and `0302-0309` may be anything as far as this map says. Whoever has the drawing of sprites, `1:AE9D`, and needs one has to ask for it.

# Places that looked suspicious

None is a bug that play can reach.

| Place | Why | What came out |
|---|---|---|
| `7:DA4A`, `sta $68` | the speed `98` and a carry out of `92`+`96`: anything but 0 and 1 breaks the picture, and with it `21` and `65` | `96` is 0 and `98` 1 there. Both are cleared at `7:D5F2`, but only since `D0` is 0; and `D4` adds nothing. Shown |
| `7:E14E`, the timer of the scroll | it has to start at pixel A0 exactly, or `75` and `65` part and the scroll ends beside a screen's edge | the pixel on that screen is at most A0 as the frame begins. That is `flow`'s promise at the entry, and needs the stop, the screen and the pixel together |
| `7:D511`, `7:D568`, the next state | a 3 would jump past what one player has | each runs in one state alone: 0 and 1 |
| `6:B569-B57B`, the search for a slot | behind a failed search X is a slot too far | all callers look at the flag. Player 1's shots stay in slots 00-09 (READ) |
| `6:B529`, the laser | overwrites four slots that may be in use, kinds and routines among them | each slot is cleared before its kind is set, so kind and routine fit at every instruction |
| `6:BA42`, the bullet's next routine | from 2 it would be 3, behind the table | reached with routine 0 only |
| `6:B68A`, bit 7 in a bullet's kind | breaks the table's set | code of the indoor levels, not reached with `40`=0 |
| `7:C502`, the extra life | `inc $32,x` with X from `02`: with player 9 it is `3B` | X is 0; nothing between touches `02`. That Y is 0 at the entry is shown by the enemies' piece, from `0448`=0 |
| `7:D612`, `7:D646`, `7:D7DB` | the walk behind the level's end, by bit 7 of `3B` | not reached before the first stop |
| `2:B0A2`, `lda ($01),y` | Y, the number of the picture in a step, has no bound here | only a byte of ROM is read, and it is a picture's number |
