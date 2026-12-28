# The speedrun's video, measured

Reviewed by fable on 2026-12-27, corrected afterwards. Written the same day, branch `video`. TESTED: measured in the video or run on our core. READ: from the disassembly. INFERENCE: concluded.  Frame numbers `i` are the video's, from 0;
`n` are the console's, counted as in our core's run `idle` (below): game 4 has n = i - 11267, plus 2 for each cut at 12440, 13188 and 13936 that is not after i.
`docs/video-replay.md` counts by `game4.pads`, which is 14 lower: frame 3112 here is 3098 there.

## The frame in which `$3B` changed

**`level_routine_04` read `$3B` as nonzero in logic frame n = 3112. In frame 3111 it still read 0.** So the change (or one wrong read, see below) lies between these two reads, about 29,780 cycles apart. Both reads come some 2,700
cycles after the NMI (TESTED on our core for like frames). On the sound track that is 239.848 to 239.865 s; the sound runs about 0.07 s behind the pictures. Picture 14373 was drawn from RAM of frame 3111, picture 14374 from that of 3112.

Three signs, each by itself:

1. **Picture 14374 is picture 14373 once more** (TESTED): same scroll (screen 9, pixel 102), player (sprite 8/C0 at 128,138) and capsules (60,70 and 60,182). It is the only such picture in game 4 while anything was on the move. READ: with
   `$3B` set, `level_routine_04` only sets `$2C` = 8 and returns, so nothing moves in that frame. Our core draws just this after a poke.
2. **Sound `$46` begins in frame 3113, at cycle 7,794** (TESTED). It writes 0 to `$4011`, which is heard as a click; 24 drum clicks before it give the clock, half of them within 0.03 ms (50 cycles). In the rebuilt run with
   `$3B` poked before that frame the same write comes at cycle 7,846. Fable's own alignment of the music's end and the fanfare, against the offset before the glitch: +0.25 ms with the byte changed in that frame, 16.5 ms off with it
   changed a frame earlier or later, 33 ms off with two.
3. **It is no lag frame** (TESTED): `$35`, which each logic frame raises by `$4C`, decides which of two overlapping sprites is on top. Read from the video before the freeze (14316 to 14328) and after it (14444 to 14460),
   it goes on without a slip, frame 3112 included.

What this can't tell: whether the byte changed, or was read wrongly once. All that follows is the same, since the end sequence sets `$3B` itself (`$81`, then `$02`) once he has landed (READ). Nor the value: any but 0 will do.

The music seemed to end at 239.89 s because the triangle's last note rings on for 0.9 frames after the click.

## Did the game's logic run in every frame?

**Yes, in all of game 4, from the first picture of play (11,846) to 14,460** (TESTED, by three clocks):
- **Scroll:** one pixel a frame while he runs. The twelve frames without a step are those in which a jump begins, and the player's picture changes in each.
- **Palette:** it steps whenever `$1A` & 7 = 5. No slip where water is in view, up to 13,723. The 16 pictures that don't fit are at the very start of the level, 11,855 to 11,878. In the RAM record that picture 14374 shows, `$1A` & 7 = 2.
- **`$35`:** `$68` or `$6C` in the picture 14316. Our core has `$68` there if no frame since the stage's screen was skipped. So the number of skipped frames is 0 or 27 (modulo 64);
  the scroll rules out 27.

A chain of overlong frames before the glitch would have shown in the scroll and in `$35`. There is none, not even one overlong frame.
The logic of frame 3113 was of normal length too: `play_sound` at cycle 7,794.

## The recording

- **Rectangle:** NES pixel (c, r) covers x from 16 + c*8/7 to 16 + (c+1)*8/7 in row r - 2. Rows are not scaled. Rows 0 to 3 and columns 252 to 255 are cut off.
- **Lost frames:** always two console frames in a row, right before video frames 476, 1224, 3468, 4216, 4964, 7954, 8702, 9450, 10198, 12440, 13188 and 13936: about every 748 frames. Eight more fall on still pictures
  (`SILENT` in `table.py`, set to within 2 frames). None is doubled. The next one after 13936 comes at about 14684, so none is near the glitch.
- **Sound** has no gap in game 4: its offset to our core's music stays within 1 ms from 199 to 239 s.
- **Composite signal:** the brightness depends on the color carrier's phase, one of three. It takes turns between two of them in each game without a slip, in all 11,559 pictures of play but one. So the PPU never drew
  a frame of the wrong length, and which console frames are the short ones is known: the phase goes on by two steps from an odd video frame to the next even one, by one step from an even to an odd one, in all four games. The lost pairs change nothing (INFERENCE from the phases).

## The last 120 frames before the glitch, and up to 14,425

Every square of 16x16 pixels was compared with what the game's own tiles and sprites give, at the measured scroll and places.

- **No wrong tile, sprite or color, and no stutter.** Against noise = 1, the worst square of a right picture is about 3 (mostly the leaves at the top). One pixel's shift of the scroll, the player or a capsule gives 4.9 or more.
- The misfits have ordinary causes: 14260 to 14262, shots that leave at the top edge, which the search for sprites leaves out; 14317 to 14328, the upper capsule in front of the medals or behind them, as `$35` says;
  14446 to 14453, the same with the player.
- **A changed block of 4 pixels can hide** in most places, and a single shot of 9 pixels in some. Colors were compared by brightness only.
- Sound: from 14235 to 14374 nothing is heard beside the music but one landing (14341). The other landing there is at 14231, just before.
- After the glitch all is as on our core: he lands (14385), walks from 14419 on, dies in 14469, and the screen is black 204 frames after that, as in `ledge.pads`.

## `trace.tsv`

One line per video frame, in `wt/video/trace.tsv` (not in git). `console` counts console frames from the video's first.

| Column | Meaning |
|---|---|
| `kind` | `play` (level 1), `title`, `text` (stage, score), `black`, `other` (fading in, level 2, the boss when it isn't recognized) |
| `screen`, `pixel` | `$64`, `$65` |
| `palette` | A, B or C: `$72` = 0 or 2, 1, 3. `-` if nothing of that color is in view. B and C are often mixed up, A is not |
| `player`, `attr`, `x`, `y`, `mark` | `$0300`, `$034E` (bit 3 is the recoil, bit 5 can't be seen), `$0334`, `$031A` |
| `lives` | medals shown |
| `shots` ... `blasts` | `code/attr@x,y` and a mark: a good, b partly hidden, c doubtful. His shots show only every other frame, by the lowest bit of `$1A` |
| `blocks` | blocks of 16x16 pixels of the level that don't look as at first: `column,row:look` (gun turrets, sensors, bridges) |
| `rms`, `worst` | error of the whole picture, and the worst square with its column and row |

**How right it is** (`check.py`, TESTED): 1,100 frames of two of our own runs, whose RAM is known, drawn through the model of the recording with the errors of real frames as noise, and measured the same way.

| | there | drawn exactly so | not found |
|---|---|---|---|
| scroll | 1,100 | 1,100 | 0 |
| player | 784 | 780 | 3 |
| enemies, items | 1,139 | 1,112 | 6 |
| his shots | 1,662 | 1,596 | 49 |
| enemy shots | 374 | 327 | 47 |
| explosions | 829 | 668 | 80 |

413 things were found in the first run that weren't there, most of them pieces of explosions, and 18 in the second. Most of the 27 enemies not drawn exactly so were snipers in recoil, which `measure.py` has learnt since.
The error of the noise is that the film has it at random and the video doesn't.

Of game 4's 2,822 pictures 81 % have a worst square of 4 or less, of games 3, 2 and 1 84, 67 and 44 %. The rest are mostly explosions and crowds, where sprites hide each other.

**Sound effects** (`sound.py effects`) are not reliable: on our own runs it finds 40 % of them, and 40 % of what it finds is there. Use the shots and landings of the table.

**In game 1, 2 and 3** `scan.py` finds nothing odd: six pictures repeat while he and a sniper stand still, and the palette's clock goes on.

## How to make it again

Scripts in `tools/video/`, each explained at its top; data in `wt/video/v/` (`$VIDEO`). Python: `wt/video/.venv/bin/python`.

1. `ffmpeg -i VIDEO -fps_mode passthrough -pix_fmt yuv420p -f rawvideo all.yuv`; `cd tools/video/render && cargo build --release --offline`.
2. `video-render ROM PADS runs/NAME` for the inputs of `crates/corpus` and `evidence/speedrun/ledge.pads`; `runs.py map`.
3. `calibrate.py`, `scroll.py`, `measure.py`, `compare.py fit`, `table.py`, `scan.py`, `order.py`, `check.py`.
4. The run `idle`: the first 600 lines of `ledge.pads`, then no buttons, with `--poke F:00B0=FF` every 100 frames from 620 to 3700, so that he lives. `k3110` to `k3114` are the same with `--poke N:003B=01`. `sound.py stop`.

To judge a picture of a rebuilt run: `compare.Model().judge(Video(), i, pixels, i % 2)`, with the NES colors as 240 x 256 numbers. Take 4.0 as the limit for the worst square.
