#!/usr/bin/env python3
"""Writes the programs of this folder as .nes files, from programs.txt. They are ours; programs.txt isn't in git (see README.md).

    evidence/ckrun-bugs/programs.py           writes them, and compares each with its SHA-256
    evidence/ckrun-bugs/programs.py --save    writes programs.txt from the .nes files

programs.txt has a line per program: its path, length and SHA-256; then a line for each stretch that isn't 0: address and bytes.
"""
import hashlib
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TEXT = HERE / "programs.txt"

if sys.argv[1:] == ["--save"]:
    out = []
    for path in sorted(HERE.glob("*/*.nes")):
        rom = path.read_bytes()
        out.append(f"{path.relative_to(HERE)} {len(rom)} {hashlib.sha256(rom).hexdigest()}")
        out += [f" {m.start() + i:X} {m[0][i:i + 64].hex()}" for m in re.finditer(rb"[^\0](?:\0{0,7}[^\0])*", rom, re.S) for i in range(0, len(m[0]), 64)]
    TEXT.write_text("\n".join(out) + "\n")
else:
    programs = []
    for line in TEXT.read_text().splitlines():
        if line.startswith(" "):
            at, data = line.split()
            data = bytes.fromhex(data)
            programs[-1][1][int(at, 16):int(at, 16) + len(data)] = data
        else:
            path, length, hash_ = line.split()
            programs.append((path, bytearray(int(length)), hash_))
    for path, rom, hash_ in programs:
        assert hashlib.sha256(rom).hexdigest() == hash_, path
        (HERE / path).write_bytes(rom)
    print(f"{len(programs)} programs written")
