"""Decides whether a video frame shows a given picture of the console.

The capture is of the composite signal, so the brightness of a pixel depends on the colors of its neighbors and on the phase of the color carrier, which moves by a third of a turn per
line, by two thirds per pixel, and by two thirds or one third from frame to frame. `Model` predicts the brightness (236 x 286: NES rows 4 to 239, video columns 17 to 302) for each of the
three phases, with weights fitted to game 4. A picture's score is the worst 16x16 square's error against what noise makes there; see `judge`. Nothing can be said about NES rows 0 to 3 and columns 0 and 251 to 255.

    python compare.py fit                       writes $VIDEO/model.npz (needs sprites4.json from measure.py)
    python compare.py check RUN SHIFT A B       compares video frames A to B with records i-SHIFT of $VIDEO/RUN.frames
"""
import json, sys
import os
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np
from picture import *

H = 6
XS = np.arange(1, 287)
COLUMN = np.floor((np.arange(288) + .5) / SCALE).astype(int)[XS]
ROWS = np.arange(4, 240)[:, None]


def classes(phase):
    return ((2 * COLUMN[None, :] + ROWS + phase) % 3) * 8 + (XS % 8)[None, :]


def features(colors, table):
    f, out = table[colors], []
    for dr in (-1, 0, 1):
        g = f[np.clip(np.arange(4, 240) + dr, 0, 239)]
        out += [g[:, np.clip(COLUMN + j, 0, 255)] for j in range(-H, H + 1)]
    out.append(np.ones(out[0].shape[:2] + (1,), np.float32))
    return np.concatenate(out, -1)


def squares(a, size=16):
    """Mean over size x size squares, each half a square from the next."""
    c = np.zeros((a.shape[0] + 1, a.shape[1] + 1)); c[1:, 1:] = a.cumsum(0).cumsum(1)
    r, k = np.arange(0, a.shape[0] - size + 1, size // 2), np.arange(0, a.shape[1] - size + 1, size // 2)
    return (c[np.ix_(r + size, k + size)] - c[np.ix_(r, k + size)] - c[np.ix_(r + size, k)] + c[np.ix_(r, k)]) / size ** 2


class Model:
    def __init__(self):
        d = np.load(VIDEO + "model.npz")
        self.table, self.weights, self.noise = d["table"], d["weights"], d["noise"]

    def predict(self, colors, phase, f=None):
        if f is None: f = features(colors, self.table)
        return np.einsum("rxk,rxk->rx", f, self.weights[classes(phase)])

    def scores(self, e, p, size=16):
        contrast = squares(p * p, size) - squares(p, size) ** 2
        return np.sqrt(squares(e * e, size) / (self.noise[0] + self.noise[1] * np.maximum(contrast, 0)))

    def judge(self, video, i, colors, phase=None):
        """(phase, worst square's score, its (row, column) in NES pixels, rms, the scores of all squares, the errors, the prediction)"""
        f = features(colors, self.table); y = video.y(i)[2:238, 16 + XS].astype(np.float32)
        best = None
        for q in range(3) if phase is None else [phase]:
            p = self.predict(colors, q, f); e = p - y
            if best is None or (e * e).sum() < (best[1] ** 2).sum(): best = q, e, p
        q, e, p = best
        s = self.scores(e, p)
        r, c = np.unravel_index(int(s.argmax()), s.shape)
        return q, float(s.max()), (4 + 8 * int(r), int(COLUMN[8 * c])), float(np.sqrt((e * e).mean())), s, e, p


def composite(scene, r, skip=()):
    """The colors that measure.py's result stands for."""
    u = scene.video.nes(r["frame"]); back, _ = scene.background(u, r["x"], r["palette"]); back = back.astype(int)
    for q in r["sprites"][::-1]:
        if q["seen"] < 9 or q["who"] == ["B"] and q["gain"] < .6 or q["x"] > 250: continue
        paste(back, scene.library.image(q["code"], q["attr"]), q["x"], q["y"])
    hud = np.load(VIDEO + "hud.npy")
    for k in range(2):
        part = hud[:, 16 + 12 * k:24 + 12 * k]; back[:, 16 + 12 * k:24 + 12 * k] = np.where(part >= 0, part, back[:, 16 + 12 * k:24 + 12 * k])
    return back


def paste(back, image, x, y):
    y0, x0, c = image
    Y, X = y + y0, x + x0
    a, b = max(Y, 0), max(X, 0); e, f = min(Y + c.shape[0], 240), min(X + c.shape[1], 256)
    if e <= a or f <= b: return
    part, area = c[a - Y:e - Y, b - X:f - X], back[a:e, b:f]
    area[part >= 0] = part[part >= 0]


def fit():
    from measure import Scene
    scene = Scene(); table = np.load(VIDEO + "color.npy").astype(np.float32)
    # Chroma of the colors that only sprites have, from a standard palette, scaled like the others.
    for c, uv in {0x00: (0, 0), 0x12: (62, -14), 0x36: (-5, 14), 0x37: (-16, 7), 0x20: (0, 0)}.items(): table[c, 1:] = uv
    results = [json.loads(l) for l in open(VIDEO + "sprites4.json")]
    results = [r for r in results if r["frame"] > 11990 and r["rest"] < 9 and r["wrong"] < 60]
    train = results[::19]; test = results[7::97]
    pages = [(r["frame"], composite(scene, r)) for r in train]
    n = features(pages[0][1], table).shape[2]
    A, B = np.zeros((24, n, n)), np.zeros((24, n))
    for turn in range(2):
        A[:] = 0; B[:] = 0
        for i, colors in pages:
            f = features(colors, table); y = scene.video.y(i)[2:238, 16 + XS].astype(np.float64); c = classes(i % 2)
            if turn: ok = np.abs(np.einsum("rxk,rxk->rx", f, W[c]) - y) < 45
            else: ok = np.ones(y.shape, bool)
            for k in range(24):
                m = ok & (c == k); a = f[m].astype(np.float64); A[k] += a.T @ a; B[k] += a.T @ y[m]
        W = np.array([np.linalg.solve(A[k] + 3e2 * np.eye(n), B[k]) for k in range(24)]).astype(np.float32)
        print("turn", turn, "frames", len(pages), flush=True)
    a, b = [], []
    for i, colors in pages[::4]:
        p = np.einsum("rxk,rxk->rx", features(colors, table), W[classes(i % 2)]); e = p - scene.video.y(i)[2:238, 16 + XS]
        a.append((squares(p * p) - squares(p) ** 2).ravel()); b.append(squares(e * e).ravel())
    a, b = np.concatenate(a), np.concatenate(b); keep = b < np.quantile(b, .99)
    noise = np.linalg.lstsq(np.c_[np.ones(keep.sum()), a[keep]], b[keep], rcond=None)[0]; noise = np.maximum(noise, [1.5, 0])
    np.savez(VIDEO + "model.npz", table=table, weights=W, noise=noise); print("noise", noise)
    model = Model()
    for r in test:
        q, worst, where, rms, *_ = model.judge(scene.video, r["frame"], composite(scene, r))
        print(r["frame"], "phase", q, "worst %.2f at %s rms %.2f" % (worst, where, rms))


if __name__ == "__main__":
    if sys.argv[1] == "fit": fit()
    else:
        from runs import Run
        run, shift = Run(VIDEO + sys.argv[2]), int(sys.argv[3]); model, video = Model(), Video()
        for i in range(int(sys.argv[4]), int(sys.argv[5])):
            print(i, i - shift, "phase %d worst %.2f at %s rms %.2f" % model.judge(video, i, run.pixels(i - shift))[:4])
