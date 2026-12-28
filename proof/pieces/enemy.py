"""The pieces of the enemies of level 1.

    python3 enemy.py loop [DEPTHS]     7:C1C9: the loop over the slots, the hits. The routines behind the dispatch are assumed
    python3 enemy.py types [DEPTHS]    7:E659 with jmp ($0004), and every routine of every type, each with a contract of its own
    python3 enemy.py makers [DEPTHS]   7:C1D1 C1E1 C1D9: the enemies of a screen, the soldiers, the pointer 80/81

DEPTHS are those of the loop and the makers, B3-F4 if not said; the types are entered two lower. Settings: enemy-loop.set and so on. Why it is made like this: enemy.md.
"""

import re
import subprocess
import sys
from pathlib import Path

import draw

HERE = Path(__file__).resolve().parent
CALM = draw.CALM
WRITES = "001B 00E0-00EF 0100-0185"
SLOTS = range(16)

# The highest routine of each type in level 1. The table may have more, for other levels; 12 stays below its 06 at rest.
LAST = {0x00: 3, 0x01: 4, 0x02: 11, 0x03: 3, 0x04: 10, 0x05: 11, 0x06: 9, 0x07: 9, 0x10: 6, 0x11: 3, 0x12: 5}
# Those that may put a supertile on the list, at most one in a call.
DRAWS = {0x02: (3, 4, 5), 0x04: (3, 4, 6, 7), 0x07: (3, 4, 5, 6), 0x10: (2, 3), 0x12: (2,)}
# The length of the list as they are entered: any that leaves room, or no room.
LENGTHS = draw.entry_lengths()
NO_ROOM = "{40-65}"
# Where each routine number comes back, over all types, and which of these places may be reached with something drawn.
BACK = {
    1: ("8CB4 E796 E813 E8C6", ""),
    2: ("81A5 8201 829F 83AB 865C 89CB 8BB8 8CB4 E796 E813 E822 E849 E8C6 EAE9 EB51 F32E F333", "8BB8 E796 E813 EAE9 F32E F333"),
    3: ("811B 8201 829F 82A3 82F4 83AB 89CB 8A83 8A94 8BB8 E796 E813 E822 E849 E8C6", "829F 82A3 83AB E796 E813 E822 E8C6"),
    4: ("82F4 840B 85CA E796 E805 E813 E822 E8C6 F32E F333", "840B 85CA E796 E813 F32E F333"),
    5: ("829F 82F4 846A 85CA E796 E805 E813 E822", "82F4 85CA E813"),
    6: ("84B7 85CA 8939 E796 E813", "E796 E813"),
    7: ("84B7 E796 E805 E813", "E796 E813"),
    8: ("E796 E805 E813", ""),
    9: ("E796 E805 E813", ""),
    10: ("E796 E805 E813", ""),
    11: ("E813 E8C6", ""),
}

# What holds for every slot as a frame of the enemies begins and ends. The table can't say it: it fails for some instructions between.
ROUTINES = "00-07,10-12:00;00,03:01-03;01:01-04;02,05:01-0B;04:01-0A;06,07:01-09;10:01-06;11:01-03;12:01-05"
STANDS = ",".join(f"{flip | high | low:02X}-{flip | high | low | 3:02X}" for flip in (0, 0x80) for high in range(0, 0x40, 0x10) for low in (0, 8))
# The door is the only one with the width 0C; nobody else has one that a set or cleared bit 0 or 7 would turn into it.
NOT_DOOR = "00-0B,0E-3F,80-8B,8E-BF"
AT_REST = " ".join(
    [f"{0x528 + i:04X}~{0x4B8 + i:04X}:{{{ROUTINES}}}" for i in SLOTS]
    + [f"{0x528 + i:04X}~{0x598 + i:04X}:{{00-04,06,07,10,12:{NOT_DOOR};05:{STANDS};11:0C}}" for i in SLOTS]
    + [f"{0x324 + i:04X}~{0x528 + i:04X}:{{80:00-07,10-12;00-7F,81-FF:00-07,10,11}}" for i in SLOTS]
)
SCREENS = "0064~0082:{00:00,03,06,09,0C,0F,12;01-03,06,0A:00,03;04:00,03,06,09,0C;05:00,03,06,09;07,08:00,03,06;09:00,04,07;0B:00,03,06,09,0C,0F;0C:00}"
LEVEL = "0018=05 001C=00 0022=00 0080=C8 0081=E6"
# The lists that the scroll before leaves.
BEFORE = "0021:{00,18,21} 0021~0700:{00:*;18:01;21:02} 0021~0701:{00:*;18:01;21:1C} 0021~0702:{00:*;18:07;21:01}"

HANDLER = f"""contract 0 handler lag assumed
writes {WRITES}
puts 07ED={{01}}
exit b<b v=0 q=0 {CALM}
row C060 q=0 t=19456 {CALM} 0083:{{00-0F}}"""
# Those that the game plays, as the start of the engine is shown for.
SOUNDS = "02-03,0A,0C,0E,10,12,14,16,18-19,1B,1F-20,24-26,2A,4E,52,54,5A-5B"
PLAY_SOUND = f"""contract 0 routine play_sound assumed
writes {WRITES}
puts 07ED={{00-07}}
exit C182 b<b X<X Y<Y {CALM}
row C16B {CALM} A:{{{SOUNDS}}}"""


def contract(name, depths, row):
    return f"contract 0 routine {name}\nat {depths}\nrow {row}"


def places():
    """Where the routine of a type begins, read as 7:E659 does: banks 0 and 7 are switched in."""
    data = next(f for f in (p / "nes-contra-us/baserom.nes" for p in HERE.parents) if f.exists()).read_bytes()[16:]

    def word(place):
        at = place - 0x8000 if place < 0xC000 else place - 0xC000 + 7 * 0x4000
        return data[at] | data[at + 1] << 8

    begins = {}
    for kind, last in LAST.items():
        table = word(0xE6A8 + 2 * kind) if kind < 0x10 else word(0xE6C8 + 2 * (kind - 0x10))
        begins.update({(kind, routine): word(table + 2 * routine) for routine in range(1, last + 1)})
    return begins


def lower(depths, by):
    return "-".join(f"{int(d, 16) - by:02X}" for d in depths.split("-"))


def running(kinds, routine):
    """The words for the slot that runs."""
    here = ";".join(f"{i:02X}:{i:02X}" for i in SLOTS)
    wide = STANDS if tuple(kinds) == (0x05,) else "0C" if tuple(kinds) == (0x11,) else NOT_DOOR if len(kinds) == 1 else None
    more = (f" 0598+X:{{{wide}}}" if wide else "") + (" 0324+X:{80}" if tuple(kinds) == (0x12,) else "")
    return (f"b=0 {CALM} {LEVEL} 0083:{{00-0F}} X:{{00-0F}} X~0083:{{{here}}} 0528+X:{{{','.join(f'{k:02X}' for k in kinds)}}}"
            f" 04B8+X:{{{routine:02X}}}{more} {AT_REST}")


def dispatched(routine):
    return [kind for kind, last in LAST.items() if routine <= last]


def after(length):
    """The length behind a routine that may have put a supertile on the list, with the header bytes that belong to each."""
    return draw.one_of([(length, {})] + [(length + draw.size(s), draw.headers(s, length)) for s in draw.SUPERTILES], False)


def by_length(routine):
    """The parts that a routine number comes in: name, the word of the entry for the list."""
    if not any(routine in found for found in DRAWS.values()):
        return [("", "")]
    return [(f"_at_{n:02X}", f" 0021={n:02X}") for n in LENGTHS] + [("_full", f" 0021:{NO_ROOM}")]


def assumed(routine):
    """The dispatch as the loop sees it: one way out for each RTS."""
    writes = "0000-0017 001B 0032 003C-003D 008C-008D 00E0-00EF 00F3 00F7 0100-0185 030A-0319 0324-0333 033E-034D 0358-0367 04B8-05F7 07E0-07E3"
    writes += " 0680-06FF" if routine == 2 else ""
    same_slot = ";".join(f"{i:02X}:{i:02X}" for i in SLOTS)
    places, drawn = (text.split() for text in BACK[routine])
    for name, word in by_length(routine):
        same, other, more = word, word, ""
        if "_at_" in name:
            length = int(name[-2:], 16)
            other, more = " " + after(length), f" 0021 {0x700 + length:04X}-{0x725 + length:04X}"
        elif name:
            same = other = ""  # No room: the length isn't written.
        exits = [f"exit {place} b=0 {CALM} X:{{00-0F}} X~0083:{{{same_slot}}} {AT_REST}{other if place in drawn else same}" for place in places]
        yield "\n".join([f"contract 0 routine routine_{routine:02X}{name} assumed", f"writes {writes}{more}", "puts 07EC={00-07} 07ED={00-07}",
                         *exits, f"row E659 0004={2 * routine:02X} {running(dispatched(routine), routine)}{word}"])


def writer():
    """DrawPiece's contracts for 7:C193. The ways out with the carry clear are said as one, so that rows needn't be kept apart by length behind a draw."""
    found = subprocess.run([sys.executable, HERE / "draw.py", "contracts"], check=True, capture_output=True, text=True).stdout
    for text in re.split(r"\n(?=contract )", found):
        if not re.match(r"contract \d+ routine (bridge_at|supertile_at|supertile_full)", text):
            continue
        lines, lists = text.strip().split("\n"), []
        for line in lines:
            if line.startswith("exit") and "P=04/05" in line:
                heads = {n - 0x700: value for first, last, value in re.findall(r"(07..)(?:-(07..))?=(..)", line)
                         for n in range(int(first, 16), int(last or first, 16) + 1)}
                lists.append((int(re.search(r" 0021=(..)", line)[1], 16), heads))
                rest = re.sub(r" 0021=..| 07..(-07..)?=..", "", line)
        if lists:
            one = f"{rest} {draw.one_of(lists, False)}"
            lines = [x for x in lines if not (x.startswith("exit") and "P=04/05" in x)]
            lines.insert(next(i for i, x in enumerate(lines) if x.startswith(("exit", "row"))), one)
        yield "\n".join(lines)


def loop(depths):
    yield contract("load_bank_0_exe_all_enemy_routine", depths, f"C1C9 {CALM} {BEFORE} {LEVEL} {AT_REST}")
    yield HANDLER
    yield PLAY_SOUND
    yield from hits(depths)
    for routine in BACK:
        yield from assumed(routine)


def hits(depths):
    """The bullets against a slot, and a hit: for the door and for anything else, as the table's pairs about hit points ask for the door's width."""
    here = ";".join(f"{i:02X}:{i:02X}" for i in SLOTS)
    for name, width in (("door", "0C"), ("other", "00-0B,0D-0F")):
        slot = f"0083:{{00-0F}} X:{{00-0F}} {AT_REST}"
        yield contract(f"bullets_{name}", lower(depths, 2), f"E345 b=0 {CALM} 001C=00 X~0083:{{{here}}} 0598+X:{{{width}}} {slot}")
        yield contract(f"hit_{name}", lower(depths, 4), f"E3D8 b=0 {CALM} 001C=00 A=00 0598+[0083]:{{{width}}} {slot}")


def types(depths):
    depths = lower(depths, 2)
    yield HANDLER
    yield PLAY_SOUND
    # Last jumps, behind having drawn. As calls, or all that follows would be there for each length.
    for name, place, kinds in (("turret_fires", 0xF2BE, "07,10"), ("bridge_explodes", 0xEAB7, "12")):
        yield contract(name, depths, f"{place:04X} b=0 {CALM} 0083:{{00-0F}} 0528+X:{{{kinds}}} 0598+X:{{{NOT_DOOR}}} X:{{00-0F}} {AT_REST}")
    begins = places()
    for routine in BACK:
        for name, word in by_length(routine):
            yield contract(f"routine_{routine:02X}{name}", depths, f"E659 0004={2 * routine:02X} {running(dispatched(routine), routine)}{word}")
    for (kind, routine), place in begins.items():
        if place == 0xE740:
            continue  # The claim's stop.
        for name, word in by_length(routine) if routine in DRAWS.get(kind, ()) else [("", "")]:
            yield contract(f"type_{kind:02X}_{routine:02X}{name}", depths, f"{place:04X} {running([kind], routine)}{word}")
    yield from writer()


def makers(depths):
    yield contract("load_bank_2_load_screen_enemy_data", depths, f"C1D1 {CALM} {SCREENS} {AT_REST}")
    yield contract("load_bank_2_exe_soldier_generation", depths, f"C1E1 {CALM} {AT_REST}")
    yield contract("load_bank_0_load_level_enemies_to_mem", depths, f"C1D9 {CALM} 0018=05 002C=00")
    yield HANDLER
    yield PLAY_SOUND


def piece(which, depths="B3-F4"):
    head = "table ../table.set\nfloor 0197\nsplit 001B\n\n"
    texts = {"loop": loop, "types": types, "makers": makers}[which](depths)
    return head + "\n\n".join(re.sub(r"^contract \d+ ", f"contract {n} ", text) for n, text in enumerate(texts)) + "\n"


if __name__ == "__main__":
    if sys.argv[1:2] and sys.argv[1] in ("loop", "types", "makers"):
        print(piece(*sys.argv[1:]), end="")
    else:
        print(__doc__)
