#!/usr/bin/env python3
"""Replays an input on the proof-checked ratnes and on our core, compares all RAM in every frame, and shows the chain of handlers at its end.

    scripts/one_player.py PADS PHASE [CORE]     PHASE is DOT/GET, 0/0 to 2/1; CORE is `contra`, crates/target/release/contra if not given

Run it from the project's root. Two frames without buttons are added, so that the last nested handler begins and its return address can be read. The low byte of the stack pointer at `7:C060`
is worked out from ratnes's own stack bytes. Exit status 1 if the file doesn't count: it has to hold one player's game, with pad 2 at 00 in every line and no opposite directions.
"""
import hashlib
import os
import subprocess
import sys
import tempfile

pads, phase = sys.argv[1:3]
core = sys.argv[3] if len(sys.argv) > 3 else "crates/target/release/contra"
dot, get = phase.split("/")
lines = [line.split() for line in open(pads)] + [["00", "00"]] * 2

ask = "".join("step_n 1 %s %s\npeek 0000 2048\n" % tuple(line) for line in lines) + "quit\n"
RATNES = ["../ratnes/bazel-bin/ratnes", "pipe", "nes-contra-us/baserom.nes", "--power-on-dot-offset", dot, "--power-on-get-first", get]
run = subprocess.run(RATNES, input=ask, capture_output=True, text=True, check=True)
frames = [bytes.fromhex(line.split()[3]) for line in run.stdout.splitlines() if line.startswith("ok peek")]
assert len(frames) == len(lines)
with tempfile.TemporaryDirectory() as folder:
    path, trace = os.path.join(folder, "p.pads"), os.path.join(folder, "t")
    with open(path, "w") as out:
        out.write("".join(" ".join(line) + "\n" for line in lines))
    subprocess.run([core, "replay", path, "--dot-offset", dot, "--get-first", get, "--trace", trace], check=True, stdout=subprocess.DEVNULL)
    ours = open(trace, "rb").read()
ram = b"".join(frames)
differ = next((n for n in range(len(frames)) if ours[n * 2048:][:2048] != frames[n]), None)
print("%d frames on ratnes, SHA-1 of its RAM %s; our core: %s" % (len(frames), hashlib.sha1(ram).hexdigest(), "equal in every byte" if differ is None else "DIFFERS from frame %d" % differ))
held = [int(line[0], 16) for line in lines]
against = [why for why, found in (
    ("our core has other RAM", differ is not None),
    ("two players are chosen", any(frame[0x18] == 5 and frame[0x22] for frame in frames)),
    ("pad 2 is used", any(line[1] != "00" for line in lines)),
    ("pad 1 presses opposite directions", any(pad & 0xC0 == 0xC0 or pad & 0x30 == 0x30 for pad in held)),
) if found]
print("counts as one player with one normal pad: %s" % ("NO: " + ", ".join(against) if against else "yes"))

# Every handler of the last frames: our core says with which stack pointer it began and before which instruction it came, and ratnes shows that return address there 60 cycles into the frame.
LAST = 12
last = len(lines) - LAST
ask = "".join("step_n 1 %s %s\n" % tuple(line) for line in lines[:last])
ask += "".join("step_cycles 60 %s %s\npeek 0000 512\nstep_n 1 %s %s\n" % tuple(line * 2) for line in lines[last:]) + "quit\n"
run = subprocess.run(RATNES, input=ask, capture_output=True, text=True, check=True)
stacks = [bytes.fromhex(line.split()[3]) for line in run.stdout.splitlines() if line.startswith("ok peek")]
with tempfile.TemporaryDirectory() as folder:
    path = os.path.join(folder, "p.pads")
    with open(path, "w") as out:
        out.write("".join("%s %s\n" % tuple(line) for line in lines))
    rows = subprocess.run([core, "instructions", path, "--dot-offset", dot, "--get-first", get, "--frames", "%d-%d" % (last, len(lines) - 1)],
                          check=True, capture_output=True, text=True).stdout.splitlines()
rows = [row.split() for row in rows if row[0] != "#"]
least = {}
for now, row in enumerate(rows):
    if row[4] != "7:C060":
        continue
    frame, sp = int(row[0]), int(row[10], 16)
    seen = stacks[frame - last]
    at = seen[0x100 + sp + 3] << 8 | seen[0x100 + sp + 2]
    # Only a lag handler goes to `handle_sounds_set_ppu_scroll_rti`.
    kind = "lag" if any(after[4] == "7:C0B6" for after in rows[now:now + 12]) else "new logic frame"
    # Where our core goes on once the handler has given the stack back.
    back = next((after[4].split(":")[1] for after in rows[now + 1:] if int(after[10], 16) >= sp + 3 and after[4] != "7:C0B5"), "nowhere here")
    print("frame %d: a handler begins with S=%02X (%s) and returns to %s; ratnes has %04X there" % (frame, sp, kind, back, at))
    least[kind] = min(least.get(kind, 0xFF), sp)
for kind, sp in sorted(least.items()):
    print("lowest S at a C060 in these %d frames, %s: %02X" % (LAST, kind, sp))
print("$18 $1C $2C $2D $30 $3B at the end: " + " ".join("%02X" % frames[-1][at] for at in (0x18, 0x1C, 0x2C, 0x2D, 0x30, 0x3B)))
sys.exit(1 if against else 0)
