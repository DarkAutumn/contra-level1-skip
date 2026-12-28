"""What the owner of a place has to show where table.set alone doesn't do: by place, or by the routine that it lies in. Read in the source; the numbers were not checked by a tool."""

_SEARCH = "X from the search 6:B569-B57B: at most 0F where a slot was found. X against the counter 0000, or a row for each X"
_VIEW = "X is 0, 1, .. up to what 0002 holds, 10 or 20, and the exit is cpx by equality at a multiple of 4: X with 0002, rows apart for its two values"
_FREE = "X from 7:EDCE/EDCA with a slot found. Behind the call: exits of its own for Z=1 (X in 00-0F) and Z=0 (X=FF)"
_LIST = "the length of the list 0021: nothing in it but by time, see README section 4"
_WRITER = "X is 0021 as the list was found, and what this list adds: 0021=00 at 7:C090, and then sets by place. Not above 66 in play"
_OWNER = "Y is twice 0002, and that is 0017, the bullet's owner or the X of the player loop. A row fact 0017=00 (and 0002=00) from 7:E2D6 or 7:E3D8 on"
_PREVIOUS = "Y is 07EC, which holds the caller's bank: 07EC<b from load_bank_number on. A store at 0700,x between the two must not reach 07EC, so 0021 with its guard"
_DOING = "the state that the jump table has just read, still known: "

LOCAL = {
    # Sound
    "1:8546": "slot 5 never gets here: 0129 is odd as long as 010B isn't 0 (pair 010B 0129)",
    "1:8285": "00E4 00E5 are what 1:8277 1:827C have just stored: a pair in the rows, and by time no NMI in between",
    "1:849F": "the same with 1:8495 1:849A",
    "7:C170": _DOING + "001B is 01 here, not 00",
    # Enemies
    "2:B478": "0064 and 0082 as rest.set has them: the offset is a record's of this screen. And the pointer 000A 000B goes with 0064",
    "2:B4AC": "as 2:B478",
    "2:B4A4": _FREE + ", or from 7:EDD9 (00-0F)",
    "2:B725": _FREE + ", kept through 7:EE47",
    "2:B784": _FREE + ", kept through 7:EE47",
    "7:EAE4": _FREE,
    "7:EE10": _FREE + ", at all callers of 7:EE47",
    "7:EE19": _FREE + ", at all callers of 7:EE47",
    "7:EE34": "A is 0 at both ways in, 7:EE4F",
    "7:EE75": "008C 008D with the type: the common table for types below 10, level 1's for 10-12. A pair, or rows apart for the two tables",
    "7:F30C": _FREE,
    "7:E793": _DOING + "04B8+[0083] is one number, and 0528+[0083] one type, behind the jump at 7:E678",
    "7:E81F": "A is a constant at each caller, for the type that the caller belongs to: 0528+[0083] is one type",
    "7:E678": "the pair of type and routine of the slot in X, without 12:06 (rest.set, relation 7), and 0002-0005 as just read. Behind it 0528+[0083] and 04B8+[0083] are known",
    # Bullets
    "6:BA42": _DOING + "0438,x is 00 or 01, never 02",
    "6:B989": "0008 0009 are what the table for 0388,x and 0438,x says: pairs in the rows from 6:B971 on",
    "fire_weapon_routine_l": "four slots from 0 or 0A: X with the counter 0010 of the loop 6:B513-B539",
    "create_enemy_bullet": _SEARCH,
    "init_bullet_sprite_pos": _SEARCH,
    "set_bullet_velocity": _SEARCH,
    "f_bullet_outdoor_init_center": _SEARCH,
    "s_weapon_init_bullet_velocities": _SEARCH,
    "set_bullet_routine_to_2": "X from 7:E3BB-E3C5: it starts at 00 or 0A, not above 0008, and stops there. X with 0008",
    # The game
    "7:C305": _DOING + "0018 is 00, 01 or 03 behind the jump at 7:C24A",
    "7:C3DB": "0022 is 00 or 01 before it: 7:C3E4 follows 02 at once. A row fact, true at rest",
    "7:C45F": "X is 0022, which is 00 or 01 here",
    "7:CE6D": "X and Y go together: Y is X as long as 0030=00",
    "7:CE7B": _DOING + "002C is 00, 01, 03 or 05 behind the jump at 7:CE32",
    "7:CEC2": _DOING + "002C is 02",
    "7:C12C": "0001 with X: 01/01, 00/00, FF.. then 07/05 to 02/00. All constants, NMIs off, contract bare",
    "7:C494": "0001 runs from 03 to 06, 0000 is 00: rows apart for each 0001",
    "add_player_score": _OWNER,
    # Player
    "7:D511": _DOING + "0090 is 00",
    "7:D568": _DOING + "0090 is 01: it runs in state 1, or behind the compare at 7:E1DF",
    "7:DA4A": "0098 is 01 and 0096 is 00: behind 7:D60E, since 00D4 is 00 and 7:D5F4 has cleared them",
    "7:E33E": "0008 is 05A8+[0083] and 7, at most 04 behind 7:E309, or 10",
    # Drawing and scrolling
    "load_palette_colors_to_cpu": _VIEW,
    "write_palette_color_a_to_cpu_mem": _VIEW,
    "7:C5CC": _LIST,
    "7:CBC3": _LIST,
    "7:CD13": _LIST,
    "7:DEBB": _LIST,
    "7:DF93": _LIST,
    "write_update_supertile_to_cpu": _WRITER + ". Begins only below 40 (7:C53C)",
    "update_supertile_palette": _WRITER + ". Never ran in recorded play",
    "draw_stage_and_level_name": "X is what 7:CBC3 has left: 0021 before it and the length of the text",
    "draw_the_scores": "X is what 7:CBC3 has left: 0021 before it and the length of the text",
    "write_text_palette_to_mem": _WRITER,
    "write_to_700_offset": _WRITER,
    "set_alt_graphics_cpu_buffer": _WRITER,
    "load_level_supertile_data": _WRITER,
    "write_col_attribute_to_cpu_memory": _WRITER,
    "7:DBF4": "0060 with 0061 while 002C=03 (rest.set), 0060 with 0062",
    "7:DBF6": "as 7:DBF4",
    "7:DC7C": "no scroll on screen 0C: README section 4",
    "7:DC9E": "0060 is 00-1F at rest, and 0062 the same",
    "7:DCA0": "0060 is 00-1F at rest",
    "7:DCBB": "0063 is 20 or 24 in play: 00 only before 7:DBB7",
    # Banks
    "7:C0D3": "Y is the bank that the interrupted code had, from the handler's own stack: e-6<b or its like",
    "7:C149": _PREVIOUS,
    "7:C1A3": _PREVIOUS,
    "7:C1B6": _PREVIOUS,
    "7:E198": _PREVIOUS,
    "7:E1A3": _PREVIOUS,
    "7:CA5B": _PREVIOUS,
    "7:C164": "Y is 07ED, the bank before 7:C152: 07ED<b. In play_sound bit 7 of 001B keeps a lag handler from it, in init_APU_channels nothing does: there it may be 01, and the code behind it lies in bank 7 (README, section 5)",
    "7:C173": "maps bank 1 itself",
    "7:C179": "as 7:C164",
    "7:C187": "maps bank 1 itself",
    "7:C18D": "as 7:C164",
    "7:C9C0": "Y is the last byte of an entry at C950 and 07: 0, 2, 4, 5 or 6 for all 27 entries. The number of the entry is a constant or a byte at C8FD-C94F",
}
