"""Writes flow.piece and load.piece: the slot words stand there 16 times each, and the drawing contracts come from draw.py.

    python3 flow.py flow > flow.piece           with names of cases behind it only these, to try something
    python3 flow.py load > load.piece
    python3 flow.py title > title.piece         the first frame of a title that any game may have left
    python3 flow.py title_sound > title-sound.piece   the sound in it, with nothing to play
    python3 flow.py frames > frames.piece       what the NMI handler may take for granted of a frame's work: the entries of flow.piece, and what follows on each
"""

import sys
from pathlib import Path

import draw

# The types with their routines at rest, and with the state width: the enemies' piece needs both, see README.md.
KIND = "{" + "00-07,10-12:00;00,03:01-03;01:01-04;02,05:01-0B;04:01-0A;06,07:01-09;10:01-06;11:01-03;12:01-05" + "}"
WIDE = "{00-04,06,07,10,12:00-0B,0E-3F,80-8B,8E-BF;05:00-03,08-0B,10-13,18-1B,20-23,28-2B,30-33,38-3B,80-83,88-8B,90-93,98-9B,A0-A3,A8-AB,B0-B3,B8-BB;11:0C}"
# A bridge stands at height 80: its clearing of the floor at 7:EA93 depends on it.
HIGH = "{80:00-07,10-12;00-7F,81-FF:00-07,10,11}"
SLOTS = " ".join(f"{0x528 + i:04X}~{0x4B8 + i:04X}:{KIND}" for i in range(16)) + " " + " ".join(f"{0x528 + i:04X}~{0x598 + i:04X}:{WIDE}" for i in range(16)) + " " + " ".join(f"{0x324 + i:04X}~{0x528 + i:04X}:{HIGH}" for i in range(16))
CALM = draw.CALM
# What an NMI and a bank switch may change in any routine.
ALWAYS = "001B 00E0-00EF 0100-0185"
BANKS = "07EC={00-07} 07ED={00-07}"
# What play may change. The level's place (40-69 75-77 80-82), the game's state and the list are named where they change.
PLAY = "0000-0017 001E 0020 0024 0027-0028 002A-002B 002E-002F 0031-0037 003C-003F 006C-0074 0078-007F 0083-00DF 00F0-00F8 0186-0196"
ARRAYS = "0300-06FF"
OTHERS = "0300-0323 0334-04B7 04C8-0527 0538-0597 05A8-06FF"
SCORES = "07E0-07E5"
LIST = "0021 0700-0765"
number = 0


def say(text):
    global number
    kind, rest = text.split("\n", 1)
    words = kind.split()
    print(" ".join([words[0], str(number), *words[2:]]) + "\n" + rest)
    number += 1


def contract(name, entry, writes, exits, more="", banks=BANKS):
    lines = [f"contract 0 routine {name} assumed", f"writes {writes} {ALWAYS}", f"puts {banks}"]
    lines += [f"exit {at} {CALM} {more}".rstrip() for at in exits] + [f"row {entry} {CALM}".rstrip()]
    say("\n".join(lines) + "\n")


# Where the level is, as the scroll needs it. `draw.SCROLL` has the cases of play.
ZERO = "0058=00 0060=00 0062=00 0064=00 0065=00 0068=00 0075=00 0082=00"
START = f"{draw.LEVEL} 0058=0B 0060=00 0061=30 0062=00 0063=20 0064=00 0065=00 0068=00 0075=00 0082=00"
BUILD = f"{draw.LEVEL} 0058=0B 0064=00 0065=00 0068=00 0075=00 0082=00 0061:{{01-30}} {draw.LEFT} {draw.SIDE} {draw.COLUMNS}"
PLACE = f"{draw.LEVEL} {draw.ENEMIES} {draw.COLUMNS} {draw.AHEAD}"
ON, WALL, AUTO, END, LOST = (draw.SCROLL[name][0] for name in ("on", "wall", "auto", "end", "lost"))
STILL = "0058=0B 0064=0B 0065:{00-A0} 0075=00 0068=00"
# The same for a whole frame, in pairs, so that the handler has to tell less apart: up to the wall, and from the moment on in which the scroll to it began.
BEFORE = "0058=0B 0064:{00-0B} 0064~0065:{00-0A:*;0B:00-A0} 0075=00"
RUNS = ";".join(f"{n:02X}:{0x100 - n:02X}" for n in range(1, 0x61))
BEHIND = f"0058=FF 0060~0064:{{00-1F:0B;10:0C}} 0062~0064:{{00-1F:0B;10:0C}} 0064:{{0B,0C}} 0075:{{00-60}} 0064~0075:{{0B:01-60;0C:00}} 0064~0065:{{0B:A0-FF;0C:00}} 0075~0065:{{00:*;{RUNS}}}"
BEHIND_LOST = f"0058=FF 0064:{{0B,0C}} 0065:{{00-5F,A0-FF}} 0075:{{00-60}} 0064~0075:{{0B:01-60;0C:00}} 0064~0065:{{0B:A0-FF;0C:00-60}} 0075~0065:{{00:*;{RUNS}}} 0029~0065:{{" + ";".join(f"{n:02X}:00-{0x60 - n:02X},A0-FF" for n in range(1, 0x61)) + "}"
OVER = "0038=01 0029:{01-60}"
CASES = {
    # As each game begins: what `begin` and `again` of the claim say.
    "begins": "0018=00 0022:{00,01}",
    "title": "0018:{01,02} 0022:{00,01}",
    "waits": "0018=03 001C=00",
    "clears": "0018=04",
    "level_0": f"0018=05 002C=00 0038=00 {ZERO}",
    # CONTINUE or END, or the last game over
    "asks": f"0018=05 002C:{{06,07}} {ZERO}",
    "level_1_2": f"0018=05 002C:{{01,02}} 0038=00 {START}",
    "level_3": f"0018=05 002C=03 0038=00 {BUILD}",
    "play": f"0018=05 002C=04 0038=00 {BEFORE} {PLACE}",
    "play_wall": f"0018=05 002C=04 0038=00 {BEHIND} {PLACE}",
    "over": f"0018=05 002C=0A {OVER} {BEFORE} 0068=00 {PLACE}",
    "over_wall": f"0018=05 002C=0A {OVER} {BEHIND_LOST} {PLACE}",
    "level_5": "0018=05 002C=05",
}

# 23 says which kind of list the next NMI draws.
CASES = {name: f"{case} 0023={'FF' if name == 'level_3' or name[:4] in ('play', 'over') else '00'}" for name, case in CASES.items()}

NONE = ["0021=00"]
TEXTS = {name: f"0021={n:02X} {draw.cells(places)}" for (n, places), name in zip(draw.text_lists(), draw.SCREENS)}
BLOCKS = NONE + [draw.one_of(group, False) for group in draw.layers()]
BUILT = [draw.one_of([(draw.size(b), draw.headers(b))], False) for b in ((draw.COLUMN, draw.ATTRIBUTES),)]
# From a frame of the first kind to one of the second: where the RTS stands, and the lists that it may leave.
AFTER = {
    "begins": [("C30D", "title", [TEXTS["palette"]])],
    "title": [("C2B0 C300 C30D", "title", NONE + [TEXTS["title"], TEXTS["back to the title"], TEXTS["palette"]]), ("C300", "waits", NONE)],
    "waits": [("C300 CBC5", "waits", NONE + [TEXTS["one player"]]), ("C30D", "clears", NONE)],
    "clears": [("C30D", "level_0", NONE)],
    "level_0": [("CE7D", "level_1_2", [TEXTS["palette"]])],
    "asks": [("CB2E", "asks", [TEXTS["scores"]]), ("CFBA", "level_0", NONE), ("C30D", "begins", NONE)],
    "level_1_2": [("CE7D CB2E", "level_1_2", [TEXTS["stage"], TEXTS["stage, no life"], TEXTS["scores"]]), ("CEC4", "level_3", NONE)],
    "level_3": [("CEC4", "level_3", BUILT), ("CE7D", "play", BUILT)],
    "play": [("CF09", "play play_wall", BLOCKS), ("CF2D", "over over_wall", NONE)],
    "play_wall": [("CF09", "play_wall", BLOCKS), ("CF2D", "over_wall", NONE)],
    "over": [("D01E", "over", BLOCKS)],
    "over_wall": [("D01E", "over_wall", BLOCKS)],
    "level_5": [("CE7D CF2D", "asks", [TEXTS["game over"], TEXTS["last game over"]])],
}
for name in AFTER:
    if name.startswith("over"):
        AFTER[name].append(("C192", "level_5", ["0700=00"]))


def frames():
    for name, after in AFTER.items():
        lines = [f"contract 0 routine frame_{name} assumed", "writes 0000-0196 0300-07FF"]
        lines += [f"exit {at} {CALM} {CASES[case]} {blocks} {SLOTS}" for places, cases, lists in after for at in places.split() for case in cases.split() for blocks in lists]
        say("\n".join(lines + [f"row C23B {CALM} 0021=00 0700=00 {CASES[name]} {SLOTS}"]) + "\n")

# With no sound in any slot.
SILENT = "0106-010B=00"


def in_table(*cells):
    """What the table says of these cells, for the entry of a bare contract. The facts from the sounds' data may still lie beside it."""
    folder = Path(__file__).resolve().parent
    lines = [line for f in (folder.parent / "table.set", folder / "sound.facts") if f.exists() for line in f.read_text().splitlines() if line.startswith("fact ")]
    return " ".join(next(f"{c}:{line.split(f' {c}=')[1].split()[0]}" for line in lines if f" {c}=" in line) for c in cells)


def old():
    """E: what is asked of the RAM at the title of a game that isn't the first one. `begin` in the claim says the same."""
    return f"0018=00 001B=00 0022:{{00,01}} 0023=00 0036:{{00,10,20}} 0120:{{00,05}} 0700=00 {SILENT} 0148-014B:{{00-5F}} {in_table('011E', '011F', '015A-015F')}"


print("# Made by flow.py\ntable ../table.set\nfloor 0197\nsplit 001B\n")

# A title ($18=0) with whatever an earlier game left: the handler of its first frame, up to its RTI, without the facts of the table. The frame itself makes them true.


def title():
    # The idle loop with E, a bare root of four rows, is written by hand (`nmi.py title`), since a search in a bare root writes out every state.
    # It ends at 7:C0AB, where `title_end` of nmi.py goes on: the place that was interrupted lies above S.
    say(f"contract 0 handler title_frame bare\nat FC\nrow C060 e+1=04/04 e+2:{{57,59,5B,5D}} e+3=C0 i=0 q=0 t=20000 {old()}\n")
    silent(" assumed")


def silent(how=""):
    """The sound with nothing to play, and the handlers for an NMI that comes too soon."""
    known = f"0018:{{00,01}} 0120=05 {SILENT}"
    found = f"001B=01 {known} 0123=0C"
    # With no sound in any slot the engine leaves the rest of 0100-0185 as it was.
    used = "001B 00E0-00EF 0120 0123 012F"
    for kind, name, at, writes, exits, entry in [
        ("routine", "handle_sound_slots_silent", "BD-F6", f"writes {used}\nputs 07ED={{01}}", f"8102 b=1 v=0 q=0 i=0 t=500 u=16000 001B=01 {known} 0123=0C", f"80D5 b=1 v=0 q=0 i=0 t=17000 001B=01 {known.replace('0120=05', '0120:{00,05}')}"),
        ("routine", "init_APU_channels_silent", "BD-F4", f"writes {used} 00F7 0106-010B 013C 013E 0140\nputs 07ED={{00-07}}", f"C192 {found} 013C=00 013E=00 i=0", f"C183 {found} i=0"),
        ("handler", "lag_silent", "BD-F6", f"writes {used}\nputs 07ED={{01}}", f"b<b v=0 q=0 i=0 {found}", f"C060 i=0 q=0 t=19456 001B=01 {known}"),
        ("handler", "lag_quiet_bare", "B0-F6", "", "b<b v=0 q=0 i=0 001B=81 0018<0018", "C060 i=0 q=0 t=19456 001B=81 0018:{00,01}"),
    ]:
        if how:
            say(f"contract 0 {kind} {name} bare{how}\n{writes}\nexit {exits}\nrow {entry}\n".replace("\n\n", "\n"))
        else:
            say(f"contract 0 {kind} {name} bare\nat {at}\nrow {entry}\n")


if sys.argv[1] == "title_sound":
    silent()
    sys.exit()
if sys.argv[1] == "title":
    title()
    sys.exit()
if sys.argv[1] == "frames":
    frames()
    sys.exit()

# Loading of graphics and palettes, a piece of its own: name, entry, what it writes, exits.
COLOURS = "0000 0002-0004 0006-0007 0036 0074 07C0-07DF"
SCREEN = "0021=00"
LOAD = [
    ("zero_out_nametables", "C9A1", "0000-0004 0020-0021 00FC-00FD 00FF", [f"C0F6 {SCREEN}"]),
    ("load_level_graphic_data", "C8C6 A:{00,0A,0B} 0021=00", "0000-0007 0020-0021 00FC-00FD 00FF", [f"C8C3 {SCREEN}"]),
    ("load_current_level_graphic_data", "C8C4 0021=00", "0000-0007 0020-0021 00FC-00FD 00FF", [f"C8C3 {SCREEN}"]),
    ("load_alternate_graphics", "D064", COLOURS + " 0048-0057", ["D0CF b<b"]),
    ("load_palettes_color_to_cpu", "D081 A:{10,20}", COLOURS, ["D0CF b<b"]),
    ("load_palette_indexes", "D105 0018=05", COLOURS + " 0052-0053 0072 007D", ["D16B b<b"]),
]
NEIGHBOURS = [draw.BANK.replace("%d", "0")] + [text.rstrip("\n") + "\n" for text in draw.HANDLERS.split("\n\n")]
if sys.argv[1] == "load":
    for name, entry, _, _ in LOAD:
        say(f"contract 0 routine {name}\nat B1-F4\nrow {entry} {CALM}\n")
    # Said without values, so that the pointer's many don't come in.
    say(f"contract 0 routine advance_graphic_read_addr\nat AF-F2\nrow C892 {CALM} X=00\n")
    # The bank switch is followed, not assumed: the search needs to see that 07EC holds the bank of the entry.
    for text in NEIGHBOURS[1:]:
        say(text)
    sys.exit()

for name, case in CASES.items():
    if sys.argv[2:] and name not in sys.argv[2:]:
        continue
    say(f"contract 0 routine frame_{name}\nat B7-F6\nrow C23B {CALM} 0021=00 0700=00 {case} {SLOTS}\n")
# Stated, since the search doesn't see that the pair 002C 0080 of the table needs to know 002C here.
say(f"contract 0 routine clear_memory_from_40\nat B3-F2\nrow C481 {CALM} X=40 0018=05 002C=05 {SLOTS}\n")
for load in LOAD:
    if load[0] != "load_alternate_graphics":  # that one is the scroll's
        contract(*load)
contract("play_sound", "C16B A:{02-03,0A,0C,0E,10,12,14,16,18-19,1B,1F-20,24-26,2A,4E,52,54,5A-5B}", "", ["C182 b<b X<X Y<Y"], banks="07ED={00-07}")
contract("init_APU_channels", "C183", "00F7", ["C192"], banks="07ED={00-07}")
for c in draw.texts() + draw.other_tiles() + draw.scrolls():
    say(c.text(0, True))
# The player. He starts the scroll to the wall, and in the end the game is over.
for name, before, after in (
    ("on", ON, [f"0038=00 {ON} 0068:{{00-01}}", f"0038=01 {ON} 0068=00"]),
    # 0068 is set anew at 7:D3B6.
    ("wall", "0058=0B 0064=0B 0065:{00-A0} 0075=00", [f"0038=00 {WALL}", f"0038=01 {STILL}", f"0038=00 {AUTO} 0065=A0 0075=60", f"0038=01 {AUTO} 0065=A0 0075=60"]),
    ("auto", AUTO, [f"0038:{{00-01}} {AUTO} 0068=01"]),
    ("end", "0058=FF 0064=0C 0065=00 0075=00", ["0038:{00-01} 0058=FF 0064=0C 0065=00 0068=00 0075=00"]),
):
    contract(f"set_frame_scroll_draw_player_bullets_{name}", f"D371 0018=05 002C=04 0038=00 {before}", PLAY + " 0038 0058 0068 0075 " + OTHERS, [f"D3B3 {e}" for e in after])
contract("draw_player_bullet_sprites", "D38B", "0008 0300-0323 0334-0367", ["D3B3"])
contract("load_bank_2_set_players_paused_sprite_attr", "C20F", "0000 0300-0323 0334-0367", ["AFFA b=2"])
contract("load_bank_0_load_level_enemies_to_mem", "C1D9 0018=05 002C=00", "0080-0081", ["E697 b=0 0080=C8 0081=E6"])
# What the scroll before them may have put into the list: nothing, attributes or a column.
SCROLLED = "0021:{00,18,21} 0021~0700:{00:*;18:01;21:02} 0021~0701:{00:*;18:01;21:1C} 0021~0702:{00:*;18:07;21:01}"
contract("load_bank_0_exe_all_enemy_routine", f"C1C9 0018=05 002C:{{04,0A}} 001C=00 0022=00 0080=C8 0081=E6 {SLOTS} {SCROLLED}", PLAY + " 0021 0700-0765 " + ARRAYS + " " + SCORES, [f"E658 0021={draw.size(b):02X} {draw.cells(draw.headers(b))}".rstrip() for b in draw.play_lists() if b != (draw.OTHER_TILES,) and draw.ATTRIBUTES not in b[1:]], SLOTS)
contract("load_bank_2_load_screen_enemy_data", f"C1D1 {draw.ENEMIES} {SLOTS}", PLAY + " 0082 " + ARRAYS, ["B4AE b=2"], f"{draw.ENEMIES} {SLOTS}")
contract("load_bank_2_exe_soldier_generation", f"C1E1 {SLOTS}", PLAY + " " + ARRAYS, [f"{at} b=2" for at in ("B547", "B593", "B598", "B5CF", "B734")], SLOTS)
for text in NEIGHBOURS:
    say(text)
