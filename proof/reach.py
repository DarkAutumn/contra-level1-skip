"""Which code T1 can run, and with which indexes, if the facts of table.set hold: a walk with a set of values for each register and byte.

Untrusted, and no proof: NMIs are left out (the handler is walked as a program of its own), and a return address is taken to be there when it's needed. It keeps no
pairs of values. What it says about an index is an upper bound under these conditions, and a store that it can't bound is one that needs more than the table.

    python3 reach.py facts     the stores that may break a fact as far as this walk can tell
    python3 reach.py code      every place reached

`risky.py` makes the lists out of it.
"""

import heapq
import sys
import time
from collections import defaultdict
from functools import lru_cache, reduce
from pathlib import Path

from program import OPCODES, PRG, ROOT, STORES, Instruction, Symbols, offset, place, show, word

HERE = Path(__file__).resolve().parent
ALL = (1 << 256) - 1
S = Symbols()
N = S.names

# The tables behind the calls of run_routine_from_tbl_below: how many entries each has (docs/research/second-reading.md, 3.1).
ENTRIES = {"7:C24A": 7, "7:CE32": 11, "7:D4B0": 4, "2:B534": 3, "6:B43E": 10, "7:F3A9": 9, "3:BE06": 3, "3:BE7F": 8, "2:B2A6": 8, "2:B301": 5, "4:B8BB": 6, "4:B946": 3}
# How many routines each type of enemy has (the same, 3.3), and where level 1's own begin.
ROUTINES = {0: 3, 1: 4, 2: 11, 3: 3, 4: 10, 5: 11, 6: 9, 7: 9, 0x10: 6, 0x11: 7, 0x12: 5}
MAX_CONTEXTS = 16
SWITCHES = {"load_bank_number", "set_rom_bank_to_y", "load_previous_bank", "load_bank_1", "local_previous_1_bank"}
KEEPERS = {"init_APU_channels", "play_sound", "init_sound_code_vars", "init_pulse_and_noise_channels"}


def one(value):
    return 1 << value


def members(mask):
    out, value = [], 0
    while mask:
        low = (mask & -mask).bit_length() - 1
        out.append(low)
        mask &= mask - 1
    return out


def text(mask):
    if mask == ALL:
        return "*"
    runs = []
    for value in members(mask):
        if runs and runs[-1][1] == value - 1:
            runs[-1][1] = value
        else:
            runs.append([value, value])
    return ",".join(f"{a:02X}" if a == b else f"{a:02X}-{b:02X}" for a, b in runs)


def parse(words):
    if words == "*":
        return ALL
    flip, words = words.startswith("~"), words.lstrip("~")
    mask = 0
    for part in words.split(","):
        low, _, high = part.partition("-")
        for value in range(int(low, 16), int(high or low, 16) + 1):
            mask |= 1 << value
    return ALL ^ mask if flip else mask


def cells(word_):
    low, _, high = word_.partition("-")
    return range(int(low, 16), int(high or low, 16) + 1)


def related(parts):
    relation = defaultdict(int)
    for part in parts:
        first, second = part.split(":")
        for value in members(parse(first)):
            relation[value] |= parse(second)
    return relation


def read_table():
    """The facts and the pairs that always hold. A set or a relation stands there by its number or, in braces, itself. A pair with `unless` is left out: the walk doesn't ask whether its condition holds, and without
    it the walk only knows less."""
    sets, facts, relations, pairs = [ALL], {}, [], []
    for line in (HERE / "table.set").read_text().splitlines():
        words = line.split("#")[0].split()
        if not words:
            continue
        if words[0] == "set":
            sets.append(parse(words[2]))
        elif words[0] == "fact":
            where, number = words[1].split("=")
            allowed = parse(number[1:-1]) if number[0] == "{" else sets[int(number)]
            facts.update({cell: allowed for cell in cells(where)})
        elif words[0] == "relation":
            relations.append(related(words[2:]))
        elif words[0] == "pair" and len(words) == 4:
            relation = related(words[3][1:-1].split(";")) if words[3][0] == "{" else relations[int(words[3])]
            pairs.append((int(words[1], 16), int(words[2], 16), relation))
        elif words[0] not in ("span-map", "floor", "split") and not (words[0] == "pair" and words[4] == "unless"):
            raise ValueError(f"table.set: {line}")
    return facts, pairs


FACTS, PAIRS = read_table()
# Branches that are always taken: they test what the instruction before has just made (second-reading.md, section 0).
ALWAYS = {offset(7, pc) for pc in (0xC8E1, 0xD17F, 0xE1D7)}
SOURCE = {}


def intended(at):
    """The bank in which the source has the place below C000 that this instruction of bank 7 goes to."""
    if at not in SOURCE:
        name, line = S.line[at]
        lines = TEXT.setdefault(name, (ROOT / "nes-contra-us/src" / name).read_text().splitlines())
        SOURCE[at] = place(N[lines[line - 1].split(";")[0].split()[-1]])[0]
    return SOURCE[at]


TEXT = {}
STOPS = {0xC2B1: "demo", 0xE740: "door"}


def rotate(mask, by):
    by &= 255
    return (mask << by | mask >> (256 - by)) & ALL


def add(left, right, carry):
    out = 0
    if left == ALL or right == ALL:
        return ALL
    small, big = (left, right) if left.bit_count() < right.bit_count() else (right, left)
    for value in members(small):
        if carry & 1:
            out |= rotate(big, value)
        if carry & 2:
            out |= rotate(big, value + 1)
    return out


NOT = lru_cache(None)(lambda mask: sum(1 << (255 - v) for v in members(mask)))


@lru_cache(None)
def logic(name, left, right):
    if left.bit_count() * right.bit_count() > 1 << 14:
        if name == "AND":  # The bits that both can have.
            can = lambda mask: reduce(int.__or__, members(mask), 0)
            bits = can(left) & can(right)
            return sum(1 << v for v in range(256) if v & ~bits == 0)
        return ALL
    f = {"AND": lambda a, b: a & b, "ORA": lambda a, b: a | b, "EOR": lambda a, b: a ^ b}[name]
    out = 0
    for a in members(left):
        for b in members(right):
            out |= 1 << f(a, b)
    return out


@lru_cache(None)
def shift(name, mask, carry):
    """The result and the carry behind it."""
    out = carries = 0
    for value in members(mask):
        for bit in (0, 1):
            if name in ("ROL", "ROR") and not carry >> bit & 1:
                continue
            if name in ("ASL", "ROL"):
                out |= 1 << (value << 1 & 255 | (bit if name == "ROL" else 0))
                carries |= 1 << (value >> 7)
            else:
                out |= 1 << (value >> 1 | (bit << 7 if name == "ROR" else 0))
                carries |= 1 << (value & 1)
    return out, carries


@lru_cache(None)
def side_of(flag, want, k):
    """The values v for which v - k gives this flag."""
    test = {"carry": lambda v: v >= k, "zero": lambda v: v == k, "minus": lambda v: v - k & 255 >= 128}[flag]
    return sum(1 << v for v in range(256) if test(v) == want)


instruction = lru_cache(None)(Instruction)


class State:
    """Sets for A, X, Y, the carry (bit 0: may be 0, bit 1: may be 1), bank, known bytes, what was pushed here, and what the flags N and Z are about."""

    __slots__ = ("a", "bank", "c", "flags", "ram", "stack", "x", "y")

    def __init__(self, a, x, y, c, bank, ram, stack=(), flags=None):
        self.a, self.x, self.y, self.c, self.bank, self.ram, self.stack, self.flags = a, x, y, c, bank, ram, stack, flags

    def copy(self):
        return State(self.a, self.x, self.y, self.c, self.bank, dict(self.ram), self.stack, self.flags)

    def key(self):
        return self.a, self.x, self.y, self.c, self.bank, tuple(sorted(self.ram.items())), self.stack, self.flags

    def cell(self, at):
        return self.ram.get(at, FACTS.get(at, ALL))

    def join(self, other):
        if self.stack != other.stack and len(self.stack) != len(other.stack):
            raise ValueError("stacks of different height meet")
        ram = {at: value | other.ram[at] for at, value in self.ram.items() if at in other.ram}
        ram = {at: value for at, value in ram.items() if value != FACTS.get(at, ALL)}
        stack = tuple(a | b for a, b in zip(self.stack, other.stack))
        return State(self.a | other.a, self.x | other.x, self.y | other.y, self.c | other.c, self.bank | other.bank, ram, stack,
                     self.flags if self.flags == other.flags else None)


class Work:
    """What is left to do, each once: the youngest context first, and in it the lowest place."""

    def __init__(self):
        self.heap, self.there = [], set()

    def add(self, item):
        if item not in self.there:
            self.there.add(item)
            heapq.heappush(self.heap, (-item[0], *item[1:]))

    def update(self, items):
        for item in items:
            self.add(item)

    def pop(self):
        context, *rest = heapq.heappop(self.heap)
        self.there.remove((-context, *rest))
        return -context, *rest

    def __bool__(self):
        return bool(self.heap)


class Lost(Exception):
    """The walk doesn't go on here."""


class Walk:
    def __init__(self):
        self.names = {}  # context -> what it was made for
        self.states = {}  # (context, place) -> State before the instruction
        self.contexts = {}  # entry key -> number; per function
        self.entries = defaultdict(list)
        self.exits = {}  # context -> State at its RTS
        self.writes = defaultdict(set)  # context -> cells written, or None in it for "any"
        self.callers = defaultdict(set)  # context -> (context, place) to go on
        self.work = Work()
        self.index = defaultdict(int)  # (place) -> indexes of an indexed instruction
        self.value = defaultdict(int)  # (place, cell) -> what is stored in a byte with a fact
        self.precious = defaultdict(set)  # (place) -> open bytes that it can hit and shouldn't: the stack, and the banks to go back to
        self.jumps = defaultdict(set)
        self.dispatch = defaultdict(int)
        self.banks = defaultdict(int)
        self.odd = set()

    # Functions

    def context(self, at, state):
        """The context of a call, by its entry: apart for each A, X, Y and bank, until there are too many."""
        entry = State(state.a, state.x, state.y, state.c, state.bank, dict(state.ram))
        # What switches the bank, or gives X and Y back, needs them, however many call it.
        helper = []
        if at in S.labels and S.routine(at) in SWITCHES | KEEPERS:
            helper = [(1 << 30, (at, state.bank, ALL, state.x if S.routine(at) in KEEPERS else ALL, state.y))]
        for most, key in helper + [
            (MAX_CONTEXTS, (at, state.bank, state.a, state.x, state.y)),
            (4 * MAX_CONTEXTS, (at, state.bank, ALL, state.x, state.y)),
            (6 * MAX_CONTEXTS, (at, state.bank, ALL, state.x, ALL)),
            (1 << 30, (at, state.bank, ALL, ALL, ALL)),
        ]:
            if key in self.contexts:
                break
            if len(self.entries[at]) < most:
                self.contexts[key] = len(self.contexts)
                self.entries[at].append(key)
                break
        number = self.contexts[key]
        self.names[number] = f"{show(at)} {S.routine(at)} bank {text(key[1])} A {text(key[2])} X {text(key[3])} Y {text(key[4])}"
        _, _, entry.a, entry.x, entry.y = key
        self.flow(number, at, entry)
        return number

    def flow(self, context, at, state, tag=0):
        """A state comes to a place. Right behind a call the tag keeps those apart that differ in Z or carry."""
        old = self.states.get((context, at, tag))
        if old is not None:
            state = old.join(state)
            if state.key() == old.key():
                return
        self.states[context, at, tag] = state
        self.work.add((context, at, tag))

    def wrote(self, context, written):
        """A context writes these; so do all that call it."""
        todo = [(context, written)]
        while todo:
            context, written = todo.pop()
            new = written - self.writes[context]
            if new:
                self.writes[context] |= new
                todo += [(caller, new) for caller, *_ in self.callers[context]]
                self.work.update(self.callers[context])

    def run(self, starts):
        for at, state in starts:
            self.context(at, state)
        while self.work and time.time() < self.limit:
            context, at, tag = self.work.pop()
            try:
                self.step(context, at, self.states[context, at, tag].copy(), tag)
            except Lost:
                pass

    # Instructions

    def operand(self, i, s):
        """The addresses that an instruction may mean, as a list, or None if it can be any. A mode with an index notes it."""
        mode, arg = i.mode, i.arg
        if mode in ("zp", "abs"):
            return [arg]
        index = s.x if mode in ("zpx", "absx", "indx") else s.y
        if mode in ("zpx", "zpy", "absx", "absy", "indy", "indx"):
            self.index[i.at] |= index
        if mode in ("zpx", "zpy"):
            return [(arg + v) & 0xFF for v in members(index)]
        if mode in ("absx", "absy"):
            return [(arg + v) & 0xFFFF for v in members(index)]
        if mode == "indy":
            low, high = s.cell(arg), s.cell(arg + 1 & 0xFF)
            if low.bit_count() * high.bit_count() * index.bit_count() > 4096:
                return None
            return [((h << 8 | l) + v) & 0xFFFF for h in members(high) for l in members(low) for v in members(index)]
        return None

    def load(self, i, s):
        if i.mode == "imm":
            return one(i.arg)
        addresses = self.operand(i, s)
        if addresses is None:
            return ALL
        out = 0
        for at in addresses:
            if at < 0x2000:
                out |= s.cell(at & 0x7FF)
            elif at < 0x8000:
                return ALL
            elif at >= 0xC000:
                out |= one(PRG[offset(7, at)])
            else:
                for bank in members(s.bank):
                    out |= one(PRG[offset(bank, at)])
            if out == ALL:
                break
        return out

    def store(self, context, i, s, value):
        addresses = self.operand(i, s)
        if addresses is None:
            self.odd.add((i.at, "a store through a pointer that isn't known"))
            return
        if any(at >= 0x8000 for at in addresses):
            self.banks[i.at] |= value
            if value >= 1 << 8:
                self.odd.add((i.at, f"a bank that isn't known: Y={text(s.y)}, context {self.names[context]}"))
                raise Lost
            s.bank = value
            return
        ram = sorted({at & 0x7FF for at in addresses if at < 0x2000})
        for at in ram:
            if at in FACTS:
                self.value[i.at, at] |= value
            elif 0x197 <= at < 0x200 or at in (0x7EC, 0x7ED):
                self.precious[i.at].add(at)
        if len(ram) == 1:
            # Behind it the table holds: that's what the walk takes for granted.
            fact = FACTS.get(ram[0], ALL)
            s.ram[ram[0]] = value & fact or fact
        else:
            for at in ram:
                if at not in self.precious[i.at]:  # It's in the list of risky places; the walk goes on as if it were proved.
                    s.ram.pop(at, None)
        self.wrote(context, set(ram) - self.precious[i.at] if len(ram) > 1 else set(ram))

    def branch(self, i, s, taken):
        """The state on one side, or None if it can't be."""
        s = s.copy()
        if i.name in ("BCC", "BCS"):
            want = 1 if (i.name == "BCS") == taken else 0
            if not s.c >> want & 1:
                return None
            s.c = 1 << want
            if s.flags and s.flags[0] == "cmp":
                _, reg, k = s.flags
                return self.keep(s, reg, side_of("carry", bool(want), k))
            return s
        if i.name in ("BVC", "BVS"):
            return s
        if i.name in ("BEQ", "BNE"):
            zero = (i.name == "BEQ") == taken
            keep = "zero", zero
        else:
            minus = (i.name == "BMI") == taken
            keep = "minus", minus
        if s.flags is None:
            return s
        kind, reg, k = s.flags
        s = self.keep(s, reg, side_of(*keep, k))
        if s and kind == "cmp" and i.name in ("BEQ", "BNE") and zero:
            s.c = 2
        return s

    def keep(self, s, regs, mask):
        """Only the states in which these registers or bytes, all with the same value, are in the mask."""
        for reg in regs:
            if isinstance(reg, str):
                value = getattr(s, reg) & mask
                if not value:
                    return None
                setattr(s, reg, value)
            else:
                value = s.cell(reg) & mask
                if not value:
                    return None
                s.ram[reg] = value
        return s

    def step(self, context, at, s, tag):
        if PRG[at] not in OPCODES or at not in S.code:
            self.odd.add((at, "no instruction"))
            return
        i = instruction(at)
        name, after = i.name, at + i.size
        pc = i.pc
        if pc in STOPS:
            return
        if pc == 0xC3D6:  # Two players: the stop. One goes on.
            s.ram[0x22] = one(0)

        def target(address):
            if address >= 0xC000:
                return [offset(7, address)]
            if i.bank < 7:
                return [offset(i.bank, address)]
            bank = intended(at)  # As the program was written, if it can be.
            if not s.bank >> bank & 1:
                self.odd.add((at, f"goes to bank {bank} with {text(s.bank)}"))
            elif s.bank != one(bank):
                self.odd.add((at, f"needs bank {bank}, may have {text(s.bank)}"))
            s.bank = one(bank)
            return [offset(bank, address)]

        reg = {"A": "a", "X": "x", "Y": "y"}

        def sets(register, value, also=()):
            setattr(s, register, value)
            self.wrote(context, {register})
            s.flags = ("is", (register, *also), 0)

        if name in ("LDA", "LDX", "LDY"):
            value = self.load(i, s)
            also = (i.arg,) if i.mode in ("zp", "abs") and i.arg < 0x800 else ()
            sets(reg[name[2]], value, also)
        elif name in ("STA", "STX", "STY"):
            self.store(context, i, s, getattr(s, reg[name[2]]))
            if s.flags and i.mode in ("zp", "abs") and i.arg in s.flags[1]:
                s.flags = None
            elif s.flags and i.mode not in ("zp", "abs") and any(not isinstance(r, str) for r in s.flags[1]):
                s.flags = None
        elif name in ("TAX", "TAY", "TXA", "TYA"):
            sets(name[2].lower(), getattr(s, name[1].lower()), (name[1].lower(),))
        elif name in ("INX", "INY", "DEX", "DEY"):
            sets(name[2].lower(), rotate(getattr(s, name[2].lower()), 1 if name[0] == "I" else 255))
        elif name in ("INC", "DEC"):
            addresses = self.operand(i, s)
            value = 0
            for a in addresses:
                value |= s.cell(a & 0x7FF)
            value = rotate(value, 1 if name == "INC" else 255)
            self.store(context, i, s, value)
            s.flags = ("is", (i.arg,), 0) if len(addresses) == 1 else None
        elif name in ("ASL", "LSR", "ROL", "ROR"):
            if i.mode == "acc":
                value, s.c = shift(name, s.a, s.c)
                sets("a", value)
            else:
                value = 0
                for a in self.operand(i, s):
                    value |= s.cell(a & 0x7FF)
                value, s.c = shift(name, value, s.c)
                self.store(context, i, s, value)
                s.flags = None
        elif name in ("AND", "ORA", "EOR"):
            sets("a", logic(name, s.a, self.load(i, s)))
        elif name in ("ADC", "SBC"):
            right = self.load(i, s)
            left = s.a
            if name == "SBC":
                right = NOT(right)
            carries = 0
            if left.bit_count() * right.bit_count() < 1 << 14:
                for a in members(left):
                    for b in (right,):
                        top = b.bit_length() - 1
                        low = (b & -b).bit_length() - 1
                        for bit in (0, 1):
                            if s.c >> bit & 1:
                                carries |= 1 << (a + top + bit > 255) | 1 << (a + low + bit > 255)
            else:
                carries = 3
            sets("a", add(left, right, s.c))
            s.c = carries
        elif name in ("CMP", "CPX", "CPY"):
            register = {"CMP": "a", "CPX": "x", "CPY": "y"}[name]
            right, left = self.load(i, s), getattr(s, register)
            also = tuple(r for r in s.flags[1] if s.flags[0] == "is" and s.flags[2] == 0) if s.flags and register in s.flags[1] else (register,)
            carries = 0
            low, high = (right & -right).bit_length() - 1, right.bit_length() - 1
            carries |= 2 if left.bit_length() - 1 >= low else 0
            carries |= 1 if (left & -left).bit_length() - 1 < high else 0
            s.c = carries
            s.flags = ("cmp", also, low) if low == high else None
        elif name == "BIT":
            self.load(i, s)
            s.flags = None
        elif name in ("CLC", "SEC"):
            s.c = 1 if name == "CLC" else 2
            if s.flags and s.flags[0] == "cmp":
                s.flags = None
        elif name == "PHA":
            s.stack += (s.a,)
        elif name == "PHP":
            s.stack += (ALL,)
        elif name in ("PLA", "PLP"):
            if not s.stack:
                self.odd.add((at, "pulls what it didn't push"))
                return
            value, s.stack = s.stack[-1], s.stack[:-1]
            if name == "PLA":
                sets("a", value)
            else:
                s.flags, s.c = None, 3
        elif name in ("CLD", "SEI", "NOP", "TXS"):
            pass
        elif name[0] == "B":
            for taken in (True,) if at in ALWAYS else (True, False):
                side = self.branch(i, s, taken)
                if side:
                    for to in target(i.arg) if taken else [after]:
                        self.flow(context, to, side)
            return
        elif name == "JMP" and i.mode == "abs":
            for to in target(i.arg):
                self.flow(context, to, s)
            return
        elif name == "JMP":
            self.indirect(context, i, s)
            return
        elif name == "JSR":
            self.call(context, i, s, target(i.arg), tag)
            return
        elif name in ("RTS", "RTI"):
            if s.stack:
                self.odd.add((at, f"returns with something pushed, in {self.names[context].split(' bank')[0]}"))
                return
            zero = 0
            if s.flags and s.flags[0] == "is":
                value = getattr(s, s.flags[1][0]) if isinstance(s.flags[1][0], str) else s.cell(s.flags[1][0])
                zero = 1 if value == 1 else 2 if not value & 1 else 0
            kind = 1 + zero * 3 + s.c - 1
            old = self.exits.setdefault(context, {}).get(kind)
            new = s if old is None else old.join(s)
            if old is None or new.key() != old.key():
                self.exits[context][kind] = new
                self.work.update(self.callers[context])
            return
        else:
            raise ValueError(f"{show(at)} {i}")
        self.flow(context, after, s)

    def indirect(self, context, i, s):
        """jmp (zp). The four of them other than run_routine_from_tbl_below, which is part of `call`."""
        here = show(i.at)
        if here == "7:E678":  # An enemy's routine: by the pairs of the table.
            relation = next(r for a, b, r in PAIRS if a == 0x528)
            for kind in members(FACTS[0x528]):
                table = word(offset(7, 0xE6A8 + 2 * kind)) if kind < 0x10 else word(offset(7, 0xE6C8 + 2 * (kind - 0x10)))
                for number in members(relation[kind] & ~1):
                    if number > ROUTINES[kind]:
                        self.jumps[i.at].add((f"type {kind:02X} routine {number:02X}", None))
                        continue
                    to = word(offset(0 if table < 0xC000 else 7, table + 2 * number))
                    self.jumps[i.at].add((f"type {kind:02X} routine {number:02X}", to))
                    self.flow(context, offset(7 if to >= 0xC000 else 0, to), s)
        elif here in ("1:8285", "1:849F"):
            base, count = (0x86CD, 4) if here == "1:8285" else (0x86BF, 6)
            for number in range(count):
                to = word(offset(1, base + 2 * number))
                self.jumps[i.at].add((f"entry {number}", to))
                self.flow(context, offset(1, to), s)
        elif here == "6:B989":
            for kind in members(FACTS[0x388] & ~1):
                table = word(offset(6, 0xB98C + 2 * kind))
                for number in members(FACTS[0x438]):
                    to = word(offset(6, table + 2 * number))
                    self.jumps[i.at].add((f"bullet {kind} routine {number}", to))
                    self.flow(context, offset(6 if to < 0xC000 else 7, to), s)
        else:
            self.odd.add((i.at, "a jump that isn't known"))

    def call(self, context, i, s, targets, tag):
        after = i.at + 3
        if i.arg == N_TABLE:  # Its return address is pulled: what is called takes the place of the rest.
            here = show(i.at)
            self.dispatch[i.at] |= s.a
            s.ram.update({0: ALL, 1: ALL, 2: ALL, 3: ALL})
            self.wrote(context, {0, 1, 2, 3})
            for number in members(s.a):
                if number >= ENTRIES[here]:
                    self.odd.add((i.at, f"index {number:02X} leaves the table"))
                    continue
                to = word(i.at + 3 + 2 * number)
                self.jumps[i.at].add((f"entry {number}", to))
                side = s.copy()
                side.a, side.c, side.flags = one(to >> 8), 3, None
                # The index was read from a byte that everybody looks at again.
                source = {"7:C24A": 0x18, "7:CE32": 0x2C, "2:B534": 0x79}.get(here)
                if source:
                    side.ram[source] = one(number)
                    for first, second, relation in PAIRS:
                        if first == source and relation[number]:
                            side.ram[second] = side.cell(second) & relation[number] or relation[number]
                self.flow(context, offset(7 if to >= 0xC000 else i.bank, to), side)
            return
        for to in targets:
            called = self.context(to, s)
            caller = (context, i.at, tag)
            if caller not in self.callers[called]:
                self.callers[called].add(caller)
                self.wrote(context, self.writes[called])
            written = self.writes[called]
            for kind, out in self.exits.get(called, {}).items():
                back = out.copy()
                back.stack = s.stack
                for register in "axy":
                    if register not in written:
                        setattr(back, register, getattr(s, register))
                back.ram = {at: value for at, value in s.ram.items() if at not in written} | {at: value for at, value in out.ram.items() if at in written}
                if back.flags:
                    registers = tuple(r for r in back.flags[1] if isinstance(r, str))
                    back.flags = (back.flags[0], registers, back.flags[2]) if registers else None
                self.flow(context, after, back, kind)


N_TABLE = place(N["run_routine_from_tbl_below"])[1]


def walk(without=(), seconds=1800):
    """The whole walk, if need be without the facts of some bytes."""
    kept = dict(FACTS), list(PAIRS)
    for cell in without:
        FACTS.pop(cell, None)
    PAIRS[:] = [pair for pair in PAIRS if pair[0] not in without and pair[1] not in without]
    w = Walk()
    w.limit = time.time() + seconds
    w.run([
        (offset(7, 0xC001), State(ALL, ALL, ALL, 3, 0xFF, {})),
        (offset(7, 0xC060), State(ALL, ALL, ALL, 3, 0x7F, {})),
    ])
    w.complete = not w.work
    FACTS.update(kept[0])
    PAIRS[:] = kept[1]
    return w


def unfit(w):
    """The stores that may break a fact or hit what they shouldn't: place -> what."""
    out = defaultdict(set)
    for (at, cell), value in w.value.items():
        if value & ~FACTS[cell]:
            out[at].add(cell)
    for at, hit in w.precious.items():
        if hit:
            out[at] |= hit
    return out


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "code"
    start = time.time()
    w = walk()
    reached = {at for _, at, _ in w.states}
    print(f"# {len(reached)} instructions, {len(w.contexts)} contexts, {time.time() - start:.0f} s, complete: {w.complete}", file=sys.stderr)
    for at, why in sorted(w.odd):
        print("odd", show(at), S.routine(at), why, file=sys.stderr)
    if what == "code":
        for at in sorted(reached):
            print(show(at), S.routine(at))
    if what == "facts":
        groups = defaultdict(list)
        for (at, cell), value in sorted(w.value.items()):
            if value & ~FACTS[cell]:
                groups[at, value, FACTS[cell]].append(cell)
        for (at, value, fact), found in sorted(groups.items()):
            print(show(at), Instruction(at), S.routine(at), f"{found[0]:04X}" + (f"-{found[-1]:04X}" if len(found) > 1 else ""), text(value), "of", text(fact), sep="\t")
