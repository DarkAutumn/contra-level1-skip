# What an earlier game leaves of its sounds at a title

`$011E` and `$011F` hold the number of the volume envelope of sound slots 0 and 1, and `$015A-$015F` how far each slot shifts its notes down. `$0148-$014D` count how often a part of a slot's data was played. `play_sound` doesn't set the first two kinds, so a new game begins with what the last one left. The list E for a title (`proof/pieces/flow.md`, section 3) says what that can be. This is the second reading of it, by somebody who hadn't written it.

`python3 check.py` does all three ways and compares them, in two to four minutes. It reads `nes-contra-us/baserom.nes` and needs a C compiler. All of it is TESTED or READ, nothing PROVED.

1. **Walker** (`check.py`): follows the data of all sounds from their first byte, as the engine at `1:80D5` reads it. How data is read doesn't depend on what an earlier sound left, so a sound that is cut off, or whose slot is taken, leaves a value of its own data too.
2. **Emulator** (`engine.c`): the ROM's own code for `play_sound` and a tick of the engine, on a small 6502 without PPU, cycles and interrupts. Each sound alone gives exactly the walker's values.
3. **Random play** (the same program): 3 million ticks of sounds that are cut off and take each other's slots, with pauses, silence and codes that aren't sounds. No other value. Then 12,000 songs cut off somewhere, silence, and the tune 4E or 26 for at least one tick: only values of that tune are left.

**The recording's own titles:** `title-check.py CLAIM 3 TRACE` compares the RAM at each title of a run with the claim's `begin C057` line. The claim comes from `proof/pieces/nmi.py claim`, the trace from `contra` on branch `mesen-movie` or later:

    contra replay tools/video/inputs/whole-mesen.pads --dot-offset 1 --get-first 1 --first-tick 427 --early-chip --mesen-branches --trace whole.ram

TESTED 2026-12-28, by Main and again here: records 2889, 6998 and 11708, behind games 1, 2 and 3; all 25 bytes fit in each. `$22` and `$3B` are 0 in all 15,502 records, and no `$18`=2, so no demo. **The pads are rebuilt from the video,** so this shows what such a run leaves, not what stood in the console's RAM that day.
Two controls: without the options for Mesen's console the run leaves the story, and the script exits 1 for want of titles; with `0120`=05 taken out of the claim it names that byte.

# Result

- `$015A-$015C` never get more than 04, `$015D-$015F` nothing at all.
- At a title: `$011E` is 00, 12, 13, 14, 84 or 87, and `$011F` is 00, 12, 15, 85, 86 or 87.
- `$0148-$014B` between two ticks: at most 0F, 0F, 5F, 4F, so the list's 5F holds and is as low as one number for all four can be. While a command is read, one more. An endless part counts to 1 and back to 0. `$014C/$014D`: 27.
- **What it found:** the sets of all sounds, as `proof/pieces/mkpiece.py` printed them then, lacked 19 and 24 in `$011E`, 21 and 24 in `$011F`, from songs of later levels. Its loop stopped at a jump within a tick. Repaired in the meantime. E held all the same, for the reason below.

# What is only READ

- **The way to the title.** Only songs and short tunes write the two bytes. Before each return to `$18`=0 either the game over tune 4E was started (`7:CF86`) and had a tick, as every frame's sound comes before its logic, or a demo ran, in which no song starts (`7:CEB4`). The title's own tune is 26. After RESET both bytes are 0.
- **Who else could write.** `check.py stores` lists every store that could reach these bytes by its address alone; which of them do was read by hand from the X, Y or pointer at each: `1:8546` for the envelopes, `1:8560` for the shifts, `1:84C6`, `84D3`, `84EA` and `884C` for the counters, and RESET's clearing at `7:C12C`. The same list serves `$36`: `7:C12C`, `7:C483` and `7:CCB5` store 0, `7:D083` and `7:D169` 10 or 20. What is code and what is data comes from the disassembly; two hits, `1:9CFE` and `1:A5E0`, lie in the data of sounds.
- **That the engine isn't interrupted by itself:** a tick takes less than a frame, and during `play_sound` the handler leaves the sound alone (`$1B` with bit 7).
