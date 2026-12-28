# Files, build steps, thanks and licences

The reference part of this project. What it's about is in [`README.md`](README.md).

## Watch it in Mesen

You need [Mesen](https://www.mesen.ca) and your own copy of Contra (US). No game data is in this repository.

| File | What it is |
|---|---|
| [`game4-mesen.mmo`](game4-mesen.mmo) | The game from the recording, rebuilt from the video as button presses. All 3,071 pictures up to the glitch match |
| [`whole-video-mesen.mmo`](whole-video-mesen.mmo) | All four games of the recording in one go, 4:18 long. Small differences in game 3's boss fight and at one jump near the end |
| [`glitch.lua`](glitch.lua) | Makes the glitch happen: it changes one byte of memory, in one frame |

1. Open the game in Mesen.
2. **To see the glitch,** first load `glitch.lua` in *Debug > Script Window* and run it. Without the script he lands, stands there, and nothing happens.
3. Open one of the `.mmo` files with *Tools > Movies > Play*. The glitch comes 52 seconds in (frame 3131), or after 4:08 in the long movie (frame 14903).

The movies were made for a ROM with SHA-1 `c9ea66bb7cb30ad5343f1721b1d4d3219859319b` (iNES header). The buttons fit the video. They aren't necessarily the ones he pressed.

## What is where

| Path | What |
|---|---|
| [`docs/`](docs) | Reports, plans and research, from first survey to result |
| [`proof/`](proof) | The claims, the table of facts, and the scripts that make the parts of the map |
| [`patches/`](patches/README.md) | Our changes to `ratnes`: the proved checker, and the search that finds maps |
| [`crates/`](crates/UPSTREAM.md) | A fast NES core for Contra only, and `contra`, its command line: replays, searches, comparisons |
| [`evidence/`](evidence) | Inputs that show what we claim, and errors we found in other tools |
| [`mini/`](mini/README.md) | A small game like Contra, on which the method was tried first |
| [`tools/video/`](docs/video-replay.md) | From a video to button presses |
| [`NOTES.md`](NOTES.md) | The working notes: exact versions, hashes, open points |

## The labels in the notes

Every claim in the documents should have one: PROVED, CHECKED-BY-TOOL (accepted by the proved checker), TESTED, READ (in the code), INFERENCE, or ASSUMED (what a proof takes for granted).

## Build and check it

The folders have to lie side by side:

```
rattle-nes/
  rattle/     the Rattle compiler
  ratnes/     the NES model, with our patches
  contra/     this repository
```

`git clone` calls this folder `contra-level1-skip`. Clone it as `contra`, since the commands below use that name:

```sh
git clone https://github.com/DarkAutumn/contra-level1-skip.git contra
```

**The emulator core** needs only Rust, and your ROM as `nes-contra-us/baserom.nes` (see below):

```sh
crates/core/fetch-test-roms.sh          # test programs by others, not included here
cd crates && cargo test && cargo build --release
target/release/contra help
```

**The proof** needs x86-64 Linux, Bazel 9.3.1 and some patience:

```sh
git clone https://github.com/mikolalysenko/ratnes
git -C ratnes checkout a9a27f961646adcd0bff1a8ce755232cd8376a13
git -C ratnes apply ../contra/patches/ratnes-checker.patch
ratnes/tools/rattle-source.sh rattle    # then rattle/rattle/bootstrap.sh, some four hours
cd ratnes && make check BAZEL=bazel     # checks every proof, some 30 minutes
```

**The map** has to be made from your own ROM, since it holds parts of the game. Clone [nes-contra-us](https://github.com/vermiceli/nes-contra-us) at `687d651c` into `contra/nes-contra-us`, put your ROM there as `baserom.nes` (SHA-256 `26541a55…`), and build it for its labels. Build the search with the second patch (`make spangen`), and put it as `spangen-NAME` and the proved checker (`bazel-bin/tools/spancheck/spancheck`) as `spancheck-proved-NAME` into `wt/share/bin/`. Then `proof/pieces/join.py`, with `JOIN_CLAIM=t2.claim`, searches the parts and joins them; its head and [`proof/pieces/join.md`](proof/pieces/join.md) say how. The same map is then checked against `t3.claim` with both beginnings ([`proof/README.md`](proof/README.md)). The search takes a few hours, the final check took us 41 minutes with 12 threads.

These steps come from our own working setup. We haven't tried them from an empty folder yet.

## Thanks

- [ratnes](https://github.com/mikolalysenko/ratnes) by Mikola Lysenko: the formal model of the NES. The idea of rebuilding inputs from a video comes from there too.
- [Rattle](https://github.com/anthropics/rattle): the language in which the proofs are written.
- [nes-contra-us](https://github.com/vermiceli/nes-contra-us) by vermiceli: the labelled disassembly that made all of this readable.
- [TetaNES](https://github.com/lukexor/tetanes) by Luke Petherbridge: the emulator from which our core is cut down.
- [Mesen](https://www.mesen.ca): the independent witness.
- [NESdev](https://www.nesdev.org), blargg, 100thCoin and Fiskbit: what is known about the hardware, and the tests for it.

## Who wrote what

[`README.md`](README.md) is written by the owner of this repository. Most of the code, the proofs and the other documents, this one included, were written by Claude, directed by the owner. The proofs don't rest on trusting it: a machine checks them.

## Licences

| Part | Licence |
|---|---|
| `crates/` | MIT or Apache-2.0, like TetaNES, from which the core is cut down: [`LICENSE-MIT`](crates/core/LICENSE-MIT), [`LICENSE-APACHE`](crates/core/LICENSE-APACHE) |
| `patches/` | MIT, like ratnes |
| Everything else | MIT: [`LICENSE`](LICENSE) |

Contra belongs to Konami. There's no ROM here, and none of the files that hold parts of one: you need your own copy. The test programs of others are fetched from where they were published, by `crates/core/fetch-test-roms.sh`.
