#!/usr/bin/env python3
"""What of a console's RAM matters when Contra's title begins after END, on ratnes with the unchanged ROM.

    evidence/second-game/title.py [--root FOLDER] [--tries N]

string-6.pads (phase 0/0) and string-1.pads (phase 1/1) are strings of four games of one player: three deaths at the first turret behind the bridges; three deaths
before screen 9; three deaths at the wall, the first with the spread gun and the door damaged; and a game with the spread gun up to the two flying capsules of screen 9.
END and Start before the demo between them.

At each title the script gives every byte that isn't in LIVE a made-up value and plays the rest of the input. The run must be the one without that change, in every frame
and in every byte but those that nobody has written since. Then it presses RESET at five places and lists what differs from power-on as the title begins.

FOLDER has ../ratnes/bazel-bin/ratnes and nes-contra-us/baserom.nes. Exit status 1 if a run differs. About 5 minutes with one try.
"""
import argparse
import os
import random
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
RAM = 2048
# Read before they are written, from the title's first logic frame on. $05 holds old buttons, which `rol` shifts out before anyone looks. $34 is written first, but the
# idle loop may stand between its load and its store as the state is taken.
LIVE = {0x05, 0x18, 0x1A, 0x1B, 0x1D, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x34, 0x36, 0xF9, 0xFA, 0xFC, 0xFD, 0xFE, 0xFF, *range(0x106, 0x10C), 0x12F, 0x195, 0x700, 0x7E0, 0x7E1}
SHOWN = (0x1A, 0x1D, 0x20, 0x22, 0x24, 0xF9, 0xFE, 0x195, 0x196, 0x7E0, 0x7E1)
# Of string-6: a frame, and cycles into it.
RESETS = ((2600, 0), (5700, 9000), (10400, 3000), (10700, 17000), (13900, 25000))


class Console:
    def __init__(self, root, *options):
        command = [os.path.join(root, "../ratnes/bazel-bin/ratnes"), "pipe", os.path.join(root, "nes-contra-us/baserom.nes"), *options]
        self.pipe = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.pipe.stdout.readline()

    def __call__(self, command):
        self.pipe.stdin.write(command + "\n")
        self.pipe.stdin.flush()
        words = self.pipe.stdout.readline().split()
        if words[0] != "ok":
            raise RuntimeError("%s: %s" % (command, " ".join(words)))
        return words

    def frame(self, pads="00 00"):
        self("step_n 1 " + pads)
        return bytes.fromhex(self("peek 0000 %d" % RAM)[3])


def begins(ram):
    """The next NMI starts the logic frame that sets the title up. $FF is 0 only before the start code is through."""
    return ram[0x18] == 0 and ram[0x1B] == 0 and ram[0xFF] != 0


def made_up(state, at, live, seed):
    byte = random.Random(seed).randrange
    state = bytearray(state)
    for address in range(RAM):
        if address not in live:
            state[at + address] = byte(256)
    return state


def dead(root, name, options, tries, folder):
    """Every title of one input. Gives the number of runs that differ."""
    with open(os.path.join(HERE, name)) as text:
        pads = text.read().splitlines()
    console, path, wrong = Console(root, *options), os.path.join(folder, "state"), 0
    rams, titles = [], []
    for line in pads:
        rams.append(console.frame(line))
        if begins(rams[-1]) and not (len(rams) > 1 and begins(rams[-2])):
            console("save %s" % path)
            with open(path, "rb") as state:
                titles.append((len(rams), state.read()))
    for number, (first, state) in enumerate(titles):
        ram = rams[first - 1]
        at = state.find(ram)
        if at < 0 or state.find(ram, at + 1) >= 0:
            raise RuntimeError("RAM not found in the saved state")
        # Only a game that begins on the screen that $0195 names goes on with $0196.
        live = LIVE | ({0x196} if ram[0x195] == 0 else set())
        print("%s, title %d, before frame %d: %s" % (name, number + 1, first, " ".join("$%04X=%02X" % (a, ram[a]) for a in SHOWN)))
        for seed in range(tries):
            with open(path, "wb") as out:
                out.write(made_up(state, at, live, seed))
            console("load %s" % path)
            left, bad = set(range(RAM)) - live, None
            for frame in range(first, len(pads)):
                now = console.frame(pads[frame])
                differ = {a for a in range(RAM) if now[a] != rams[frame][a]} if now != rams[frame] else set()
                if differ - left:
                    bad = "DIFFERS in frame %d at %s" % (frame, " ".join("%04X" % a for a in sorted(differ - left)[:8]))
                    break
                left = differ
            wrong += bad is not None
            print("  %d bytes made up: %s" % (RAM - len(live), bad or "the same for %d frames" % (len(pads) - first)), flush=True)
    return wrong


def spans(addresses):
    out = []
    for address in addresses:
        if out and out[-1][1] == address - 1:
            out[-1][1] = address
        else:
            out.append([address, address])
    return " ".join("%04X" % a if a == b else "%04X-%04X" % (a, b) for a, b in out)


def resets(root):
    def title(console):
        for _ in range(40):
            ram = console.frame()
            if begins(ram) and ram[0x20] == 5:
                return ram
        raise RuntimeError("no title after RESET")

    fresh = title(Console(root))
    with open(os.path.join(HERE, "string-6.pads")) as text:
        pads = text.read().splitlines()
    for frame, cycles in RESETS:
        console = Console(root)
        for line in pads[:frame]:
            console("step_n 1 " + line)
        if cycles:
            console("step_cycles %d 00 00" % cycles)
        console("step_cycles 1 00 00 reset")
        ram = title(console)
        print("RESET in frame %d, %d cycles in: other than after power-on at %s" % (frame, cycles, spans(a for a in range(RAM) if ram[a] != fresh[a])), flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", default=os.path.dirname(os.path.dirname(HERE)))
    parser.add_argument("--tries", type=int, default=1)
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        wrong = dead(options.root, "string-6.pads", (), options.tries, folder)
        wrong += dead(options.root, "string-1.pads", ("--power-on-dot-offset", "1", "--power-on-get-first", "1"), options.tries, folder)
    resets(options.root)
    print("%d runs differ" % wrong)
    return wrong > 0


if __name__ == "__main__":
    sys.exit(main())
