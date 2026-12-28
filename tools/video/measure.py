"""Finds the background's changed blocks and all sprites in a frame of play in level 1, by drawing them.

    python measure.py FIRST LAST SCROLL OUT [VIDEO.yuv]     SCROLL is the table that scroll.py wrote; OUT gets one JSON object a line

A sprite's `x`, `y`, `code` and `attr` are the bytes that the game has in $0334, $031A, $0300 and $034E for it (bit 3 of `attr` is the recoil of a shot). `gain` is the part of the squared error that the sprite explains where it covers the background: 1 is perfect. `rest` is the mean error of the whole picture afterwards.
"""
import json, pickle, sys
from multiprocessing import Pool
import numpy as np
from scipy import fft
from picture import *
from calibrate import PALETTES
from runs import Run
from sprites import Library

SIZE = (320, 384)
GUESS = {0x00: 100, 0x37: 205, 0x12: 60, 0x36: 190, 0x20: 241, 0x26: 144, 0x16: 64, 0x0F: 2}


class Scene:
    def __init__(self, path=None):
        self.video = Video(path) if path else Video()
        color = np.load(VIDEO + "color.npy")
        for c, v in GUESS.items():
            if color[c, 0] == 0: color[c, 0] = v
        self.luma = color[:, 0].astype(np.float32)
        m = np.load(VIDEO + "map.npz"); self.table, self.looks = m["table"], m["looks"]
        self.base = np.load(VIDEO + "base.npy")
        run = Run(VIDEO + "runs/p1")
        self.library = Library(run.tiles(1000), run.palette(1000), None)
        use = pickle.load(open(VIDEO + "use.pkl", "rb"))
        kinds = {}
        for (kind, code, attr), n in use.items():
            if n < 3 or code == 1: continue
            # The recoil of a shot moves only a part of the player or sniper down.
            for a in (attr, attr | 8) if kind in ("P", "E06") else (attr,):
                self.add(kinds, kind, code, a)
        self.templates = [(im, code, attr, sorted(k)) for im, code, attr, k in kinds.values()]
        self.size = np.array([(t[0][2] >= 0).sum() for t in self.templates])
        self.tall, self.wide = (max(t[0][2].shape[k] for t in self.templates) for k in (0, 1))
        self.small = tuple(fft.next_fast_len(3 * n) for n in (self.tall, self.wide))
        self.f = {}
        for size in (SIZE, self.small):
            f = [[], [], []]
            for (y0, x0, c), *_ in self.templates:
                on = c >= 0; s = np.where(on, self.luma[c], 0)
                for k, a in enumerate((on, s, s * s)): f[k].append(np.conj(fft.rfft2(a.astype(np.float32), size)))
            self.f[size] = [np.array(a) for a in f]

    def add(self, kinds, kind, code, attr):
        im = self.library.image(code, attr)
        if im is not None and (im[2] >= 0).sum():
            # Sprites that look alike are one template.
            kinds.setdefault((im[0], im[1], im[2].tobytes()), [im, code, attr, set()])[3].add(kind)

    def background(self, u, x, p):
        """Colors, and the blocks that don't look as they did at first: (column, row, look)."""
        pal = PALETTES[max(p, 0) + (4 if x >= 2816 else 0)]
        lo = x // 16; wide = self.base[:, lo * 16:lo * 16 + 272].copy(); changed = []
        for c in range(lo, min(lo + 17, len(self.table))):
            for r in range(15):
                ids = self.table[c, r]
                if ids[1] < 0 or r == 14: continue
                left, right = max(c * 16 - x, 0), min(c * 16 - x + 16, 252)
                if right <= left: continue
                seen = u[r * 16 + 16:r * 16 + 32, left:right]
                e = [np.minimum(np.abs(self.luma[pal[self.looks[k]]][:, left - c * 16 + x:right - c * 16 + x] - seen), 60).mean() for k in ids[ids >= 0]]
                k = int(np.argmin(e))
                if k and e[k] < e[0] - 2:
                    wide[r * 16:r * 16 + 16, (c - lo) * 16:(c - lo) * 16 + 16] = self.looks[ids[k]]
                    changed.append((c, r, k, round(float(e[k]), 1)))
        off = x - lo * 16
        return pal[np.roll(wide[:, off:off + 256], 16, 0)], changed

    def sprites(self, u, back, most=24):
        """Greedy: always the sprite that explains the most."""
        weight = np.ones_like(u); weight[:16] = 0; weight[:, 252:] = 0; weight[16:37, 8:64] = 0
        ys, xs = np.zeros(len(self.templates), int), np.zeros(len(self.templates), int)
        for k, t in enumerate(self.templates): ys[k], xs[k] = t[0][0], t[0][1]
        u = np.clip(u, -10, 255); found, bg = [], self.luma[back]
        def scores(size, y, x):
            """How much each template explains with its corner at (y, x) of the picture and on: the whole or a small window."""
            a, b, c, d = max(y, 0), min(y + size[0], 240), max(x, 0), min(x + size[1], 256)
            def spectrum(part):
                pad = np.zeros(size, np.float32); pad[a - y:b - y, c - x:d - x] = part
                return fft.rfft2(pad)
            w, g, v = weight[a:b, c:d], bg[a:b, c:d], u[a:b, c:d]; f = self.f[size]
            total = f[0] * spectrum(w * (g * g - 2 * v * g)) + f[1] * spectrum(2 * w * v) - f[2] * spectrum(w)
            return fft.irfft2(total, size)
        score = scores(SIZE, -32, -32)
        for _ in range(most):
            best = score.reshape(len(score), -1).max(1)
            # A small sprite inside of a big one never explains as much, so the best score decides.
            order = np.argsort(-best)[:6]; done = False
            for k in order:
                if best[k] < 45000: break
                yy, xx = np.unravel_index(int(score[k].argmax()), SIZE)
                if yy >= 272 or xx >= 300: continue
                (y0, x0, c), code, attr, who = self.templates[k]
                top, left = yy - 32, xx - 32
                Y0, X0 = max(top, 0), max(left, 0); Y1, X1 = min(top + c.shape[0], 240), min(left + c.shape[1], 256)
                if Y1 <= Y0 or X1 <= X0: continue
                part = c[Y0 - top:Y1 - top, X0 - left:X1 - left]
                w = (part >= 0) & (weight[Y0:Y1, X0:X1] > 0); s = self.luma[part]
                b, v = bg[Y0:Y1, X0:X1], u[Y0:Y1, X0:X1]
                possible = ((s - b)[w] ** 2).sum(); rest = ((s - v)[w] ** 2).sum()
                gain = best[k] / max(possible, 1)
                if gain < 0.45: continue
                others = [(self.templates[j][1], self.templates[j][2], round(float(best[j] / best[k]), 2)) for j in np.argsort(-best)[:8] if j != k
                          and abs(np.unravel_index(int(score[j].argmax()), SIZE)[0] - yy) < 30 and abs(np.unravel_index(int(score[j].argmax()), SIZE)[1] - xx) < 30][:2]
                found.append(dict(code=code, attr=attr, x=int(left - x0), y=int(top - y0), who=who, gain=round(float(gain), 2), score=int(best[k]),
                                  seen=int(w.sum()), size=int(self.size[k]), error=round(float((rest / max(w.sum(), 1)) ** .5), 1), next=others))
                area = back[Y0:Y1, X0:X1]; area[w] = part[w]; weight[Y0:Y1, X0:X1][w] = 0
                bg = self.luma[back]; done = True
                # Only corners from which a template reaches the changed area have a new score.
                Y, X = max(Y0 - self.tall + 1, -32), max(X0 - self.wide + 1, -32)
                new = scores(self.small, Y, X)[:, :min(Y1, 272 - 32) - Y, :min(X1, 300 - 32) - X]
                score[:, Y + 32:Y + 32 + new.shape[1], X + 32:X + 32 + new.shape[2]] = new
                break
            if not done: break
        return found

    def frame(self, i, x, p):
        u = self.video.nes(i)
        back, changed = self.background(u, x, p)
        found = self.sprites(u, back)
        y = blurred(self.luma[back]); e = np.abs(y - self.video.y(i))[8:236, 18:302]
        e[8:29, 6:58] = 0
        big = e > 60
        return dict(frame=i, x=x, palette=p, blocks=changed, sprites=found, rest=round(float(e.mean()), 2), wrong=int(big.sum()))


def work(job):
    global scene
    try: scene
    except NameError: scene = Scene(job[3])
    return scene.frame(*job[:3])


def main():
    first, last = int(sys.argv[1]), int(sys.argv[2])
    table = {int(l.split()[0]): (int(l.split()[1]), int(l.split()[2])) for l in open(sys.argv[3])}
    path = sys.argv[5] if len(sys.argv) > 5 else None
    jobs = [(i, *table[i], path) for i in range(first, last) if i in table]
    with Pool(10) as pool, open(sys.argv[4], "w") as out:
        for r in pool.imap(work, jobs, 4): print(json.dumps(r), file=out)


if __name__ == "__main__":
    main()
