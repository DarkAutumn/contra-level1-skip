#!/usr/bin/env python3
"""Plays an input on the proof-checked ratnes and on Mesen, and says whether it gets past level 1 with the door never created.

    evidence/skip/check.py PADS [--phase D/G] [--only ratnes|mesen]

Needs what scripts/compare.py needs. Prints each change of $18 $1C $2C $2D $30 $3B, and in how many frames a pad has two opposite directions pressed. Exit status 1
if one of the tools doesn't get into play in level 2, or if the door existed before."""

import argparse
import hashlib
import os
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import compare

FLAGS = (0x18, 0x1C, 0x2C, 0x2D, 0x30, 0x3B)
DOOR = 0x11  # the enemy type of the boss wall's door


def door(ram):
    """Whether a slot holds the door with a routine to run."""
    return any(ram[0x528 + slot] == DOOR and ram[0x4B8 + slot] for slot in range(16))


def opposite(pads):
    """In how many frames each pad has left and right, or up and down, pressed together."""
    counts = [0, 0]
    with open(pads) as lines:
        for line in lines:
            for player, buttons in enumerate(line.split()):
                held = int(buttons, 16)
                counts[player] += held & 0x30 == 0x30 or held & 0xC0 == 0xC0
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("pads")
    parser.add_argument("--phase", default="0/0", help="PPU's dot offset and get first, or `mesen` for Mesen's own start (Mesen only)")
    parser.add_argument("--only", choices=["ratnes", "mesen"])
    args = parser.parse_args()
    if args.phase == "mesen" and args.only == "ratnes":
        parser.error("ratnes has no such start")
    tools = ["mesen"] if args.phase == "mesen" else [args.only] if args.only else ["ratnes", "mesen"]
    print("frames with opposite directions: player 1 %d, player 2 %d" % tuple(opposite(args.pads)))
    good = True
    for tool in tools:
        with tempfile.TemporaryDirectory() as folder:
            trace = os.path.join(folder, "trace")
            compare.REFERENCES[tool](compare.Run("skip", compare.ROM, args.pads, args.phase, None, None), trace)
            with open(trace, "rb") as file:
                data = file.read()
        frames = [data[at:at + compare.RAM] for at in range(0, len(data), compare.RAM)]
        print("%s: %d frames, SHA-1 of their RAM %s" % (tool, len(frames), hashlib.sha1(data).hexdigest()))
        last, existed, level2 = None, None, None
        for number, ram in enumerate(frames):
            now = tuple(ram[at] for at in FLAGS)
            if ram[0x18] == 5 and ram[0x30] == 0 and existed is None and door(ram):
                existed = number
            if now != last:
                print("  frame %4d: %s" % (number, " ".join("%02X" % byte for byte in now)))
            if now == (5, 0, 4, 0, 1, 0) and level2 is None:
                level2 = number
            last = now
        print("  door created: %s; play in level 2: %s" % ("never" if existed is None else "frame %d" % existed, "never" if level2 is None else "from frame %d" % level2))
        good &= existed is None and level2 is not None
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
