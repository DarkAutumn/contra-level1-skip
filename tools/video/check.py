"""How good the measurements are: films a run of our own core whose RAM is known, measures it like the recording, and compares.

    python check.py film RUN A B OUT.yuv        records A to B of $VIDEO/RUN.frames through the model of `compare.py`, with the errors of real frames as noise
    python check.py score RUN A SPRITES.json    after scroll.py and measure.py

Video frame k of the film shows record A+k, which was drawn from RAM record A+k-1.
"""
import collections, json, sys
import compare
from compare import *
from runs import Run


def noise(count=60):
    from measure import Scene
    scene, model = Scene(), Model(); out = []
    good = [r for r in map(json.loads, open(VIDEO + "sprites4.json")) if r["rest"] < 9 and r["frame"] > 12000]
    for r in good[::len(good) // (count * 2) | 1]:
        q, worst, _, _, _, e, _ = model.judge(scene.video, r["frame"], composite(scene, r))
        if worst < 3: out.append((q, -e))
    return out


def film(name, a, b, path):
    run, model, errors, rng = Run(VIDEO + name), Model(), noise(), np.random.default_rng(3)
    with open(path, "wb") as out:
        for k in range(b - a):
            y = np.full((240, 320), 1, np.float32)
            same = [e for q, e in errors if q == k % 2]
            y[2:238, 16 + XS] = model.predict(run.pixels(a + k), k % 2) + same[rng.integers(len(same))]
            out.write(np.clip(np.round(y), 0, 255).astype(np.uint8).tobytes() + bytes([128]) * 38400)


def score(name, a, path):
    run = Run(VIDEO + name); tally = collections.Counter(); wrong = []
    from sprites import Library
    lib = Library(run.tiles(1000), run.palette(1000), None)
    def look(code, attr, x, y):
        """What is drawn and where. The recoil of a sprite in one piece is the same as the sprite a pixel lower."""
        im = lib.image(code, attr)
        return None if im is None else (im[0] + y, im[1] + x, im[2].tobytes())
    for line in open(path):
        r = json.loads(line); f = a + r["frame"] - 1; ram = run.ram(f)
        tally[" frames"] += 1; tally[" scroll right"] += r["x"] == run.scroll(f)
        true = []
        for s in range(26):
            code, attr, y, x = (int(ram[at + s]) for at in (0x300, 0x34E, 0x31A, 0x334))
            if code and code != 1 and s != 1 and 6 <= x <= 246 and 24 <= y < 230: true.append((s, code, attr, x, y))
        found = [q for q in r["sprites"] if q["seen"] >= 9 and q["gain"] > .6]; used = set()
        for s, code, attr, x, y in true:
            kind = "player" if s == 0 else "player's shot" if s < 10 else "enemy shot" if ram[0x528 + s - 10] == 1 else "explosion" if 53 <= code <= 58 else "enemy or item"
            near = [(abs(q["x"] - x) + abs(q["y"] - y), k) for k, q in enumerate(found) if k not in used and abs(q["x"] - x) < 8 and abs(q["y"] - y) < 8
                    and (q["code"] in (30, 31, 32, 33, 34, 35, 36, 37, 71)) == (kind in ("player's shot", "enemy shot"))]
            tally[kind] += 1
            if not near: tally[kind + ": missed"] += 1; wrong.append((r["frame"], "missed", code, attr, x, y)); continue
            d, k = min(near); used.add(k); q = found[k]
            same = look(q["code"], q["attr"], q["x"], q["y"]) == look(code, attr & ~32, x, y)
            tally[kind + ": place exact"] += d == 0 or same; tally[kind + ": place within 1"] += d <= 1; tally[kind + ": drawn exactly so"] += same
            if not same: wrong.append((r["frame"], kind, (code, attr, x, y), (q["code"], q["attr"], q["x"], q["y"], q["gain"])))
        extra = [q for k, q in enumerate(found) if k not in used and 6 <= q["x"] <= 246 and 24 <= q["y"] < 230]
        tally["found but not there"] += len(extra)
        for q in extra: wrong.append((r["frame"], "extra", q["code"], q["attr"], q["x"], q["y"], q["gain"], q["seen"]))
    for k in sorted(tally): print("%-36s %d" % (k, tally[k]))
    print(wrong[:40])


if __name__ == "__main__":
    if sys.argv[1] == "film": film(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5])
    else: score(sys.argv[2], int(sys.argv[3]), sys.argv[4])
