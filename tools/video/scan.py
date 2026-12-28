"""Looks through $VIDEO/trace.tsv for whatever doesn't go on evenly: python scan.py

Frames lost by the recording (the scroll jumps), pictures on which nothing moved though something should, and slips of the palette's clock, which steps when $1A & 7 = 5.
"""
import csv
from picture import VIDEO

GAMES = {1: (250, 2339), 2: (3012, 6444), 3: (7124, 10350), 4: (11846, 14460)}


def things(t): return sorted(o[:-1] for k in ("enemies", "items") for o in t[k].split() if o[-1] != "c")


def main():
    table = list(csv.DictReader(open(VIDEO + "trace.tsv"), delimiter="\t"))
    for game, (a, b) in GAMES.items():
        rows = [t for t in table[a:b] if t["kind"] == "play"]; print("game", game, len(rows), "frames")
        for p, t in zip(rows, rows[1:]):
            step = (int(t["screen"]) - int(p["screen"])) * 256 + int(t["pixel"]) - int(p["pixel"])
            if step not in (0, 1): print("  frame", t["video"], "scroll", step)
            if step == 0 and t["player"] and things(t) and things(p) == things(t) and all(p[k] == t[k] for k in ("player", "attr", "x", "y")): print("  frame", t["video"], "nothing moved", things(t))
        seen = [(int(t["console"]), t["palette"] == "A", t["video"]) for t in rows if t["palette"] in "ABC"]
        fit = lambda o: [v for c, first, v in seen if ((c + o) // 8 % 2 == 0) != first]
        best = min(range(16), key=lambda o: len(fit(o))); print("  palette clock:", len(seen) - len(fit(best)), "of", len(seen), "agree with steps at console % 8 =", -best % 8, "; not:", *fit(best)[:40])


main()
