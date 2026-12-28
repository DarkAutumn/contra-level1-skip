"""Do the titles in a recorded run fit the `begin C057` line of a claim?

    python3 title-check.py CLAIM TITLES TRACE...

TRACE is what `contra replay PADS --trace FILE` writes, 2,048 bytes of RAM for each frame. A title is a stretch of records with $18=0 behind one with another $18, and its first record with $1B=0 is looked at; the one after power-on doesn't count, the map from RESET has it. TITLES is how many each trace has to show at least, so that a
run on the wrong console, which leaves the story early, isn't taken for a good one. Exit 1 if a byte lies outside its set or titles are missing.

RAM only: S, the place of the CPU and whether an NMI waits aren't in a trace.
"""

import sys
from pathlib import Path

RAM = 2048


def numbers(text):
    first, _, last = text.partition("-")
    return range(int(first, 16), int(last or first, 16) + 1)


def begin(claim):
    lines = [line.split() for line in claim.splitlines() if line.startswith("begin C057 ")]
    if len(lines) != 1:
        sys.exit("the claim has to have one line `begin C057`")
    facts = {}
    for word in lines[0][3:]:
        cells, _, values = word.partition("=")
        for cell in numbers(cells):
            facts[cell] = {v for part in values.split(",") for v in numbers(part)}
    return facts


def titles(ram):
    due = False  # power-on
    for at in range(0, len(ram), RAM):
        if ram[at + 0x18]:
            due = True
        elif due and ram[at + 0x1B] == 0:
            due = False
            yield at // RAM, ram[at:at + RAM]


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    facts, wanted, good = begin(Path(sys.argv[1]).read_text()), int(sys.argv[2]), True
    for name in sys.argv[3:]:
        ram = Path(name).read_bytes()
        if len(ram) % RAM:
            sys.exit(f"{name}: not whole records of {RAM} bytes")
        found = 0
        for record, state in titles(ram):
            found += 1
            wrong = [f"{cell:04X}={state[cell]:02X}" for cell, values in sorted(facts.items()) if state[cell] not in values]
            good &= not wrong
            print(f"{name}: title in record {record}: " + ("outside: " + " ".join(wrong) if wrong else f"all {len(facts)} bytes fit"))
        if found < wanted:
            good = False
            print(f"{name}: {found} titles, {wanted} wanted")
    sys.exit(0 if good else 1)


main()
