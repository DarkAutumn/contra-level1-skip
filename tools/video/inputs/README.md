# Rebuilt inputs

Made by `contra video follow` from the recording. They are inputs that the recording fits, not necessarily what the player pressed: many others give the same pictures.
Console: `--dot-offset 2 --get-first 1` for `contra`, `--power-on-dot-offset 2 --power-on-get-first 1` for `ratnes`. Frames count from 0, from power-on, like the lines.

Video frame i (0-based, 59.94 a second) shows the picture of console frame `i - 11283 + 2 * (how many of 11700, 12440, 13188, 13936, 14684, 15430, 16178, 16926 are <= i)`: the recording has lost two frames before each of those
(the first and the fifth fall on still pictures and may be some frames off). So 11303 is 20 and 14373 is 3098. The picture of frame n is what the game's work in frame n-1 has made.

| File | What | SHA-256 |
|---|---|---|
| `game4.pads` | Game 4 from power-on. Agrees with every picture from 11303 (title) to 14373. In 14374 the recording stands still and this doesn't. `$3B` stays 0. TESTED: `ratnes` has the same RAM in all 3,100 frames | `531d185d29aee73ff25bbbbaee1e209723184f5c83d8fec9b6822ac8e1a226ee` |
| `game4-flag.pads` | Another one of the same kind up to 14373. Only with `--poke 3098:003B=01` it agrees with every picture from 14374 to 17497 too: the walk into the pit, the death, STAGE 2 and some 2,600 frames of its play. TESTED: with that byte changed in its saved state, `ratnes` has the same RAM in all 6,230 frames | `66d0931cc0409da6beeb63d6fe261762986ebfc2a1f1f7a4c46612b65af37002` |
| `game4-mesen.pads` | Game 4 for a console that starts as Mesen does: `--dot-offset 1 --get-first 1 --first-tick 427 --early-chip`, with or without `--mesen-branches`. 11303 is frame 52, 14373 is 3130; `tools/video/movies.py` checks it as a movie. All 3,071 pictures agree, with `--poke 3130:003B=01` also those to 14700. Then 600 frames without a button: he lands and stands there. TESTED: the same RAM in Mesen 2.1.1 and MesenCE `142884b5` | `f2af82d1dc32c0ade4d19c7f1a96b502faf0574111462d7e2962c5b7771a107e` |
| `whole-mesen.pads` | Games 1 to 4 in one go, for the same console as `game4-mesen.pads`. Video frame 0 is console frame 491, i is `i + 491 + 2 * (how many of 476, 1224, 1972, 2720, 3468, 4216, 4964, 5712, 6460, 7206, 7954, 8702, 9450, 10198, 10946, 11700, 12440, 13188, 13936 are <= i)`. Agrees with 13,978 of 14,374 pictures: game 1 (to 2460) and 2 (to 6569) all; game 3 (to 11302) 4,404 of 4,733, the others from 10524 to 11119, where the boss's bombs fly differently; game 4 3,004 of 3,071, the others from 14275 to 14366, after a jump one frame late. With `--poke 14902:003B=01` all from 14374 to 14700 | `fb36e433f10b53a626074f1ac0470c25d061e5a0902655f202fb26d84f40aa9d` |

**The late jump in `whole-mesen.pads`.** TESTED: the jump of 14275 needs A let go in console frame 14802 and pressed in 14803. In 16 of the states that the search had kept there, with three ways to press it, the picture before was wrong or `$F1` still had the buttons of 14802 after
frame 14803: the game doesn't take that press. The same with a turn to the left, video frame 13727, if game 4 is started 147 frames after power-on: 40 states, five ways. INFERENCE: a sample's DMA in the wrong cycle of the pads' reading, after which the game keeps the old buttons
(`docs/video-replay.md`, section 4). When it comes depends on how long the console was on before. `game4-mesen.pads` waits 51 frames, which was found by trying: of the waits that were followed to the end, 51, 147 and 211, it is the only one with all pictures.
