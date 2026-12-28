"""Leaves out one fact of table.set after the other and lets `contra table --shake` say what else breaks then.

A WHAT-IF by chance, no proof: a fact without which nothing breaks may still be needed. With a byte's fact go all pairs and all facts of rest.set that name it.

    python3 without.py CONTRA SEEDS [TRIALS [JOBS [FROM]]]      run it in the folder that has nes-contra-us. FROM: the fact to begin with, as the table names it.
    0039+00DF+0091 as FROM leaves out these bytes together, and does nothing else
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
contra, seeds, trials, jobs, begin = [*sys.argv[1:], *["", "", "40000", "5", ""][len(sys.argv) - 1:]]


def names(line, cells):
    """Whether a line speaks of one of these bytes."""
    words = line.split("#")[0].split()
    if not words or words[0] in ("set", "relation", "span-map", "still"):
        return False
    # Behind `unless` too: a pair whose condition may be anything says another thing.
    for word in words[1:]:
        found = re.match(r"([0-9A-Fa-f]{4})(?:-([0-9A-Fa-f]{4}))?(?:=|$)", word)
        if found and any(int(found[1], 16) <= cell <= int(found[2] or found[1], 16) for cell in cells):
            return True
    return False


def run(what, cells, only=None):
    global begin
    if begin and not what.startswith(begin):
        return
    begin = ""
    with tempfile.TemporaryDirectory() as folder:
        files = []
        for name in ("table.set", "rest.set"):
            lines = (HERE / name).read_text().splitlines()
            keep = [line for line in lines if not (line in only if only else names(line, cells))]
            files.append(Path(folder) / name)
            files[-1].write_text("\n".join(keep) + "\n")
        done = subprocess.run(
            [contra, "table", HERE / "t1.claim", files[0], seeds, "--rest", files[1], "--shake", trials, "--jobs", jobs, "--no-shrink"], capture_output=True, text=True)
        lines = done.stdout.splitlines()
        start = next((i for i, line in enumerate(lines) if "made-up states from" in line), None)
        # Recorded play can't break a table with fewer facts, and a run that made no states says nothing.
        if done.returncode or start is None:
            sys.exit(f"without {what}: contra ended with {done.returncode}\n{done.stdout[-2000:]}{done.stderr}")
        print(f"## without {what}", *lines[start + 1:], done.stderr.strip(), sep="\n", flush=True)


if "+" in begin:
    what, begin = begin, ""
    run(what, [int(cell, 16) for cell in what.split("+")])
    sys.exit()
run("nothing", [], only=["-"])
lines = (HERE / "table.set").read_text().splitlines()
for line in lines:
    words = line.split()
    if words[:1] == ["fact"]:
        low, _, high = words[1].split("=")[0].partition("-")
        run(words[1], range(int(low, 16), int(high or low, 16) + 1))
slots = [line for line in lines if re.match(r"pair 05[23]", line)]
rest = (HERE / "rest.set").read_text().splitlines()
for line in [line for line in lines if line.startswith("pair") and line not in slots] + [slots]:
    only = line if isinstance(line, list) else [line]
    cells = [words.split()[1:3] for words in only]
    only = only + [other for other in rest if other.split()[1:3] in cells]
    run(" ".join(only[0].split()[:3]) + (" to the last slot" if len(cells) > 1 else ""), [], only)
