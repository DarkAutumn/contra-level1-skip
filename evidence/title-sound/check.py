"""Which values can stand in $011E, $011F, $0148-$014D and $015A-$015F, bytes that the sound engine leaves behind and that nothing sets again at a title?

    python3 check.py            all three ways, and whether they agree: two to four minutes, needs a C compiler
    python3 check.py walk       only the walk through the sounds' data, with the sounds that each value comes from: a second
    python3 check.py stores     every store in the code of all eight banks that could reach these bytes or $36

Reads nes-contra-us/baserom.nes, and nes-contra-us/contra.dbg for `stores`. Written without knowledge of proof/pieces/streams.py, to check it.
"""

import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "proof"))
from program import OPCODES, PRG, ROOT, STORES, Instruction, Symbols, offset, show  # noqa: E402

ROM = ROOT / "nes-contra-us/baserom.nes"
CELLS = [0x11E, 0x11F, *range(0x15A, 0x160)]
COUNTS = range(0x148, 0x14E)  # how often a part was played, by slot
REST = 0x1000  # added to a cell: what stands there between two ticks, not what is stored on the way
MASTER = 0x8710  # points to the table of sounds, three bytes each: slot and further slots, address of the data


def byte(pc):
    return PRG[offset(7 if pc >= 0xC000 else 1, pc)]


def word(pc):
    return byte(pc) | byte(pc + 1) << 8


class Walk:
    """Reads each sound's data as `1:80D5` does, for ever or until it ends. How it is read depends on the data alone, not on what an earlier sound left."""

    def __init__(self):
        self.found = defaultdict(lambda: defaultdict(set))  # cell, value: the sounds
        for sound in range(1, 0x5A):  # 5A-5D are samples, without data of this kind
            entry = word(MASTER) + 3 * sound
            for k in range((byte(entry) >> 3 & 3) + 1):
                self.slot(sound, byte(entry + 3 * k) & 7, word(entry + 3 * k + 1))

    def slot(self, sound, slot, start):
        low = byte(start) < 0x30  # Such data has other commands.
        place, back, count = start, None, 0
        seen = set()
        while place is not None and (place, back, count) not in seen:
            seen.add((place, back, count))
            place, back, count = self.command(sound, slot, low, place, back, count)
        self.found[REST + 0x148 + slot][count].add(sound)

    def command(self, sound, slot, low, p, back, count):
        b = byte(p)
        high, nibble = b >> 4, b & 15
        if b >= 0xFD if low else high == 0xF:
            return self.jump(sound, slot, p, nibble, back, count)
        if high > 2 if low else high < 0xD:  # A note: the rest comes with a later tick.
            self.found[REST + 0x148 + slot][count].add(sound)
        if low:
            if high == 2:
                p += 2 if nibble else 3
            elif high == 1:
                p += 2 if b == 0x10 else 1
            else:
                p += 3 if b == 0xF8 else 2
        elif slot == 3 or high < 0xD:
            p += 1
        elif high == 0xD:
            if slot != 2:
                self.found[0x11E + slot][byte(p + 2)].add(sound)  # 1:8546
            p += 2 if slot == 2 else 4
        elif nibble < 5:
            self.found[0x15A + slot][nibble].add(sound)  # 1:8560
            p += 1
        elif nibble == 0xB:
            p += 2 if byte(p + 1) == 0xFF else 3
        else:
            p += 2 if nibble == 0xC else 1
        return p, back, count

    def jump(self, sound, slot, p, nibble, back, count):
        if nibble == 0xF:  # The part is over, or the sound.
            return back, None, count
        if nibble != 0xE:  # A part, called.
            return word(p + 1), p + 3, count
        count = count + 1 & 255
        self.found[0x148 + slot][count].add(sound)
        if count == byte(p + 1):
            return p + 4, back, 0
        if not count - byte(p + 1) & 0x80:
            count = count - 1 & 255
        return word(p + 2), back, count

    def values(self, cell):
        return set(self.found[cell]) if cell in self.found else set()


def engine(*args):
    """What the ROM's own code stores, on the small CPU in engine.c: cell, values."""
    with tempfile.TemporaryDirectory() as folder:
        program = Path(folder) / "engine"
        subprocess.run(["cc", "-O2", "-o", program, HERE / "engine.c"], check=True)
        text = subprocess.run([program, ROM, *map(str, args)], check=True, capture_output=True, text=True).stdout
    return {int(cell, 16): {int(v, 16) for v in values.split()} for cell, _, values in (line.partition(":") for line in text.splitlines())}


def said(values):
    return " ".join(f"{v:02X}" for v in sorted(values)) or "never written"


def stores():
    """Also finds what can't hit, such as a player's bytes with X of 0 or 1. Those were read by hand."""
    for at in sorted(Symbols().code):
        if PRG[at] not in OPCODES:  # a byte of data
            continue
        i = Instruction(at)
        if i.name not in STORES or i.mode in ("imp", "acc"):
            continue
        reach = "through a pointer" if i.mode in ("indx", "indy") else ""
        if not reach and i.arg < 0x2000:
            span = 0 if i.mode in ("zp", "abs") else 255
            hits = [c for c in (0x36, *CELLS, *COUNTS) if ((c - i.arg) % (256 if i.mode in ("zpx", "zpy") else 0x800)) <= span and (c < 256 or i.mode not in ("zp", "zpx", "zpy"))]
            reach = " ".join(f"{c:04X}" for c in hits)
        if reach:
            print(show(at), i, "  ", reach)


def main():
    walk = Walk()
    if sys.argv[1:] == ["walk"]:
        for cell in CELLS:
            print(f"{cell:04X}: {said(walk.values(cell))}")
            for value, sounds in sorted(walk.found[cell].items()) if cell < 0x120 else ():
                print(f"    {value:02X} by", said(sounds))
        for cell in COUNTS:
            stored, rest = (max(walk.values(c), default=0) for c in (cell, REST + cell))
            print(f"{cell:04X}: at most {stored:02X} on the way, {rest:02X} between two ticks")
        return
    alone, mixed = engine("alone"), engine("mixed", 3000000, 7)
    good = True
    for cell in CELLS:
        mine = walk.values(cell)
        good &= mine == alone[cell] and mixed[cell] <= mine
        print(f"{cell:04X}: {said(mine)}\n      each sound alone: {'the same' if alone[cell] == mine else said(alone[cell])}; mixed: {'none other' if mixed[cell] <= mine else said(mixed[cell] - mine)}")
    for cell in (c + r for c in COUNTS for r in (0, REST)):
        mine = walk.values(cell) | {0}  # play_sound stores 0
        good &= mine == alone[cell] | {0} and mixed[cell] <= mine
        print(f"{cell % REST:04X} {'between ticks' if cell >= REST else 'on the way'}: at most {max(mine):02X}; each sound alone {max(alone[cell] | {0}):02X}, mixed {max(mixed[cell] | {0}):02X}")
    for tune in (0x4E, 0x26):
        behind = engine("title", 6000, 7, f"{tune:X}")
        for cell in CELLS[:2]:
            mine = {v for v, sounds in walk.found[cell].items() if tune in sounds}
            good &= behind[cell] == mine
            print(f"{cell:04X} behind {tune:02X}: {said(behind[cell])}; in its data: {said(mine)}")
    print("all agree" if good else "THEY DIFFER")
    sys.exit(not good)


if __name__ == "__main__":
    if sys.argv[1:] == ["stores"]:
        stores()
    else:
        main()
