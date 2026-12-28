"""Writes the pieces of the draw list, and the contracts that others take from them. No bytes of the ROM stand here, only lengths and the bytes by which the drain walks.

    python3 draw.py drain|write|scroll > draw-NAME.piece      a piece whose contracts are to be found
    python3 draw.py contracts > draw.contracts                the same contracts as neighbours assume them, with what they give back
    python3 draw.py promise NAME                              those of one piece: `spancheck --join` tells whether what was found keeps them

What a list looks like is in draw.md. `lists()` has all of them.
"""

import re
import sys
from collections import defaultdict

# Every tick of the sound engine leaves this (`mkpiece.py words`), and the lag handler asks for it.
ENGINE = "0120=05"
CALM = f"i=0 001B=01 {ENGINE}"

# ---------------------------------------------------------------- what stands in the list

# During play (23=FF) the list has blocks: step, bytes in a group, groups, then for each group two bytes of address and its bytes. Here a block is (step, bytes, groups).
COLUMN = (2, 0x1C, 1)
ATTRIBUTES = (1, 1, 7)
OTHER_TILES = (1, 0x20, 1)
TILES = (1, 4, 4)
# A supertile, alone or behind new attributes for one, two or four quarters.
SUPERTILES = [(TILES,)] + [((1, bytes_, groups), TILES) for bytes_, groups in ((1, 1), (2, 1), (1, 2), (2, 2))]
FULL = 0x40

# On text screens (23=00): 1, two bytes of address, characters, FF. The number is that of the characters, for each string in its order.
STRINGS = {0x01: [8], 0x04: [16], 0x06: [32], 0x07: [7], 0x09: [10], 0x0A: [10], 0x0C: [7], 0x0D: [9], 0x0E: [8, 3], 0x0F: [9], 0x11: [7]}
SCREENS = {"palette": [6], "title": [4], "back to the title": [6, 4], "one player": [1], "stage": [0xC, 0x11, 7], "stage, no life": [0xC, 0x11, 7, 0xF], "scores": [9, 0xA], "game over": [6, 0xD, 0xE], "last game over": [6, 0xD]}


def length(block):
    return 3 + block[2] * (2 + block[1])


def size(blocks):
    return sum(map(length, blocks))


def headers(blocks, at=0):
    """The bytes by which the drain walks, as {place in the list: set}."""
    out = {}
    for block in blocks:
        out[at], out[at + 1], out[at + 2] = (f"{x:02X}" for x in block)
        at += length(block)
    return out


def letters(string, at=0):
    out = {}
    for n in STRINGS[string]:
        out[at] = "01"
        out.update({at + 3 + i: "00-FE" for i in range(n)})
        out[at + 3 + n] = "FF"
        at += n + 4
    return out


def string_size(string):
    return sum(n + 4 for n in STRINGS[string])


def play_lists():
    """All lists of play, as lists of blocks: a column or attributes from the scroll, then supertiles while there's room. Or the other tiles, alone. Or a column with its attributes, while the level is built."""
    out = {(OTHER_TILES,), (COLUMN, ATTRIBUTES)}

    def grow(blocks):
        out.add(blocks)
        if size(blocks) < FULL:
            for s in SUPERTILES:
                grow(blocks + s)

    for first in ((), (COLUMN,), (ATTRIBUTES,)):
        grow(first)
    return sorted(out, key=lambda b: (size(b), b))


def screen(strings):
    out, at = {}, 0
    for s in strings:
        out.update(letters(s, at))
        at += string_size(s)
    return at, out


def text_lists():
    return [screen(strings) for strings in SCREENS.values()]


def layers():
    """The lists of play in as few groups as it takes for each length to stand only once in a group."""
    by = defaultdict(list)
    for blocks in play_lists():
        by[size(blocks)].append(blocks)
    return [[(n, headers(by[n][k])) for n in sorted(by) if len(by[n]) > k] for k in range(max(map(len, by.values())))]


# ---------------------------------------------------------------- the same in the words of a map


def numbers(values):
    return ",".join(f"{v:02X}" for v in sorted(values))


def cells(places, at=0):
    runs = []
    for c, s in sorted(places.items()):
        if runs and runs[-1][1:] == [c - 1, s]:
            runs[-1][1] = c
        else:
            runs.append([c, c, s])
    return " ".join(f"{0x700 + at + a:04X}" + (f"-{0x700 + at + b:04X}" if b > a else "") + (f"={s}" if len(s) == 2 else f":{{{s}}}") for a, b, s in runs)


def one_of(lists, closed=True):
    """Any one of these lists of different lengths, told apart by 0021. Closed: the 0 at the end is written, and 0021 counts it."""
    lists = [(n + closed, {**places, n: "00"} if closed and n >= 0 else places) for n, places in lists]
    if len(lists) == 1:
        return f"0021={lists[0][0]:02X} {cells(lists[0][1])}"
    assert len({n for n, _ in lists}) == len(lists)
    words = [f"0021:{{{numbers(n for n, _ in lists)}}}"]
    for c in sorted({c for _, places in lists for c in places}):
        groups = defaultdict(list)
        for n, places in lists:
            groups[places.get(c, "*")].append(n)
        words.append(f"0021~{0x700 + c:04X}:{{" + ";".join(f"{numbers(n)}:{s}" for s, n in sorted(groups.items())) + "}")
    return " ".join(words)


# ---------------------------------------------------------------- the contracts


class Contract:
    def __init__(self, name, row, exits=(), writes="", puts="", at="A0-F4", kind="routine"):
        self.name, self.row, self.exits, self.writes, self.puts, self.at, self.kind = name, row, exits, writes, puts, at, kind

    def text(self, number, assumed):
        lines = [f"contract {number} {self.kind} {self.name}" + (" assumed" if assumed else "")]
        if assumed:
            lines += [f"writes {self.writes}"] * bool(self.writes) + [f"puts {self.puts}"] * bool(self.puts) + [f"exit {e}" for e in self.exits]
        else:
            # The search says of a byte only what someone asks for. Named here, it is asked for.
            said = sorted({w for e in self.exits for w in re.findall(r"(07[0-9A-F]{2}(?:-07[0-9A-F]{2})?)[=:]", e)})
            named = " ".join(f"{w}:{{00-FF}}" for w in said if not re.search(rf"(^|[ ~]){w}", self.row))
            return "\n".join(lines + [f"at {self.at}", f"row {self.row} {named}".rstrip()]) + "\n"
        return "\n".join(lines + [f"row {self.row}"]) + "\n"


SOUND = "001B 00E0-00EF 0100-0185"
BANKS = "07EC={00-07} 07ED={00-07}"


def entry_lengths():
    return sorted({size(b) for b in play_lists() if size(b) < FULL and b != (OTHER_TILES,)})


def drains():
    at = "B7-F6"
    start = "CBC9 n=0 q=0 v=0 t=18500 001B=00"
    out = "CC28 b<b v=0 q=0 t=16900 u=1600 001B=00 0021=00 0700=00 "
    found = [Contract(f"drain_play{k}", f"{start} 0023=FF {one_of(lists)}", [out], "0000-0002 0021 0700", at=at) for k, lists in enumerate(layers())]
    # While the level is built: nothing, or a column with its attributes.
    built = (COLUMN, ATTRIBUTES)
    found.append(Contract("drain_built", f"{start} 0023=FF {one_of([(0, {}), (size(built), headers(built))])}", [out], "0000-0002 0021 0700", at=at))
    # The first list behind RESET has not even its last 0 counted.
    found.append(Contract("drain_text", f"{start} 0023=00 {one_of([(-1, {0: '00'}), (0, {})] + text_lists())}", [out], "0008 0021 0700", at=at))
    found.append(Contract("drain_none", f"{start} 0700=00", [out], "0002 0008 0021 0700", at=at))
    return found


def supertiles():
    out = []
    entry = f"C193 b=0 {CALM}"
    back = f"C145 b=0 {CALM}"
    rows = "0012~0013:{00-BF:20-27;C0-FF:20-22,24-26}"
    # The bridge always stands at height 80 and asks for 74. It clears the floor by `12` and `13`, and for some other heights that would reach 0700.
    for name, height, rows in (("bridge", " Y=74", "0012~0013:{80-9F,C0-DF:21,25;00-7F,A0-BF,E0-FF:*} 0012:{80-9F,C0-DF} 0013:{21,25}"), ("supertile", "", rows)):
        for n in entry_lengths():
            exits = [f"{back} P=04/05 0021={n + size(s):02X} {cells(headers(s, n))} {rows}" for s in SUPERTILES]
            out.append(Contract(f"{name}_at_{n:02X}", f"{entry} 0021={n:02X}{height}", exits, f"0000-0003 0008-0017 0021 00F3 00F7 {SOUND} {0x700 + n:04X}-{0x700 + n + 0x25:04X}", BANKS))
    out.append(Contract("supertile_full", f"{entry} 0021:{{{FULL:02X}-65}}", [f"{back} P=05/05 X<X"], f"0011 00F3 00F7 {SOUND}", BANKS))
    return out


def texts():
    used = f"0000-0004 00F3 {SOUND}"
    out = []

    def add(name, entry, at, exits, more=""):
        most = max(n for _, n, _ in exits)
        out.append(Contract(f"{name}_at_{at:02X}", f"{entry} {CALM} 0021={at:02X}{more}", [f"{e} b=6 {CALM} 0021={n:02X} {cells(places)}" for e, n, places in exits],
                            f"{used} 0021 {0x700 + at:04X}-{0x700 + most - 1:04X}", BANKS))

    for a, at in ((0x01, 0), (0x81, 0), (0x04, 0), (0x04, 0x24), (0x06, 0), (0x0D, 0x24), (0x0E, 0x31)):
        add(f"text_{a:02X}", "C217", at, [("CBC5", at + string_size(a & 0x7F), letters(a & 0x7F, at))], f" A={a:02X}")
    stage = {**letters(0xC, 0), **letters(0x11, 0x0B)}
    add("draw_stage_and_level_name", "CAAD", 0, [("CBC5", 0x16, stage)])
    lives = letters(7, 0x16)
    add("draw_player_num_lives", "CA61", 0x16, [("CAA5", 0x21, lives), ("CBC5", 0x2E, {**lives, **letters(0xF, 0x21)})], " 001E=00")
    add("draw_the_scores", "CAC1", 0, [("CB2E", 0x1C, screen([9, 0xA])[1])], " 0022=00")
    return out


def digits():
    """The digits of a score, `7:CAF8`, for `draw_the_scores` alone. Stated so that the bytes have names, else the search says nothing of them to its caller."""
    digit = "{00,30-39}"
    return [Contract(f"draw_score_at_{at:02X}", f"CAF8 b=6 {CALM} 0021={at:02X} X={at:02X} {0x6F8 + at:04X}-{0x6FE + at:04X}:{digit}",
                     [f"CB2E b=6 {CALM} 0021={at:02X} {0x6F8 + at:04X}-{0x6FE + at:04X}:{digit}"], f"{SOUND} 0000-0004 {0x6F8 + at:04X}-{0x6FE + at:04X}", BANKS) for at in (0x0E, 0x1C)]


def other_tiles():
    exits = [f"CCB7 b=2 {CALM} 0021=00"] + [f"{e} b=2 {CALM} 0021=25 {cells(headers([OTHER_TILES]))}" for e in ("C89B", "CD2B")]
    used = f"{SOUND} 006C-0071"
    return [Contract("other_tiles_at_00", f"C1F9 {CALM} 0021=00", exits, f"{used} 0021 0700-0724", BANKS),
            Contract("other_tiles_behind", f"C1F9 {CALM} 0021:{{18-65}}", [f"CCB7 b=2 {CALM}"], used, BANKS)]


COLUMNS = "0063:{20,24} 0060:{00-1F} 0062:{00-1F} 0060~0062:{" + ";".join(f"{n:02X}:{n:02X}" for n in range(32)) + "}"
# The next column to draw is 16 ahead of the pixel at the picture's left edge. So behind the last screen none is asked for that isn't there.
AHEAD = "0065~0060:{" + ";".join(f"{8 * n:02X}-{8 * n + 7:02X}:{(n + 16) & 0x1F:02X}" for n in range(32)) + "}"
# A screen, and where a record of its enemies begins, as in ../rest.set.
ENEMIES = "0064~0082:{00:00,03,06,09,0C,0F,12;01-03,06,0A:00,03;04:00,03,06,09,0C;05:00,03,06,09;07,08:00,03,06;09:00,04,07;0B:00,03,06,09,0C,0F;0C:00}"
AUTO = "0075~0065:{00:*;" + ";".join(f"{n:02X}:{0x100 - n:02X}" for n in range(1, 0x61)) + "}"
# Of 48 columns, `61` says how many are still to be drawn.
LEFT = "0061~0060:{" + ";".join(f"{n:02X}:{(0x30 - n) & 0x1F:02X}" for n in range(0x31)) + ";31-FF:*}"
LEVEL = "0042=01 0043=80"
SIDE = "0061~0063:{00-10:24;11-30:20;31-FF:*}"
LOST = "0065:{00-5F} 0029~0065:{" + ";".join(f"{n:02X}:00-{0x60 - n + more:02X}" for more in (0,) for n in range(0x61)) + ";61-FF:*}"
LOST_MORE = "0065:{00-60} 0029~0065:{" + ";".join(f"{n:02X}:00-{0x61 - n:02X}" for n in range(1, 0x61)) + ";00,61-FF:*}"
SCROLL = {
    # name: what holds at the entry, and the ways it may be at the end beside the list
    "on": ("0058=0B 0064:{00-0A} 0075=00", ["0058=0B 0064:{00-0A} 0075=00", "0058=0B 0064=0B 0065=00 0075=00 0082=00"]),
    "wall": ("0058=0B 0064=0B 0065~0068:{00-9F:00,01;A0:00;A1-FF:*} 0065:{00-A0} 0075=00", ["0058=0B 0064=0B 0065:{00-A0} 0075=00"]),
    "auto": (f"0058=FF 0064=0B 0065:{{A0-FF}} 0075:{{01-60}} {AUTO}", [f"0058=FF 0064=0B 0065:{{A1-FF}} 0075:{{01-5F}} {AUTO}", "0058=FF 0064=0C 0065=00 0075=00 0082=00"]),
    "end": ("0058=FF 0060=10 0062=10 0064=0C 0065=00 0068=00 0075=00 0082=00", ["0058=FF 0064=0C 0065=00 0068=00 0075=00"]),
    "lost": (f"0058=FF 0064=0C 0075=00 0029:{{01-60}} {LOST}", [f"0058=FF 0064=0C 0075=00 {LOST_MORE}"]),
}


def scrolls():
    out = []
    screen_bytes = "0000-0002 0010-0015 0600-06FF"
    for name, (entry, ends) in SCROLL.items():
        # Only the timer at 75 sets 68 here.
        stays = "" if name == "auto" else " 0068<0068"
        exits = [f"DCC9 {CALM} {end}{stays} {ENEMIES} {COLUMNS} {AHEAD} 0021={size(b):02X} {cells(headers(b))}".rstrip() for end in ends for b in ((), (COLUMN,), (ATTRIBUTES,))]
        out.append(Contract(f"handle_scroll_{name}", f"C1E9 {CALM} 0021=00 0018=05 {LEVEL} {entry} {ENEMIES} {COLUMNS} {AHEAD}", exits,
                            f"{SOUND} 0000-0004 0006-0008 0010-0015 0017 0021 0036 0048-0057 0060 0062-0065 0067 {"" if stays else "0068 "}0069 0071 0074-0075 0082 0084 00FD 00FF 0600-0720 07C0-07DF", BANKS))
    built = f"0021=39 {cells(headers((COLUMN, ATTRIBUTES)))}"
    out.append(Contract("init_lvl_nametable_animation", f"C1F1 {CALM} 0021=00 0018=05 002C=03 {LEVEL} 0064=00 0061:{{01-30}} {LEFT} {SIDE} {COLUMNS}",
                        [f"DC19 {CALM} {built} {COLUMNS} P=06/06 0060=10 0061=00 0062=10 0063=24", f"DC19 {CALM} {built} {COLUMNS} A=FF P=04/06 0061:{{01-2F}} {LEFT} {SIDE}"],
                        f"{SOUND} 0008 {screen_bytes} 0021 0060-0063 0067 0069 0700-0738", BANKS))
    out.append(Contract("init_ppu_write_screen_supertiles", f"DB9D b=2 {CALM} {LEVEL} 0058=0B 0075=00",
                        [f"C145 b=2 {CALM} 0060=00 0061=30 0062=00 0063=20 0064=00 0065=00 0069=00"], f"{SOUND} 0000-0002 0060-0067 0069 0600-06FF", BANKS))
    return out


# ---------------------------------------------------------------- neighbours

HANDLERS = f"""contract %d handler lag assumed
writes {SOUND}
puts 07ED={{01}}
exit b<b v=0 q=0 i=0 001B=01 {ENGINE}
row C060 i=0 q=0 t=19456 001B=01 {ENGINE}

contract %d handler lag_quiet assumed
exit b<b v=0 q=0 i=0 001B=81
row C060 i=0 q=0 t=19456 001B=81
"""
BANK = f"contract %d routine load_bank_number assumed\nwrites {SOUND}\nputs {BANKS}\n" + "".join(f"exit C145 b={k} A={k:02X} Y={k:02X} {CALM} 07EC<b X<X Y<Y\n" for k in range(8)) + f"row C139 {CALM} Y:{{00-07}}\n"

# The alternate palettes and tile limits, part of `flow`.
PALETTES = f"contract %d routine load_alternate_graphics assumed\nwrites {SOUND} 0000 0002-0004 0006-0007 0036 0048-0057 0074 07C0-07DF\nputs 07ED={{00-07}}\nexit D0CF b<b {CALM}\nrow D064 {CALM}\n"

PIECES = {"drain": (drains, []), "scroll": (scrolls, [HANDLERS, BANK, PALETTES]), "write": (lambda: supertiles() + texts() + other_tiles() + digits(), [HANDLERS, BANK])}


def piece(name):
    make, near = PIECES[name]
    print("# Made by draw.py\ntable ../table.set\nfloor 0197\nsplit 001B\n")
    number = 0
    for c in make():
        print(c.text(number, False))
        number += 1
    for text in near:
        n = text.count("%d")
        print(text % tuple(range(number, number + n)))
        number += n


def contracts(names):
    print("# Made by draw.py. The numbers have to be given anew.")
    for name in names:
        for c in PIECES[name][0]():
            print(c.text(0, True))


if __name__ == "__main__":
    if sys.argv[1] == "contracts":
        contracts(PIECES)
    elif sys.argv[1] == "promise":
        contracts(sys.argv[2:3])
    else:
        piece(sys.argv[1])
