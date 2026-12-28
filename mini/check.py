#!/usr/bin/env python3
"""Builds the programs, tests what the README says of them, and compares their RAM in every frame on ratnes, Mesen and our core.

    mini/check.py            everything, with 4 jobs
    mini/check.py quick      without ratnes and Mesen

What each run has to do, the hashes, and the values that each RAM cell may take are read from the README.

ratnes is the proof-checked binary of the main checkout, ../ratnes/bazel-bin/ratnes. Exit status 1 if anything is not as it should be.
"""
import collections
import concurrent.futures
import os
import random
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(os.path.dirname(HERE), "scripts")]
import compare
import pads

# The checkout that has ratnes and the built core beside it, also when this one is a worktree.
MAIN = os.path.dirname(subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], cwd=HERE, check=True, capture_output=True,
                                      text=True).stdout.strip())
compare.RATNES = os.path.join(MAIN, "..", "ratnes", "bazel-bin", "ratnes")
compare.CONTRA = os.path.join(MAIN, "crates", "target", "release", "contra")
JOBS = 4

GAMES = [(name, pad) for name, inputs in (
    ("mini", "win random-1 random-2 bug guard"),
    ("mini-bug", "win random-1 random-2 bug guard"),
    ("mini-nest", "win nest nest-deep nest-lag"),
    ("mini-easy", "win random-1 bug"),
    ("mini-easy-bug", "win random-1 bug"),
    ("mini-blind-1", "win blind blind-stand"),
    ("mini-blind-2", "win blind blind-stand"),
) for pad in inputs.split()]
TOYS = [(toy, "toy-600") for toy in ("toy-true", "toy-every", "toy-peek2", "toy-peek4", "toy-any", "toy-second")] + [
    ("toy-every", "toy-100"), ("toy-every", "toy-30")]
PHASES = ["0/0", "1/0", "2/0", "0/1", "1/1", "2/1"]
LONG = ["0/0", "2/1"]           # for the two random inputs
JAM = {"nest-deep": 258}        # the frame in which the CPU jams


# In how many of the six phases our core has to serve NMIs in taken branches as Mesen does, --mesen-branches. That these runs differ without it also shows
# that a difference is found.
BRANCHES = {"mini-nest, nest": 4, "mini-nest, nest-deep": 4, "mini-nest, nest-lag": 6}

with open(os.path.join(HERE, "README.md")) as file:
    README = file.read()


def rom(name):
    return os.path.join(HERE, "out", name + ".nes")


def labels(name):
    with open(os.path.join(HERE, "out", name + ".lbl")) as lines:
        return {label[1:]: int(address, 16) for _, address, label in map(str.split, lines)}


def core(command, name, pad, *more):
    done = subprocess.run([compare.CONTRA, command, os.path.join(pads.FOLDER, pad + ".pads"), "--rom", rom(name), "--other-rom", *more],
                          capture_output=True, text=True)
    return done.returncode, done.stdout + done.stderr


def replay(name, pad, *more):
    """The lines of a replay that has run to its end, or to the jam that is known."""
    status, text = core("replay", name, pad, *more)
    lines = text.splitlines()
    if pad in JAM:
        whole = status == 3 and any(line.startswith("frame %d: the opcode at" % JAM[pad]) for line in lines)
    else:
        whole = status == 0 and any(line.startswith("%d frames," % len(pads.INPUTS[pad])) for line in lines)
    if not whole:
        raise RuntimeError("%s, %s: status %d, %s" % (name, pad, status, lines[-1:]))
    return lines


def writes(name, pad, first, last, *more):
    """The changes of RAM from `first` to `last`, in order: frame, place, address, new value."""
    return [(int(words[1]), words[2], int(words[3], 16), int(words[4].split(">")[1], 16))
            for words in map(str.split, replay(name, pad, "--watch", "%04X-%04X" % (first, last), *more))
            if len(words) == 5 and words[0] == "frame" and ">" in words[4]]


def handlers(name, pad):
    """Of every start of the NMI handler: S at its entry, and whether it interrupts one of the seven instructions that nest. Then the frames in which a lag
    handler starts a sound."""
    names = labels(name)
    # The instruction that has just run, for an NMI in front of the first `pla` to the one in front of `rti`.
    first, last = names["remove_registers_from_stack_and_rti"] - 2, names["irq"]
    run = subprocess.Popen([compare.CONTRA, "instructions", os.path.join(pads.FOLDER, pad + ".pads"), "--rom", rom(name), "--other-rom", "--frames",
                            "0-%d" % (len(pads.INPUTS[pad]) - 1)], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    starts, sounds, running, before = [], [], [], 0
    for line in run.stdout:
        if line.startswith(tuple("0123456789")):
            words = line.split()
            place = int(words[4].split(":")[1], 16) if words[4][0] == "7" else 0
            if place == names["nmi_start"]:
                starts.append((int(words[10], 16), first <= before < last))
                running.append(False)
            elif place == names["handle_sounds_set_ppu_scroll_rti"]:
                running[-1] = True
            elif place == names["irq"]:
                running.pop()
            elif place == names["play_sound"] and running[-1]:
                sounds.append(int(words[0]))
            before = place
    if run.wait() != (3 if pad in JAM else 0):
        raise RuntimeError("%s, %s: contra instructions stopped" % (name, pad))
    return starts, sounds


def game(name, pad):
    """What a run does, in the words of the README."""
    ended = over = None
    ram, demo = collections.Counter(), {}
    for frame, _, address, value in writes(name, pad, 0x18, 0x30):
        ram[address] = value
        demo[frame] = ram[0x18] == 2
        if ram[0x18] == 5 and over is None:
            over = frame
        if ended is None and (ram[0x18] == 5 or ram[0x18] == 4 and (ram[0x30] or ram[0x2C] == 3)):
            ended = frame
    door = "7:%04X" % labels(name)["boss_defeated_routine"]
    room = "0:8049"  # behind a failed test for room in the draw list
    lines = replay(name, pad, "--reach", "%s,%s" % (door, room))
    ran = {place: any(line.startswith("frame") and line.endswith("runs " + place) for line in lines) for place in (door, room)}
    seen = ["stage ended in frame %d, the end in %s" % (ended, over) if ended is not None else "stage not ended",
            "door destroyed" if ran[door] else "door not destroyed"]
    seen += ["$3B=%d in frame %d at %s%s" % (value, frame, place, " in a demo" * demo.get(frame, False))
             for frame, place, _, value in writes(name, pad, 0x3B, 0x3B) if value]
    if ran[room]:
        seen.append("no room in the draw list")
    if name == "mini-nest":
        depth, chains = 0, [(0, 0xFF)]
        starts, sounds = handlers(name, pad)
        for stack, window in starts:
            depth = depth + 1 if window else 0
            if window:
                chains.append((depth, stack))
        deepest, lowest = max(depth for depth, _ in chains), min(stack for _, stack in chains)
        seen.append("%d nest, lowest start at S=$%02X" % (deepest, lowest) if deepest else "none nest")
        if sounds:
            seen.append("a lag handler starts a sound in frame " + ", ".join(map(str, sounds)))
    if pad in JAM:
        seen.append("jams in frame %d" % JAM[pad])
    return "%s, %s: %s" % (name, pad, "; ".join(seen))


def games(pool):
    """The runs that do something else than the README's block says."""
    said = re.search(r"```\n(mini, win: .*?)\n```", README, re.S)[1].splitlines()
    done = list(pool.map(lambda one: game(*one), GAMES))
    return [(line in said, line) for line in done] + [(line in done, "in the README: " + line) for line in said if line not in done]


def table():
    """The README's table of values: the set of each cell. A cell that it doesn't name is 0."""
    values = {}
    number = lambda text: int(text, 16)
    for cells, allowed in re.findall(r"^\| `([0-9A-F -]+)` \| ([0-9A-F, -]+|any) \|", README, re.M):
        if allowed != "any":
            ends = [part.strip().split("-") for part in allowed.split(",")]
            allowed = {value for end in ends for value in range(number(end[0]), number(end[-1]) + 1)}
        for span in re.findall(r"[0-9A-F-]+", cells):
            first, last = span.split("-")[0], span.split("-")[-1]
            for cell in range(number(first), number(last) + 1):
                assert cell not in values, "%04X stands twice in the table" % cell
                values[cell] = set(range(256)) if allowed == "any" else allowed
    assert len(values) > 100, len(values)
    return values


def values(one):
    """Whether each value that the CPU writes in a run is one of the table's, from frame 3 on, when reset is over."""
    allowed, count, strange = table(), 0, set()
    for first, last in (0x06, 0x33), (0x35, 0x196), (0x200, 0x7FF):     # not the scratch, the random number and the stack, which may be anything
        for frame, place, address, value in writes(*one, first, last):
            if frame >= 3:
                count += 1
                if value not in allowed.get(address, {0}):
                    strange.add("$%04X=%02X at %s" % (address, value, place))
    return not strange and count > 1000, "%s, %s: %d changes of RAM, all in the table" % (*one, count) if not strange else "%s, %s: not in the table: %s" % (
        *one, ", ".join(sorted(strange)[:20]))


def power_on():
    """Mini-Contra from random RAM and from each first bank: what the start leaves as it was is only free stack in $01C0-$01FF and $07E0-$07FF."""
    frames, results = 200, []
    with tempfile.TemporaryDirectory() as folder:
        def ram(program, *more):
            trace = os.path.join(folder, "trace")
            done = subprocess.run([compare.CONTRA, "replay", os.path.join(pads.FOLDER, "win.pads"), "--rom", program, "--other-rom", "--trace", trace, *more],
                                  capture_output=True, text=True)
            assert done.returncode == 0, done.stderr
            with open(trace, "rb") as file:
                file.seek(2048 * frames)
                return file.read(2048)

        zero = ram(rom("mini"))
        for seed in range(3):
            chance = random.Random(seed)
            other = ram(rom("mini"), *(word for at in range(2048) for word in ("--poke", "0:%04X=%02X" % (at, chance.randrange(256)))))
            strange = [at for at in range(2048) if zero[at] != other[at]]
            kept = [at for at in strange if 0x1C0 <= at < 0x200 or 0x7E0 <= at]
            results.append((strange == kept and len(kept) > 32, "RAM %d at power-on: %d cells of $01C0-$01FF and $07E0-$07FF keep it, all else is equal"
                            % (seed, len(kept)) if strange == kept else "cells that differ: " + " ".join("%04X" % at for at in strange)))
        # Our core begins in bank 0. So unused ROM gets a few instructions that choose the bank, before reset.
        with open(rom("mini"), "rb") as file:
            whole = bytearray(file.read())
        reset = labels("mini")["reset_vector"]
        at = 0x1000F - 0xFFFF + 0xF800
        assert set(whole[at:][:16]) == {0xFF} and whole[0x1000C] | whole[0x1000D] << 8 == reset
        for bank in range(4):
            whole[at:at + 8] = bytes([0xA9, bank, 0x8D, 1 + bank, 0xC0, 0x4C, reset & 0xFF, reset >> 8])  # lda #bank, sta prg_rom_banks + bank, jmp
            whole[0x1000C:0x1000E] = 0x00, 0xF8
            program = os.path.join(folder, "first.nes")
            with open(program, "wb") as out:
                out.write(whole)
            text = subprocess.run([compare.CONTRA, "replay", os.path.join(pads.FOLDER, "win.pads"), "--rom", program, "--other-rom", "--watch", "07EC-07EC"],
                                  capture_output=True, text=True).stdout
            # The random number counts how often the idle loop ran, and the free stack holds registers of that loop.
            strange = [cell for cell, (one, two) in enumerate(zip(zero, ram(program))) if one != two and cell != 0x34 and not 0x197 <= cell < 0x200]
            changes = re.findall(r"07EC \w\w>(\w\w)", text)
            right = not strange and changes[0] == "%02X" % (bank or 1)      # a store of 0 to a 0 is no change
            results.append((right, "first bank %d: $07EC first becomes %s, RAM is the same later on" % (bank, changes[0]) if right else
                            "first bank %d: $07EC %s, cells that differ: %s" % (bank, changes[:2], strange)))
    return results


def toys():
    goal = lambda name, *more: [value for *_, value in writes(name, "toy-600", 0x44, 0x44, *more)]
    stained = "--poke", "0:0044=01"
    return [
        ("the goal is met only in PEEK4", [name for name, pad in TOYS[:6] if 1 in goal(name)] == ["toy-peek4"]),
        ("TRUE keeps a goal that is met at power-on", goal("toy-true", *stained) == []),
        ("ANY and SECOND clear it", all(goal(name, *stained) == [0] for name in ("toy-any", "toy-second"))),
    ]


def jammed(tool, run):
    """Our core stops where the CPU jams. So the frames before that are compared as usual, and behind it the other's RAM has to stand still."""
    first = JAM[os.path.basename(run.pads)[:-len(".pads")]]
    status, text = compare.replay(tool, run)
    if status != 3 or "frame %d:" % first not in text:
        return compare.Result("error", "our core doesn't jam in frame %d: %s" % (first, text))
    with tempfile.TemporaryDirectory() as folder:
        trace, before = os.path.join(folder, "trace"), os.path.join(folder, "before.pads")
        compare.REFERENCES[tool](run, trace)
        with open(trace, "rb") as file:
            frames = [file.read(compare.RAM) for _ in open(run.pads)]
        if len(frames[-1]) != compare.RAM or len(set(frames[first:])) != 1 or frames[first - 2] == frames[first - 1]:
            return compare.Result("error", "it goes on behind frame %d, or stops earlier" % first)
        with open(run.pads) as file, open(before, "w") as out:
            out.writelines(file.readlines()[:first])
        return compare.compare(tool, run._replace(pads=before))


def main(args):
    if args not in ([], ["quick"]):
        sys.exit(__doc__)
    subprocess.run([os.path.join(HERE, "build.sh")], check=True)
    failed = 0

    def report(right, text):
        nonlocal failed
        failed += not right
        print(("" if right else "WRONG: ") + text, flush=True)

    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        for name, content in pads.INPUTS.items():
            with open(os.path.join(pads.FOLDER, name + ".pads")) as file:
                report(file.read() == "".join("%02X %02X\n" % pair for pair in content), name + ".pads is what pads.py writes")
        with open(os.path.join(HERE, "build.sh")) as script:
            for name, digest in re.findall(r"^build (\S+) +([0-9a-f]{64})", script.read(), re.M):
                report(re.search(r"\| `%s` \|.*`%s`" % (name, digest), README) is not None, name + " has the hash that the README names")
        for right, text in games(pool):
            report(right, text)
        for right, text in pool.map(values, [one for one in GAMES if one[1] not in JAM and one[0] in ("mini", "mini-nest", "mini-easy")]):
            report(right, text)
        for right, text in power_on():
            report(right, text)
        for text, right in toys():
            report(right, text)
        if args:
            return failed != 0
        os.sched_setaffinity(0, sorted(os.sched_getaffinity(0))[:2 * JOBS])  # Mesen's threads would spin on every CPU there is
        jobs = []
        for name, pad in GAMES + TOYS:
            for tool in ("ratnes", "mesen"):
                for phase in LONG if pad.startswith("random") else PHASES:
                    run = compare.Run("%s, %s" % (name, pad), rom(name), os.path.join(pads.FOLDER, pad + ".pads"), phase, True, None)
                    jobs.append((tool, run, pool.submit(jammed if pad in JAM else compare.compare, tool, run)))
        counts, without = collections.Counter(), collections.Counter()
        for tool, run, job in jobs:
            why, text, also = job.result()
            counts[tool] += why is None
            if why:
                report(False, "%s, phase %s, on %s: %s: %s" % (run.name, run.phase, tool, why, text))
            if also:
                without[run.name] += 1
        print("equal in every byte of every frame: " + ", ".join(
            "%d of %d runs on %s" % (counts[tool], sum(job[0] == tool for job in jobs), tool) for tool in ("ratnes", "mesen")))
        report(without == BRANCHES, "different from Mesen without --mesen-branches: " + "; ".join(
            "%s: %d" % one for one in without.items()))
    return failed != 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
