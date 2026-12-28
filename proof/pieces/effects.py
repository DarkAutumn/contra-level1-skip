"""A first draft of the contract of each routine that pieces call: what it writes, and what holds at its entry and its RTS, from the walk in reach.py. Untrusted, no proof:
the walk leaves NMIs out and keeps no pairs. spangen or spancheck has to find it again.

    python3 effects.py OUT [ADDRESS ...]      every routine that is called, or these. Some 10 minutes
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import reach  # noqa: E402
from program import show  # noqa: E402


def spans(cells):
    out = []
    for at in sorted(cells):
        if out and at == out[-1][1] + 1:
            out[-1][1] = at
        else:
            out.append([at, at])
    return " ".join(f"{a:04X}" if a == b else f"{a:04X}-{b:04X}" for a, b in out)


def says(state):
    """What a state knows beyond the table."""
    words = [f"{name}:{{{reach.text(value)}}}" for name, value in (("A", state.a), ("X", state.x), ("Y", state.y), ("bank", state.bank)) if value != reach.ALL]
    if state.flags:
        words.append(f"flags={state.flags[0]}")
    alike = {}
    for at, value in state.ram.items():
        if value != reach.FACTS.get(at, reach.ALL):
            alike.setdefault(value, []).append(at)
    return " ".join(words + [f"{spans(cells)}:{{{reach.text(value)}}}" for value, cells in alike.items()])


out, wanted = sys.argv[1], [place(int(text, 16)) if False else int(text, 16) for text in sys.argv[2:]]
walk = reach.walk()
# A routine that is only jumped to has no context of its own yet.
have = {key[0] for key in walk.contexts}
for at in [reach.offset(7, address) for address in wanted if address >= 0xC000]:
    if at not in have:
        states = [state for (_, there, _), state in walk.states.items() if there == at]
        if states:
            joined = states[0]
            for state in states[1:]:
                joined = joined.join(state)
            walk.limit += 600
            walk.run([(at, joined)])
ends = {}
for number, at, _ in walk.states:
    if reach.instruction(at).name == "RTS":
        ends.setdefault(number, set()).add(show(at))
found = {}
for key, number in walk.contexts.items():
    found.setdefault(key[0], []).append(number)
with open(out, "w") as f:
    for at, numbers in sorted(found.items()):
        if wanted and (at & 0x3FFF | (0xC000 if at >> 14 == 7 else 0x8000)) not in wanted:
            continue
        entry, writes, exits = None, set(), {}
        for number in numbers:
            state = walk.states[number, at, 0]
            entry = entry.join(state) if entry else state
            writes |= walk.writes[number]
            for kind, state in walk.exits.get(number, {}).items():
                exits[kind] = exits[kind].join(state) if kind in exits else state
        registers = "".join(name for name in "axy" if name in writes)
        cells = {cell for cell in writes if isinstance(cell, int)}
        print(f"{show(at)} {reach.S.routine(at)}: {len(numbers)} contexts\n  registers changed: {registers or 'none'}\n  writes {spans(cells)}\n  with facts: {spans(cells & set(reach.FACTS))}\n  RTS at {' '.join(sorted(set().union(*(ends.get(number, set()) for number in numbers))))}\n  entry {says(entry)}", file=f)
        for kind, state in sorted(exits.items(), key=str):
            print(f"  exit {kind}: {says(state)}", file=f)
print("complete:", not walk.work)
