"""The NMI handler for a frame's work (7:C060 to its RTI), the idle loop and the start from RESET.

    python3 nmi.py parts > nmi-parts.piece      the routines in it that a search has to find
    python3 nmi.py map [FOUND.map] > nmi.map    the handler, the loop and the start: written here row by row, for `spancheck --piece`
    python3 nmi.py title [FOUND.map]            the same handlers for the second beginning, the title of a later game: its idle loop, and the end of its first frame
    python3 nmi.py handover TITLE.map           the map found for `flow.py title`, with the way on from its stop at 7:C0AB
    python3 nmi.py claim [t3.claim]             a claim (t1.claim if none is named) with both beginnings. Needs `mkpiece.py facts > sound.facts` first

A search can't write the second one: it joins rows, and would have to keep them apart by which group of lists they stand for. See nmi.md. `flow.py` has the cases that a frame can begin in.
"""

import re
import sys
from pathlib import Path

import draw

ARG = sys.argv[1] if len(sys.argv) > 1 else ""

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

# flow.py prints when it's run, so only its definitions are read.
FLOW = {"__name__": "flow", "__file__": str(HERE / "flow.py"), "sys": sys}
exec((HERE / "flow.py").read_text().split('\nprint("# Made by flow.py')[0], FLOW)
CASES, SLOTS, AFTER, BLOCKS, BUILT, NONE = (FLOW[name] for name in ("CASES", "SLOTS", "AFTER", "BLOCKS", "BUILT", "NONE"))
CALM = draw.CALM
# S at the entry of what the handler calls, since it begins at BD to FC itself.
DEPTHS = "B7-F6"

# ---------------------------------------------------------------- the lists, in groups

EMPTY = (0, {})
GROUPS = {f"play{k}": lists for k, lists in enumerate(draw.layers())}
GROUPS["text"] = [EMPTY] + draw.text_lists()
GROUPS["built"] = [EMPTY, (draw.size((draw.COLUMN, draw.ATTRIBUTES)), draw.headers((draw.COLUMN, draw.ATTRIBUTES)))]
OPEN = {name: draw.one_of(lists, False) for name, lists in GROUPS.items()}
CLOSED = {name: draw.one_of(lists, True) for name, lists in GROUPS.items()}
# At a game's end the list is cut off by a 0 at its beginning, and its length stays.
OPEN["none"] = "0700=00 0021:{00-65}"
CLOSED["none"] = "0700=00 0021:{00-66}"
# Before a title the frame draws nothing.
OPEN["empty"], CLOSED["empty"] = "0021=00 0700=00", "0021=01 0700=00"


DRAINS = {"empty": "none"}


def group_of(case, blocks):
    """The groups that hold the lists a frame leaves for this case."""
    if case == "level_5":
        return "none"
    if case == "level_3":
        return "built"
    if "0018=00" in CASES[case] and blocks in NONE:
        return "empty"
    if "0023=00" in CASES[case]:
        return "text"
    if blocks in NONE:
        return "play0"
    if blocks in BUILT:
        return next(name for name, lists in GROUPS.items() if name.startswith("play") and draw.size((draw.COLUMN, draw.ATTRIBUTES)) in dict(lists) and dict(lists)[draw.size((draw.COLUMN, draw.ATTRIBUTES))] == draw.headers((draw.COLUMN, draw.ATTRIBUTES)))
    return f"play{BLOCKS.index(blocks) - len(NONE)}"


# Where a frame of one case may end: the place of its RTS, the next case, the group.
ENDS = {name: sorted({(at, case, group_of(case, blocks)) for places, cases, lists in after for at in places.split() for case in cases.split() for blocks in lists}) for name, after in AFTER.items()}
RESTS = sorted({(case, group) for ends in ENDS.values() for _, case, group in ends})


def reached(case):
    """All rests that can follow while a handler of this case is on the stack, since a frame may nest behind 7:C0AF."""
    out, todo = set(), [case]
    seen = set()
    while todo:
        c = todo.pop()
        if c in seen:
            continue
        seen.add(c)
        for _, after, group in ENDS[c]:
            out.add((after, group))
            todo.append(after)
    return sorted(out)



# ---------------------------------------------------------------- a small walk that writes the rows

from program import Instruction, offset  # noqa: E402

CYCLES = {"imp": 2, "acc": 2, "imm": 2, "zp": 3, "zpx": 4, "abs": 4, "absx": 5, "absy": 5, "indy": 6, "rel": 4}


class State:
    """What a row says beyond the words that stay: registers as "=05", "<A" or nothing, the Z flag, time, flags of the PPU, bytes on the stack, a few bytes of RAM."""

    def __init__(self, pc, words, s=0, bank="b=0-7", t=0, **known):
        self.pc, self.words, self.s, self.bank, self.t = pc, words, s, bank, t
        self.regs = {"A": "<A", "X": "<X", "Y": "<Y"}
        self.z, self.stack, self.ram, self.flags = None, {}, {}, dict(known)

    def copy(self):
        out = State(self.pc, self.words, self.s, self.bank, self.t)
        out.regs, out.z, out.stack, out.ram, out.flags = dict(self.regs), self.z, dict(self.stack), dict(self.ram), dict(self.flags)
        return out

    def key(self):
        return self.pc, self.s, self.words, self.bank

    def join(self, other):
        """What both say. True if that is less than this one said."""
        before = self.text()
        self.regs = {r: v if other.regs[r] == v else None for r, v in self.regs.items()}
        self.z = self.z if self.z == other.z else None
        self.t = min(self.t, other.t)
        for name in ("stack", "ram", "flags"):
            mine, its = getattr(self, name), getattr(other, name)
            setattr(self, name, {k: v for k, v in mine.items() if its.get(k) == v})
        return self.text() != before

    def text(self, way=""):
        words = [f"row {self.pc:04X}", self.bank] + [f"s={self.s}"] * bool(self.s)
        words += [r + v for r, v in self.regs.items() if v]
        words += [f"P={4 | 2 * self.z:02X}/06"] if self.z is not None else []
        words += [f"{k}={v}" for k, v in self.flags.items() if v is not None] + [f"t={self.t}"] * (self.t > 0)
        words += [("e" if at == 0 else f"e-{at}") + v for at, v in sorted(self.stack.items())]
        words += [f"{c:04X}={v:02X}" for c, v in sorted(self.ram.items())]
        return " ".join(words + [self.words]) + (f" | {way}" if way else "")

    def push(self, value):
        self.stack = {**self.stack, self.s: value} if value else {k: v for k, v in self.stack.items() if k != self.s}
        self.s += 1

    def pull(self):
        self.s -= 1
        value = self.stack.pop(self.s, None)
        self.stack = {k: v for k, v in self.stack.items() if k < self.s}
        return value


def number(value):
    return int(value[1:], 16) if value and value[0] == "=" else None


class Walk:
    """Follows the program from some states on, and writes a row for each place."""

    def __init__(self, calls, apart=()):
        # At the places in `apart` the rows are kept apart by X.
        self.calls, self.apart, self.rows, self.ways, self.order = calls, apart, {}, {}, []
        self.exits = set()

    def run(self, starts):
        todo = list(starts)
        while todo:
            state = todo.pop(0)
            key = self.key(state)
            if key in self.rows:
                if not self.rows[key].join(state):
                    continue
            else:
                self.rows[key] = state
                self.order.append(key)
            todo += self.step(self.rows[key].copy())

    def key(self, st):
        return (*st.key(), st.regs["X"] if st.pc in self.apart else None)

    def lines(self):
        return [self.rows[key].text(self.ways.get(key, "")) for key in self.order]

    def step(self, st):
        key = self.key(st)
        called = self.calls[st.pc](st) if st.pc in self.calls else None
        if called:
            name, after = called
            self.ways[key] = f"call {name}"
            return after
        i = Instruction(offset(7 if st.pc >= 0xC000 else int(st.bank[2:]), st.pc))
        name, arg = i.name, i.arg
        nxt = st.copy()
        nxt.pc += i.size
        nxt.flags["i"] = None if name == "STA" and arg == 0x2000 else 0
        spent = CYCLES.get(i.mode, 6)
        zero = None

        def value(v):
            return None if number(v) is None else int(number(v) == 0)

        if name in ("LDA", "LDX", "LDY"):
            v = f"={arg:02X}" if i.mode == "imm" else f"={st.ram[arg]:02X}" if i.mode in ("zp", "abs") and arg in st.ram else None
            if i.mode == "absy" and arg == 0xFFD0:
                v = st.regs["Y"]  # That table counts from 0 up
            nxt.regs["A" if name == "LDA" else name[2]] = v
            zero = value(v)
            nxt.z = zero
            if arg == 0x2002 and i.mode == "abs" and st.t:
                nxt.flags["v"] = 0
        elif name in ("STA", "STX", "STY"):
            v = st.regs["A" if name == "STA" else name[2]]
            if arg == 0x2000:
                nxt.flags["n"] = 0 if number(v) == 0 else None
                if nxt.flags["n"] is None and st.flags.get("v") != 0:
                    nxt.flags["q"] = None
            elif arg == 0x4014:
                spent = 518
            elif i.mode in ("zp", "abs") and arg in st.ram:
                if number(v) is None:
                    nxt.ram.pop(arg, None)
                else:
                    nxt.ram[arg] = number(v)
            elif i.mode == "absy" and arg == 0xFFD0:
                nxt.bank = f"b={number(st.regs['Y'])}"
        elif name in ("INC", "DEC") and i.mode == "zp":
            spent = 5
            if arg in st.ram:
                nxt.ram[arg] = st.ram[arg] + (1 if name == "INC" else 255) & 255
            nxt.z = value(f"={nxt.ram[arg]:02X}") if arg in st.ram else None
        elif name in ("INX", "INY", "DEX", "DEY"):
            r = name[2]
            v = number(st.regs[r])
            nxt.regs[r] = None if v is None else f"={v + (1 if name[0] == 'I' else 255) & 255:02X}"
            nxt.z = value(nxt.regs[r])
        elif name in ("TXA", "TYA", "TAX", "TAY"):
            nxt.regs[name[2]] = st.regs[name[1]]
            nxt.z = value(nxt.regs[name[2]])
        elif name in ("PHA", "PHP"):
            spent = 3
            nxt.push(st.regs["A"] if name == "PHA" else "=04/04")  # The checker always wants to know bit 2 of P.
        elif name in ("PLA", "PLP"):
            spent = 4
            v = nxt.pull()
            if name == "PLA":
                nxt.regs["A"] = v
            nxt.z = value(v) if name == "PLA" else None
        elif name == "JSR":
            spent = 6
            nxt.push(f"={st.pc + 2 >> 8:02X}")
            nxt.push(f"={st.pc + 2 & 255:02X}")
            nxt.pc = arg
        elif name == "JMP":
            spent = 3
            nxt.pc = arg
        elif name == "RTS":
            spent = 6
            low, high = nxt.pull(), nxt.pull()
            nxt.pc = (number(high) << 8 | number(low)) + 1
        elif name == "RTI" and st.s:
            # Not a handler's: a root goes back into the loop, to one of its four places.
            self.ways[key] = "cut e-1"
            out = []
            for place in LOOPS:
                back = nxt.copy()
                back.pc, back.s, back.stack, back.z = place, 0, {}, None
                out.append(back)
            return out
        elif name == "RTI":
            self.exits.add((st.words, st.bank))
            return []
        elif name == "TXS":
            nxt.s, nxt.stack = 0, {}
        elif name == "ADC":
            nxt.regs["A"], nxt.z = None, None
        elif name == "CPY" or name == "CMP" or name == "CPX":
            nxt.z = None
        elif name in ("BEQ", "BNE", "BPL"):
            taken = nxt.copy()
            taken.pc = arg
            taken.t = max(0, st.t - 3)
            nxt.t = max(0, st.t - 2)
            if name == "BPL":
                return [nxt, taken]
            taken.z, nxt.z = (1, 0) if name == "BEQ" else (0, 1)
            return [s for s in (nxt, taken) if st.z is None or s.z == st.z]
        elif name not in ("CLD", "SEI", "CLC"):
            raise NotImplementedError(f"{i} at {st.pc:04X}")
        nxt.t = max(0, st.t - spent)
        return [nxt]


# ---------------------------------------------------------------- what is called

SOUND = draw.SOUND
TIME = {"palettes": 600, "drain": 1600}


START = "n=0 q=0 i=0 001B=00"
# What the first tick behind RESET finds.
SILENT = "0106-010B=00 0120=00 0148-014B=00"


def assumed():
    """The contracts that the rows below call, each by its name."""
    out = [
        "routine write_palette_colors_to_ppu assumed\nwrites 0036\nexit CCB7 b<b n=0 v=0 q=0 i=0 t=500 u=600 001B=00\nrow CC81 n=0 q=0 v=0 i=0 t=18900 001B=00\n",
        *(f"routine {name} assumed\nwrites {SOUND}\nputs 07ED={{01}}\nexit 8102 b=1 v=0 q=0 i=0 t=500 u=16000 001B=01 {draw.ENGINE}\nrow 80D5 b=1 v=0 q=0 i=0 t=17000 001B=01 {before}\n" for name, before in (("handle_sound_slots", draw.ENGINE), ("handle_sound_slots_first", SILENT))),
        f"routine load_controller_state assumed\nwrites {SOUND} 0000-0007 00F1-00F2 00F5-00F6 00F9-00FA\nputs 07ED={{01}}\nexit C396 b<b {CALM}\nrow C35B {CALM}\n",
        f"routine init_APU_channels_at_start assumed\nwrites 00F7 00E0-00EF 0100-0185\nputs 07ED={{00-07}}\nexit C192 {START} {SILENT}\nrow C183 {START} 0100-0185=00\n",
        f"routine draw_sprites assumed\nwrites {SOUND} 0000-000D 0035 0200-0302\nputs 07ED={{01}}\nexit AEE2 b=1 {CALM}\nrow AE9D b=1 {CALM}\n",
    ]
    return out


def parts():
    """What a search finds: the same contracts, not assumed, each at the depths at which the handler can call it."""
    out = [
        "contract 0 routine write_palette_colors_to_ppu\nat DEPTHS\nrow CC81 n=0 q=0 v=0 i=0 t=18900 001B=00\n",
        f"contract 1 routine load_controller_state\nat DEPTHS\nrow C35B {CALM}\n",
        f"contract 2 routine draw_sprites\nat DEPTHS\nrow AE9D b=1 {CALM}\n",
    ]
    out = [t.replace("DEPTHS", DEPTHS) for t in out]
    out.append(f"contract 3 routine init_APU_channels_at_start\nat FD\nrow C183 {START} 0100-0185=00\n")
    for k, c in enumerate(closers()):
        c.at = DEPTHS
        out.append(c.text(4 + k, False))
    return out


def closers():
    """`7:CBB9` puts the last 0 behind the list."""
    return [draw.Contract(f"write_0_{name}", f"CBB9 b=1 {CALM} {OPEN[name]}", [f"CBC5 b=1 {CALM} {CLOSED[name].replace('0021:{00-66}', '0021:{01-66}')}"], f"{SOUND} 0021 0700-0765", "07ED={01}", at=DEPTHS) for name in OPEN]


def drained(words, group):
    return words.replace(" " + CLOSED[group], " 0021=00 0700=00")


# Behind RESET, until the first NMI: the first of the cases, the one with $18=0, and an empty list without its last 0.
FIRST = f"{next(iter(CASES.values()))} {SLOTS} {SILENT} 0021=00 0700=00"


def rest(case, group):
    return f"{CASES[case]} {SLOTS} {draw.ENGINE} {CLOSED[group]}"


def behind(st, pc, bank=None, words=None, spent=None, **flags):
    """The state at the RTS of what was called."""
    out = st.copy()
    out.pc, out.z, out.regs = pc, None, dict.fromkeys("AXY")
    out.t = 0 if spent is None else max(0, st.t - spent)
    out.flags = {"i": 0, **flags}
    if bank:
        out.bank = bank
    if words:
        out.words = words
    return out


def calls(case, group, first=False):
    ticked, busy = f"{CASES[case]} {SLOTS} {draw.ENGINE} 0021=00 0700=00", {}
    before = FIRST if first else ticked

    def bank_1(st):
        # The first time cycles count, so the few steps are written out.
        return None if st.t else ("load_bank_number", [behind(st, 0xC145, "b=1")])

    def frame(st):
        after = []
        for at, then, lists in ENDS[case]:
            words = f"{CASES[then]} {SLOTS} {draw.ENGINE} {OPEN[lists]}"
            busy[words] = (then, lists)
            after.append(behind(st, int(at, 16), "b=0-7", words))
        return f"frame_{case}", after

    def close(st):
        then, lists = busy[st.words]
        return f"write_0_{lists}", [behind(st, 0xCBC5, "b=1", rest(then, lists))]

    return {
        0xCC81: lambda st: ("write_palette_colors_to_ppu", [behind(st, 0xCCB7, spent=TIME["palettes"], n=0, v=0, q=0, i=0)]),
        0xCBC9: lambda st: (f"drain_{DRAINS.get(group, group)}", [behind(st, 0xCC28, words=before, spent=TIME["drain"], i=None, v=0, q=0)]),
        0xC139: bank_1,
        0x80D5: lambda st: ("handle_sound_slots_first" if first else "handle_sound_slots", [behind(st, 0x8102, words=ticked)]),
        0xC35B: lambda st: ("load_controller_state", [behind(st, 0xC396)]),
        0xC23B: frame,
        0xAE9D: lambda st: ("draw_sprites", [behind(st, 0xAEE2)]),
        0xCBB9: close,
    }


def handler(case, group, first=False):
    walk = Walk(calls(case, group, first))
    entry = State(0xC060, FIRST if first else rest(case, group), t=20000, q=0, i=0)
    entry.ram[0x1B] = 0
    walk.run([entry])
    # A frame may nest behind 7:C0AF, and leaves any rest that can follow.
    nested = []
    for then, lists in reached(case):
        st = State(0xC0AF, rest(then, lists), 4, "b=1", i=0)
        st.regs = dict.fromkeys("AXY")
        st.stack = {0: "=04/04", 1: "<A", 2: "<X", 3: "<Y"}
        st.ram[0x1B] = 0
        nested.append(st)
    walk.run(nested)
    exits = [f"exit {bank} i=0 001B=00 {words}" for words, bank in sorted(walk.exits)]
    return "\n".join([f"contract 0 handler nmi_{"first" if first else f"{case}_{group}"}", "at BD-FC", "writes 0000-0196 0200-07FF", *exits, *walk.lines()]) + "\n"


# ---------------------------------------------------------------- from RESET to the idle loop

LOOP = 0xC057
LOOPS = (0xC057, 0xC059, 0xC05B, 0xC05D)
PLACES = "{" + ",".join(f"{pc & 255:02X}" for pc in LOOPS) + "}"
ALL = "writes 0000-0196 0200-07FF"


def ranges(cells):
    out = []
    for c in sorted(cells):
        if out and out[-1][1] == c - 1:
            out[-1][1] = c
        else:
            out.append([c, c])
    return " ".join((f"{a:04X}" if a == b else f"{a:04X}-{b:04X}") + "=00" for a, b in out)


def cleared():
    """`7:C017` to `7:C026`: the two calls of clear_memory, step by step with all that they have cleared."""
    rows, zero, low = [], {0x18}, {}

    def row(pc, s, a, x, y, value, stack=""):
        p = f"P={4 | 2 * (value == 0) | value & 0x80:02X}/86" if value is not None else ""
        known = " ".join(f"{c:04X}={v:02X}" for c, v in low.items() if v or c not in zero)
        rows.append(" ".join(f"row {pc:04X} b=0-7 {'s=2' if s else ''} n=0 q=0 i=0 A={a:02X} X={x:02X} Y={y:02X} {p} {stack} {known} {ranges(zero)}".split()))

    def keep(cell, value):
        low[cell] = value
        (zero.discard if value else zero.add)(cell)

    x, y, flag = 0xFF, None, 0xFF
    rows.append("row C017 b=0-7 n=0 q=0 i=0 0018=00")
    rows.append("row C019 b=0-7 n=0 q=0 i=0 A=01 0018=00")
    rows.append("row C01B b=0-7 n=0 q=0 i=0 A=01 X=01 0018=00")
    for at, a, x, y in ((0xC01D, 1, 1, 0xBF), (0xC026, 7, 5, 0xDF)):
        if at == 0xC026:
            said = f"0001=FF {ranges(zero)}"
            rows += [f"row C020 b=0-7 n=0 q=0 i=0 {said}", f"row C022 b=0-7 n=0 q=0 i=0 A=07 {said}", f"row C024 b=0-7 n=0 q=0 i=0 A=07 X=05 {said}"]
        row(at, 0, a, x, y, y)
        stack = f"e=C0 e-1={at + 2 & 255:02X}"
        row(0xC126, 2, a, x, y, y, stack)
        keep(1, a)
        row(0xC128, 2, a, x, y, y, stack)
        a = 0
        row(0xC12A, 2, a, x, y, 0, stack)
        keep(0, 0)
        flag = 0
        while True:
            row(0xC12C, 2, a, x, y, flag, stack)
            to = low[1] << 8 | y
            if to in low:
                keep(to, 0)
            zero.add(to)
            row(0xC12E, 2, a, x, y, flag, stack)
            y = y - 1 & 255
            row(0xC12F, 2, a, x, y, y, stack)
            flag = y - 0xFF & 255
            row(0xC131, 2, a, x, y, flag, stack)
            if flag:
                continue
            row(0xC133, 2, a, x, y, flag, stack)
            keep(1, low[1] - 1 & 255)
            row(0xC135, 2, a, x, y, low[1], stack)
            x = x - 1 & 255
            row(0xC136, 2, a, x, y, x, stack)
            flag = x
            if x & 0x80:
                break
        row(0xC138, 2, a, x, y, x, stack)
    rows.append(f"row C029 b=0-7 n=0 q=0 i=0 0001=01 {ranges(zero)} | call main")
    return rows


def start():
    """RESET with any RAM, up to the cleared one."""
    rows = ["row C001 s=2 b=0-7 n=0 q=0 early"]
    rows += [f"row {pc:04X} s=2 b=0-7 n=0 q=0 early{more}" for pc, more in ((0xC002, ""), (0xC003, ""), (0xC006, ""), (0xC008, ""), (0xC00B, ""), (0xC00D, ""), (0xC00F, " A=00"))]
    walk = Walk({0xC017: lambda st: ("", [])})
    first = State(0xC011, "0018=00", 2, n=0, q=0, i=0)
    first.regs = {"A": "=00", "X": None, "Y": None}
    walk.run([first])
    rows += [line for line in walk.lines() if not line.startswith("row C017")]
    return "\n".join(["contract 0 root start bare", "at FF", "writes 0000-01BF 0200-07FF", *rows, *cleared()]) + "\n"


def rests(pc, s=0, stack=None):
    out = []
    for r in RESTS:
        st = State(pc, rest(*r), s, i=0)
        st.regs, st.stack = dict.fromkeys("AXY"), dict(stack or {})
        st.ram[0x1B] = 0
        out.append(st)
    return out


def main():
    """The cleared RAM, the NMI turned on, and the idle loop."""
    def channels(st):
        return "init_APU_channels_at_start", [behind(st, 0xC192, "b=0-7", FIRST, n=0, q=0)]

    begin = State(0xC029, f"0100-0185=00 {FIRST}", n=0, q=0, i=0)
    begin.regs = dict.fromkeys("AXY")
    begin.ram[0x1B] = 0
    walk = Walk({0xC183: channels}, {0xC02B, 0xC02C, 0xC02F, 0xC031, 0xC032, 0xC038, 0xC039, 0xC03C, 0xC03D})
    walk.run([begin])
    # Whatever an interrupted frame leaves, from the first place on at which one can come.
    walk.run(rests(0xC0F2, 2, {0: "=C0", 1: "=56"}) + rests(LOOP))
    return "\n".join(["contract 0 root main", "at FF", "writes 0000-0196 0200-07FF", *walk.lines()]) + "\n"


def title_loop():
    """The second beginning: the idle loop at the title of a later game, of whose RAM only E holds. Bare, and so is the title's first frame."""
    rows = [f"row {pc:04X} b=0-7 n=1 {FLOW['old']()}" for pc in LOOPS]
    return "\n".join(["contract 0 root title_loop bare", "at FF", ALL, *rows]) + "\n"


def title_frame():
    """As `flow.py title` writes it: it doesn't come back, but goes on in `title_end`."""
    return "\n".join(["contract 0 handler title_frame bare assumed", ALL, f"row C060 e+1=04/04 e+2:{PLACES} e+3=C0 i=0 q=0 t=20000 {FLOW['old']()}"]) + "\n"


def title_end():
    """The end of a title's first frame, that ContraTable's `title` hands over at 7:C0AB: S is counted from the loop here, so the interrupt's three bytes come first."""
    stack = {0: "=C0", 1: f":{PLACES}", 2: "=04/04", 3: "=04/04"}
    first = State(0xC0AB, rest("title", "text"), 7, i=0)
    first.regs, first.stack, first.ram = dict.fromkeys("AXY"), dict(stack), {0x1B: 1}
    walk = Walk({})
    walk.run([first])
    walk.run(rests(0xC0AF, 7, stack) + rests(LOOP))
    return "\n".join(["contract 0 root title_end", "at FF", "writes 0000-0196 0200-07FF", *walk.lines()]) + "\n"


def handover(found):
    """The map found for `flow.py title`, whose search stops at 7:C0AB: there it goes on in `title_end`."""
    head, body = f"table {Path(found).resolve()}\n", []
    for line in Path(found).read_text().splitlines():
        if line.startswith("contract") or body:
            body.append(re.sub(r"\| stop.*$", "| call title_end", line) if line.startswith("row C0AB ") else line)
    first = next(line for line in title_end().splitlines() if line.startswith("row"))
    return head + "\n".join([*body, "contract 0 root title_end assumed", ALL, first]) + "\n"


def claim(name):
    """The claim with both beginnings: power-on and any title. For `later.map` alone the line `begin reset` has to go."""
    facts = " ".join(re.sub(r"[{}]", "", w.replace(":", "=")) for w in FLOW["old"]().split())
    return f"{(HERE.parent / name).read_text().rstrip()}\nbegin reset\nbegin C057 FF {facts}\nagain C057 0018=00 0106-010B=00\n"


def plain(text):
    """A file with sets in braces in the plain words of the map, its contracts numbered."""
    sets, rels, body, contracts = [], [], [], 0
    for line in text.split("\n"):
        words = line.split("#")[0].split()
        if words[:1] == ["table"]:
            for l in (HERE / words[1]).read_text().split("\n"):
                w = l.split("#")[0].split()
                if w[:1] == ["contract"]:
                    break  # It's a found map, of which only the table counts.
                if w[:1] == ["set"]:
                    sets.append(" ".join(w[2:]))
                elif w[:1] == ["relation"]:
                    rels.append(" ".join(w[2:]) or "00:00")
                elif w and w[0] != "span-map":
                    body.append(w)
        elif words:
            if words[0] == "contract":
                words[1], contracts = str(contracts), contracts + 1
            body.append(words)
    # The table keeps its numbers, and the first of two that say the same is used.
    known = {t: n for n, t in reversed(list(enumerate(sets, 1)))}, {t: n for n, t in reversed(list(enumerate(rels)))}

    def one(match):
        text = match[1].replace(";", " ")
        kind = ":" in text
        if text not in known[kind]:
            (rels if kind else sets).append(text)
            known[kind][text] = len(rels) - 1 if kind else len(sets)
        return str(known[kind][text])

    names = {words[3]: words[1] for words in body if words[0] == "contract"}
    lines = []
    for words in body:
        if words[0] == "row" and words[-2] == "call" and words[-1] in names:
            words = [*words[:-1], names[words[-1]]]
        lines.append(re.sub(r"\{([^}]*)\}", one, " ".join(words)))
    head = [f"set {n} {t}" for n, t in enumerate(sets, 1)] + [f"relation {n} {t}" for n, t in enumerate(rels)]
    return "\n".join(["span-map 1", *head, *lines]) + "\n"


def frames():
    out = []
    for case in CASES:
        exits = [f"exit {at} {CALM} {CASES[then]} {SLOTS} {OPEN[lists]}" for at, then, lists in ENDS[case]]
        out.append("\n".join([f"contract 0 routine frame_{case} assumed", "writes 0000-0196 0300-07FF", *exits, f"row C23B {CALM} 0021=00 0700=00 {CASES[case]} {SLOTS}"]) + "\n")
    return out


def neighbours(with_parts=True):
    out = ["contract 0 " + text for text in assumed()]
    out += [c.text(0, True) for c in draw.drains() + closers()]
    out += frames()
    out += [t.replace("contract %d", "contract 0") for t in (draw.HANDLERS, draw.BANK)]
    return out


HEAD = "table ../table.set\nfloor 0197\nsplit 001B\n"

if __name__ == "__main__":
    if ARG == "rests":
        print(len(RESTS), RESTS)
        for name in CASES:
            print(name, len(ENDS[name]), len(reached(name)))
    elif ARG == "handover":
        print(plain(handover(sys.argv[2])), end="")
    elif ARG == "claim":
        if not (HERE / "sound.facts").exists():
            sys.exit("first: python3 mkpiece.py facts > sound.facts (read off the ROM, so not in git)")
        print(claim(*sys.argv[2:] or ["t1.claim"]), end="")
    elif ARG == "parts":
        text = "\n".join(parts() + [draw.HANDLERS, draw.BANK]).split("contract ")
        print("# Made by nmi.py\n" + HEAD + "\n" + "".join(f"contract {k} {t.split(' ', 1)[1]}" for k, t in enumerate(text[1:])), end="")
    elif ARG in ("map", "title"):
        # To be put together with found maps, the table has to be in their words: one of them, whose table is taken.
        head = HEAD if len(sys.argv) < 3 else f"table {Path(sys.argv[2]).resolve()}\n"
        print(plain(head + "\n".join(([title_loop(), title_end(), title_frame()] if ARG == "title" else [start(), main(), handler(next(iter(CASES)), "text", True)]) + [handler(*r) for r in RESTS] + neighbours())), end="")
