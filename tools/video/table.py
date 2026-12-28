"""Puts all measurements together: python table.py FIRST LAST OUT.tsv

Reads scroll.txt (all of scroll.py's output) and sprites.json (all of measure.py's) in $VIDEO. The columns are explained in docs/video-trace.md.
"""
import json, sys
from multiprocessing import Pool
import numpy as np
from compare import *
from measure import Scene

# The recording leaves out two console frames in a row, right before each of these video frames. Seen as a jump of the scroll by 3 where the player runs; those in SILENT fall on
# still pictures and are set between their neighbours, right to within 2 frames.
CUTS = [476, 1224, 1972, 2720, 3468, 4216, 4964, 5712, 6460, 7206, 7954, 8702, 9450, 10198, 10946, 11692, 12440, 13188, 13936, 14684]
SILENT = [1972, 2720, 5712, 6460, 7206, 10946, 11692, 14684]
SHOTS = {30, 31, 32, 33, 34, 35, 36, 37, 71}


def console(i):
    """Console frames since the one that video frame 0 shows."""
    return i + 2 * sum(i >= c for c in CUTS)


def kind(video, i):
    """Black, title, stage (the black screen with the score), or other."""
    y = video.y(i)[2:238, 16:304]
    lit = int((y > 40).sum())
    if lit < 40: return "black"
    if lit > 10000 and (y[60:110, 40:260] > 40).mean() > .1 and (y[214:236] > 40).mean() < .12: return "title" if (y[126:226, 60:250] > 100).mean() > .08 else "other"
    if lit < 2500 and (y[36:112] > 40).sum() < 700: return "text"
    return "other"


def one(job):
    global S, M
    i, r = job
    try: S
    except NameError: S = Scene(); M = Model()
    if r is None:
        return [i, console(i), kind(S.video, i)] + [""] * 17
    q, worst, at, rms, *_ = M.judge(S.video, i, composite(S, r))
    out = {k: [] for k in ("shot", "enemy shot", "enemy", "item", "blast")}; player = None
    for s in r["sprites"]:
        if s["seen"] < 9 or s["gain"] < .6: continue
        mark = "a" if .8 <= s["gain"] <= 1.25 and s["seen"] >= .7 * s["size"] else "b" if s["seen"] >= .4 * s["size"] else "c"
        who = s["who"]; text = "%d/%02x@%d,%d%s" % (s["code"], s["attr"], s["x"], s["y"], mark)
        if "P" in who and s["seen"] > 100 and (player is None or mark < player[1]): player = (s, mark); continue
        if s["x"] > 250 or s["x"] < 0: mark = "c"
        if s["code"] in SHOTS: out["enemy shot" if "E01" in who else "shot"].append(text)
        elif who == ["P"]: continue
        elif s["code"] in (47, 48, 49, 50, 51, 52, 77): out["item"].append(text)
        elif 53 <= s["code"] <= 58: out["blast"].append(text)
        else: out["enemy"].append(text)
    p, mark = player or (None, "")
    lives = sum(hud_medal(S, i, k) for k in range(4))
    return [i, console(i), "play", r["x"] >> 8, r["x"] & 255, "ABC"[r["palette"]] if r["palette"] >= 0 else "-", q] + (
        [p["code"], "%02x" % p["attr"], p["x"], p["y"], mark] if p else ["", "", "", "", ""]) + [lives] + [" ".join(v) for v in out.values()] + [
        " ".join("%d,%d:%d" % tuple(b[:3]) for b in r["blocks"]), "%.2f" % rms, "%.2f@%d,%d" % (worst, at[1], at[0])]


def hud_medal(scene, i, k):
    """Whether medal k is there: its bright and dark parts correlate with what the video shows."""
    hud = np.load(VIDEO + "hud.npy")[24:33, 16 + 12 * k:24 + 12 * k]; on = hud >= 0
    a, b = scene.luma[hud[on]], np.clip(scene.video.nes(i)[24:33, 16 + 12 * k:24 + 12 * k][on], 0, 255)
    return bool(np.corrcoef(a, b)[0, 1] > .6) if b.std() > 1 else False


HEAD = "video console kind screen pixel palette phase player attr x y mark lives shots enemy_shots enemies items blasts blocks rms worst".split()


def main():
    first, last = int(sys.argv[1]), int(sys.argv[2])
    found = {r["frame"]: r for r in map(json.loads, open(VIDEO + "sprites.json")) if r["rest"] < 14 and r["wrong"] < 6000}
    with Pool(10) as pool, open(sys.argv[3], "w") as out:
        print(*HEAD, sep="\t", file=out)
        for row in pool.imap(one, [(i, found.get(i)) for i in range(first, last)], 8):
            row = row[:len(HEAD)] + [""] * (len(HEAD) - len(row)); print(*row, sep="\t", file=out)


if __name__ == "__main__":
    main()
