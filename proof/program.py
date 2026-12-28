"""Contra's program as nes-contra-us/contra.dbg describes it: instructions, labels, source lines."""

import re
import sys
from bisect import bisect_right
from pathlib import Path

HERE = Path(__file__).resolve().parent


def _root():
    """The folder with nes-contra-us, which git leaves out: this checkout or, for a worktree, one above it."""
    for folder in HERE.parents:
        if (folder / "nes-contra-us" / "contra.dbg").exists():
            return folder
    sys.exit("nes-contra-us/contra.dbg is missing")


ROOT = _root()
PRG = (ROOT / "nes-contra-us/baserom.nes").read_bytes()[16:]

# Official opcodes: mnemonic and mode. The mode gives the length.
_TABLE = {
    "ADC": {0x69: "imm", 0x65: "zp", 0x75: "zpx", 0x6D: "abs", 0x7D: "absx", 0x79: "absy", 0x61: "indx", 0x71: "indy"},
    "AND": {0x29: "imm", 0x25: "zp", 0x35: "zpx", 0x2D: "abs", 0x3D: "absx", 0x39: "absy", 0x21: "indx", 0x31: "indy"},
    "ASL": {0x0A: "acc", 0x06: "zp", 0x16: "zpx", 0x0E: "abs", 0x1E: "absx"},
    "BIT": {0x24: "zp", 0x2C: "abs"},
    "CMP": {0xC9: "imm", 0xC5: "zp", 0xD5: "zpx", 0xCD: "abs", 0xDD: "absx", 0xD9: "absy", 0xC1: "indx", 0xD1: "indy"},
    "CPX": {0xE0: "imm", 0xE4: "zp", 0xEC: "abs"},
    "CPY": {0xC0: "imm", 0xC4: "zp", 0xCC: "abs"},
    "DEC": {0xC6: "zp", 0xD6: "zpx", 0xCE: "abs", 0xDE: "absx"},
    "EOR": {0x49: "imm", 0x45: "zp", 0x55: "zpx", 0x4D: "abs", 0x5D: "absx", 0x59: "absy", 0x41: "indx", 0x51: "indy"},
    "INC": {0xE6: "zp", 0xF6: "zpx", 0xEE: "abs", 0xFE: "absx"},
    "JMP": {0x4C: "abs", 0x6C: "ind"},
    "JSR": {0x20: "abs"},
    "LDA": {0xA9: "imm", 0xA5: "zp", 0xB5: "zpx", 0xAD: "abs", 0xBD: "absx", 0xB9: "absy", 0xA1: "indx", 0xB1: "indy"},
    "LDX": {0xA2: "imm", 0xA6: "zp", 0xB6: "zpy", 0xAE: "abs", 0xBE: "absy"},
    "LDY": {0xA0: "imm", 0xA4: "zp", 0xB4: "zpx", 0xAC: "abs", 0xBC: "absx"},
    "LSR": {0x4A: "acc", 0x46: "zp", 0x56: "zpx", 0x4E: "abs", 0x5E: "absx"},
    "ORA": {0x09: "imm", 0x05: "zp", 0x15: "zpx", 0x0D: "abs", 0x1D: "absx", 0x19: "absy", 0x01: "indx", 0x11: "indy"},
    "ROL": {0x2A: "acc", 0x26: "zp", 0x36: "zpx", 0x2E: "abs", 0x3E: "absx"},
    "ROR": {0x6A: "acc", 0x66: "zp", 0x76: "zpx", 0x6E: "abs", 0x7E: "absx"},
    "SBC": {0xE9: "imm", 0xE5: "zp", 0xF5: "zpx", 0xED: "abs", 0xFD: "absx", 0xF9: "absy", 0xE1: "indx", 0xF1: "indy"},
    "STA": {0x85: "zp", 0x95: "zpx", 0x8D: "abs", 0x9D: "absx", 0x99: "absy", 0x81: "indx", 0x91: "indy"},
    "STX": {0x86: "zp", 0x96: "zpy", 0x8E: "abs"},
    "STY": {0x84: "zp", 0x94: "zpx", 0x8C: "abs"},
}
OPCODES = {op: (name, mode) for name, modes in _TABLE.items() for op, mode in modes.items()}
for op, name in {0x10: "BPL", 0x30: "BMI", 0x50: "BVC", 0x70: "BVS", 0x90: "BCC", 0xB0: "BCS", 0xD0: "BNE", 0xF0: "BEQ"}.items():
    OPCODES[op] = (name, "rel")
for op, name in {
    0x00: "BRK", 0x08: "PHP", 0x18: "CLC", 0x28: "PLP", 0x38: "SEC", 0x40: "RTI", 0x48: "PHA", 0x58: "CLI", 0x60: "RTS", 0x68: "PLA",
    0x78: "SEI", 0x88: "DEY", 0x8A: "TXA", 0x98: "TYA", 0x9A: "TXS", 0xA8: "TAY", 0xAA: "TAX", 0xB8: "CLV", 0xBA: "TSX", 0xC8: "INY",
    0xCA: "DEX", 0xD8: "CLD", 0xE8: "INX", 0xEA: "NOP", 0xF8: "SED",
}.items():
    OPCODES[op] = (name, "imp")
LENGTH = {"imp": 1, "acc": 1, "imm": 2, "zp": 2, "zpx": 2, "zpy": 2, "rel": 2, "indx": 2, "indy": 2, "abs": 3, "absx": 3, "absy": 3, "ind": 3}
STORES = {"STA", "STX", "STY", "INC", "DEC", "ASL", "LSR", "ROL", "ROR"}


def offset(bank, pc):
    return bank << 14 | pc & 0x3FFF


def place(at):
    bank = at >> 14
    return bank, (at & 0x3FFF) | (0xC000 if bank == 7 else 0x8000)


def show(at):
    bank, pc = place(at)
    return f"{bank}:{pc:04X}"


def word(at):
    return PRG[at] | PRG[at + 1] << 8


class Instruction:
    __slots__ = ("arg", "at", "bank", "mode", "name", "pc", "size")

    def __init__(self, at):
        self.at = at
        self.bank, self.pc = place(at)
        self.name, self.mode = OPCODES[PRG[at]]
        self.size = LENGTH[self.mode]
        self.arg = None if self.size == 1 else PRG[at + 1] if self.size == 2 else word(at + 1)
        if self.mode == "rel":
            self.arg = self.pc + 2 + (self.arg ^ 0x80) - 0x80

    def __str__(self):
        name, arg = self.name.lower(), self.arg
        if self.mode in ("imp", "acc"):
            return name
        text = {
            "imm": "#${:02x}", "zp": "${:02x}", "zpx": "${:02x},x", "zpy": "${:02x},y", "indx": "(${:02x},x)", "indy": "(${:02x}),y",
            "rel": "${:04x}", "abs": "${:04x}", "absx": "${:04x},x", "absy": "${:04x},y", "ind": "(${:04x})",
        }[self.mode]
        return f"{name} {text.format(arg)}"


class Symbols:
    def __init__(self):
        rows = {}
        for line in (ROOT / "nes-contra-us/contra.dbg").read_text().splitlines():
            kind, _, rest = line.partition("\t")
            rows.setdefault(kind, []).append({k: v.strip('"') for k, v in re.findall(r'(\w+)=("[^"]*"|[^,]*)', rest)})
        number = lambda text: int(text, 0)
        segments = {s["id"]: (number(s["ooffs"]) - 16, number(s["start"])) for s in rows["seg"] if "ooffs" in s and number(s["ooffs"]) >= 16}
        files = {f["id"]: f["name"] for f in rows["file"]}
        spans = {s["id"]: s for s in rows["span"]}
        self.line, self.code = {}, set()
        for line in rows["line"]:
            for span in filter(None, line.get("span", "").split("+")):
                span = spans[span]
                if span["seg"] in segments:
                    at = segments[span["seg"]][0] + number(span["start"])
                    if "type" not in span and 1 <= number(span["size"]) <= 3:
                        self.code.add(at)
                        self.line[at] = (Path(files[line["file"]]).name, int(line["line"]))
        labels, self.ram = {}, {}
        for sym in rows["sym"]:
            if sym.get("type") != "lab" or "val" not in sym:
                continue
            name, value = sym["name"], number(sym["val"])
            if sym.get("seg") in segments:
                start, base = segments[sym["seg"]]
                labels.setdefault(start + value - base, []).append(name)
            elif value < 0x800:
                self.ram.setdefault(value, name)
        self.labels = labels
        self.names = {name: at for at, names in labels.items() for name in names if not name.startswith("@")}
        self.starts = sorted(at for at, names in labels.items() if any(not name.startswith("@") for name in names))

    def routine(self, at):
        i = bisect_right(self.starts, at) - 1
        return next(name for name in self.labels[self.starts[i]] if not name.startswith("@"))

    def cell(self, address):
        known = [a for a in self.ram if a <= address]
        if not known:
            return ""
        base = max(known)
        return self.ram[base] + (f"+{address - base}" if address > base else "")


def listing(out):
    """Every instruction with its place, labels and source line. For reading only: it holds the program's bytes, so never commit it."""
    symbols = Symbols()
    for at in sorted(symbols.code | set(symbols.labels)):
        for name in symbols.labels.get(at, ()):
            print(f"{name}:", file=out)
        if at in symbols.code and PRG[at] in OPCODES:
            i = Instruction(at)
            note = ""
            if i.mode in ("zp", "zpx", "zpy", "indx", "indy", "abs", "absx", "absy", "ind") and i.arg < 0x800:
                note = symbols.cell(i.arg)
            elif i.mode in ("abs", "rel", "absx", "absy") and i.arg >= 0x8000:
                bank = 7 if i.arg >= 0xC000 else i.bank
                note = "/".join(symbols.labels.get(offset(bank, i.arg), ()))
            print(f"  {show(at)}  {str(i):16} ; {note:36} {symbols.line[at][0]}:{symbols.line[at][1]}", file=out)


if __name__ == "__main__":
    listing(sys.stdout)
