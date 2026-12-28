"""Makes risky.tsv and writers.tsv out of the walk in reach.py: every risky place that T1 can run, and what makes it safe; and who writes the bytes of each fact.

    python3 risky.py PLACES CACHE [JOBS]      PLACES is what `contra table ... --places` has written: the indexes of recorded play

Both lists hold instructions and values read off the ROM, so they aren't in git.
The walk is run once more without each fact. A store that is bounded with it and not without it needs it. The walks take an hour or two; CACHE, a folder outside git, keeps them, so the lists can be written again in a second.
What it keeps goes by the table and the walk's own code, so a change in either begins anew.
A walk that isn't complete (stopped after 25 minutes) can miss needs, and its fact is named on stderr.
"""

import hashlib
import pickle
import sys
from collections import defaultdict
from multiprocessing import Pool
from pathlib import Path

import reach
from local import LOCAL
from program import PRG, STORES, Instruction, Symbols, place, show
from reach import ENTRIES, FACTS, ROUTINES, cells, members, text

HERE = Path(__file__).resolve().parent

S = Symbols()
INDEXED = {"zpx", "zpy", "absx", "absy", "indx", "indy"}


# Without one of these a `jmp (zp)` may go anywhere, so there is no walk without it.
JUMPS = {"0388-0397": "6:B989", "0438-0447": "6:B989", "0528-0537": "7:E678", "04B8-04C7": "7:E678"}


def groups():
    """The facts as the table has them: a name and the bytes."""
    for line in (HERE / "table.set").read_text().splitlines():
        words = line.split()
        if words[:1] == ["fact"]:
            name = words[1].split("=")[0]
            yield name, tuple(cells(name))


def bounds(w):
    """What the walk says of each place that can go wrong."""
    unfit = reach.unfit(w)
    jumps = {at: found for at, found in w.dispatch.items()}
    odd = {at for at, _ in w.odd}
    return {at: sorted(hit) for at, hit in unfit.items()}, jumps, odd, {at for _, at, _ in w.states}, dict(w.index), w.complete


MADE_FROM = hashlib.sha256(b"".join((HERE / name).read_bytes() for name in ("table.set", "reach.py", "program.py"))).hexdigest()[:16]


def kept(name, work):
    file = Path(sys.argv[2]) / f"{MADE_FROM}-{name}"
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(pickle.dumps(work()))
    return pickle.loads(file.read_bytes())


def without(group):
    name, bytes_ = group
    found = kept(name, lambda: bounds(reach.walk(bytes_, 1500)))
    print(f"without {name}: {len(found[0])} stores not bounded, {len(found[3])} places, complete: {found[5]}", file=sys.stderr, flush=True)
    return name, found


def harmless(i):
    """Whether the store does no harm with any index: no byte with a fact, no stack, no bank to go back to, no ROM."""
    if i.mode in ("indx", "indy"):
        return False
    for index in range(256):
        at = i.arg + index & (0xFF if i.mode in ("zpx", "zpy") else 0xFFFF)
        if at >= 0x4000 or at < 0x2000 and (at & 0x7FF in FACTS or 0x197 <= at & 0x7FF < 0x200 or at & 0x7FF in (0x7EC, 0x7ED)):
            return False
    return True


def spans(found):
    out = []
    for at in found:
        if out and at == out[-1][1] + 1:
            out[-1][1] = at
        else:
            out.append([at, at])
    return ",".join(f"{a:04X}" if a == b else f"{a:04X}-{b:04X}" for a, b in out)


def main():
    seen = dict(line.rstrip("\n").split("\t")[::2] for line in Path(sys.argv[1]).read_text().splitlines() if line[0] != "#")
    def work():
        whole = reach.walk()
        return bounds(whole), dict(whole.value)

    (unfit, dispatch, odd, reached, index, complete), values = kept("whole", work)
    assert complete
    unfit = {at: hit for at, hit in unfit.items() if hit}
    play = set(seen) - {show(at) for at in reached}
    print(f"{len(reached)} instructions, {len(seen)} places in recorded play, {len(play)} of them not walked: {' '.join(sorted(play))}", file=sys.stderr)
    with Pool(int(sys.argv[3]) if len(sys.argv) > 3 else 5) as pool:
        others = dict(pool.imap_unordered(without, [group for group in groups() if group[0] not in JUMPS], 1))

    rows, count = [], defaultdict(int)

    def row(kind, at, what, now, bound, verdict, note=""):
        rows.append("\t".join((kind, show(at), what, S.routine(at), now, bound, verdict, note)).rstrip("\t"))
        count[kind, verdict.split(":")[0]] += 1

    def needs(at, wrong):
        return [name for name, found in others.items() if wrong(found, at)]

    for at in sorted(reached):
        i = Instruction(at)
        now = seen.get(show(at), "never")
        if i.name in STORES and i.mode in INDEXED:
            bound = text(index[at])
            if harmless(i):
                row("store", at, str(i), now, bound, "any index")
            elif at in unfit or at in odd:
                row("store", at, str(i), now, bound, "local", f"else {spans(unfit.get(at, ()))}: {LOCAL.get(show(at)) or LOCAL.get(S.routine(at), '?')}")
            else:
                facts = needs(at, lambda found, at: found[0].get(at) or at in found[2])
                row("store", at, str(i), now, bound, "table: " + " ".join(facts) if facts else "own code")
        elif i.name == "JSR" and i.arg == reach.N_TABLE:
            entries = ENTRIES[show(at)]
            facts = needs(at, lambda found, at: any(value >= entries for value in members(found[1].get(at, 0))))
            bound = text(dispatch.get(at, 0))
            verdict = "local" if any(value >= entries for value in members(dispatch.get(at, 0))) else "table: " + " ".join(facts) if facts else "own code"
            row("table jump", at, f"{entries} entries", "-", bound, verdict, LOCAL.get(show(at), ""))
        elif i.mode == "ind" and show(at) != "7:C86D":
            row("jmp (zp)", at, str(i), "-", "-", " ".join(["local", *(name for name, jump in JUMPS.items() if jump == show(at))]) if show(at) in LOCAL else "?", LOCAL.get(show(at), "?"))
        elif i.name in ("JSR", "JMP") and i.mode == "abs" and i.arg in BANK:
            row("bank", at, f"{i} {BANK[i.arg]}", "-", "-", *switch(at, i))
    for kind in range(0x13):
        if FACTS[0x528] >> kind & 1:
            relation = next(r for a, b, r in reach.PAIRS if a == 0x528)
            most = max(members(relation[kind]))
            print(f"type {kind:02X}: {ROUTINES[kind]} routines, the table has up to {most:02X}", file=sys.stderr)
    (HERE / "risky.tsv").write_text("# Made by risky.py. kind, place, instruction, routine, index in recorded play, index by the walk, what makes it safe, note\n" + "\n".join(rows) + "\n")
    for (kind, verdict), number in sorted(count.items()):
        print(f"{number:4} {kind}, {verdict}")

    # The other way round: who can write a byte with a fact, and whether what he writes fits as far as the walk can tell.
    lines = ["# Made by risky.py. fact, place, instruction, routine, the values as far as the walk knows them, and whether they fit by themselves"]
    for name, bytes_ in groups():
        per = defaultdict(int)
        for (at, cell), value in values.items():
            if cell in bytes_:
                per[at] |= value
        for at, value in sorted(per.items()):
            fits = all(not values[at, cell] & ~FACTS[cell] for cell in bytes_ if (at, cell) in values)
            lines.append("\t".join((name, show(at), str(Instruction(at)), S.routine(at), text(value), "fits" if fits else "needs a local fact")))
    (HERE / "writers.tsv").write_text("\n".join(lines) + "\n")


BANK = {place(S.names[name])[1]: name for name in ("load_bank_number", "set_rom_bank_to_y", "load_previous_bank", "load_bank_1", "local_previous_1_bank")}


def switch(at, i):
    before = Instruction(at - 2) if PRG[at - 2] == 0xA0 else None
    if before:
        return "own code", f"Y={before.arg:02X} right before"
    return "local", LOCAL.get(show(at), "?")


if __name__ == "__main__":
    main()
