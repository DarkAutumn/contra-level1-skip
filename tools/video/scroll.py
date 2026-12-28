"""Scroll and palette step of each frame of play in level 1: python scroll.py FIRST LAST OUT [VIDEO.yuv]. One line a frame: frame, x, palette (0: A, 1: B, 2: C), error of the best and the next x,
errors of the three palettes over the pixels where they differ."""
import sys
import os
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np
from picture import *
from calibrate import PALETTES

BLOCK = slice(24, 236)


class Level:
    def __init__(self):
        self.base = np.roll(np.load(VIDEO + "base.npy"), 16, 0)
        self.luma = np.load(VIDEO + "color.npy")[:, 0].astype(np.float32)
        self.image = [self.luma[p][self.base] for p in PALETTES]

    def set(self, x): return 4 if x >= 2816 else 0

    def error(self, u, x, p):
        return np.minimum(np.abs(u[BLOCK, 4:248] - self.image[p + self.set(x)][BLOCK, x + 4:x + 248]), 40)

    def find(self, u, near=None):
        if near is None:
            few = u[24:236:4, 8:248:4]
            e = [np.minimum(np.abs(few - self.image[self.set(x)][24:236:4, x + 8:x + 248:4]), 40).mean() for x in range(3073)]
            near = int(np.argmin(e))
        xs = [x for x in range(near - 4, near + 5) if 0 <= x <= 3072]
        e = [self.error(u, x, 0).mean() for x in xs]
        order = np.argsort(e); x = xs[order[0]]
        s = self.set(x)
        a, b, c = (self.image[s + p][BLOCK, x + 4:x + 248] for p in range(3))
        # Only where both others differ from it can a palette be told. Sprites are few; the median ignores them.
        w = u[BLOCK, 4:248]; out = []
        m = (np.abs(a - b) > 25) | (np.abs(a - c) > 25) | (np.abs(b - c) > 25)
        if m.sum() < 30: out = [0, 0, 0]
        else: out = [np.minimum(np.abs(w[m] - q[m]), 60).mean() for q in (a, b, c)]
        return x, int(np.argmin(out)) if m.sum() >= 30 else -1, e[order[0]], e[order[1]], out, int(m.sum())


if __name__ == "__main__":
    video, level, x = Video(*sys.argv[4:]), Level(), None
    with open(sys.argv[3], "w") as out:
        for i in range(int(sys.argv[1]), int(sys.argv[2])):
            u = video.nes(i)
            r = level.find(u, x)
            x = r[0] if r[2] < 12 else None
            if x is None and r[2] >= 12:
                r = level.find(u); x = r[0] if r[2] < 12 else None
            print(i, r[0], r[1], "%.1f %.1f" % (r[2], r[3]), *("%.1f" % e for e in r[4]), r[5], file=out)
