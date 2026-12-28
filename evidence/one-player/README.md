# Handlers on top of each other in a one-player game of level 1

**What counts:** one player (`$22`=0), controller 1 alone, pad 2 at 00 in every line from power-on, never two opposite directions, the unchanged ROM. All files start at power-on with RAM zero. `scripts/one_player.py FILE PHASE` replays one on the
proof-checked `ratnes`, compares all RAM with our core in every frame and shows the handlers on the stack, and for the last 12 frames with which S each handler began. "Bytes" lie on the stack below the last handler, S is its stack pointer at `7:C060`.

| File | Counts | Phase | Links | Bytes | S | In frame | Return addresses |
|---|---|---|---|---|---|---|---|
| `one-pad-4.pads` | **yes** | 2/1 | 4 | 26 | E2 | 3397 | C05B C0AF C0B1 C0AF C0B0 |
| `lag-27.pads` | **yes, the best so far** | 2/1 | 4 | 27 | **E1**, and **D6** for the lag handler on top | 3396, 3397 | C05D C0AF C0B1 C0AF C0AF, and AF7F for the lag handler |
| `lag-25.pads` | **yes** | 2/1 | 4 | 25 | E3, and D8 for the lag handler on top | 3388, 3389 | C059 C0AF C0B2 C0B0 C0AF, and B02A for the lag handler |
| `lag-enemies.pads` | **yes** | 0/0 | 0 | 0 | FC, and EF for the lag handler on top | 3332 | C059, and E37D for the lag handler, which comes in the middle of the enemies' part |
| `one-pad-2.pads` | **yes** | 0/0 | 2 | 9 | F3 | 3371 | C057 C0B4 C0B3 |
| `long-28.pads` | **yes** | 0/0 | 1, twice, by chance | 4, 6 | F8, F6 | 2204, 2678 | long frames: 28 in a row over 29,780 cycles, 47 over 28,000 |
| `links-3-two-pads.pads` | no: pad 2 / opposite directions | 0/0 | 3 | 17 | EB | 2358 | C059 C0B0 C0B3 C0B1 |
| `links-4-two-pads.pads` | no: pad 2 / opposite directions | 2/1 | 4 | 24 | E4 | 3371 | C057 C0AF C0AF C0B0 C0B4 |

- All eight: RAM equal on `ratnes` and our core in every frame (TESTED).
- The two that don't count hold on pad 2 the direction opposite to pad 1's, in 28 and 4 frames. The game takes both pads together (`load_controller_state`), so that is Left+Right or Up+Down on one pad. Without pad 2 neither has a link.
- `one-pad-2.pads` came from a beam that was allowed opposite directions, and holds none.
- **S of a new logic frame (`$1B`=0) and of a lag handler (`$1B`=1) are two numbers.** The lowest are E1 and D6. A lag handler comes while a logic frame is at work, so its S is that frame's own S less what the frame's calls hold just then, and 3.
