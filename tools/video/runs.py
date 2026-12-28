"""What our own runs hold: the records that `render` writes, and the level's background put together from them.

    python runs.py map        makes $VIDEO/map.npz from all of $VIDEO/runs

A record's RAM is what the game had when VBlank began, so the picture of RAM record f is in record f+1. All coordinates are NES pixels; the level's x is screen*256+scroll.
"""
import collections, glob, os, sys
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np

VIDEO = os.environ.get("VIDEO", os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))) + "/wt/video/v/")
RECORD = 61440 + 2048 + 2048 + 32 + 256
BITS = np.unpackbits(np.arange(256, dtype=np.uint8)[:, None], axis=1)


class Run:
    def __init__(self, path):
        self.name = os.path.basename(path)
        self.a = np.memmap(path + ".frames", np.uint8, "r").reshape(-1, RECORD)
        raw = np.fromfile(path + ".chr", np.uint8).reshape(-1, 8196)
        self.when = raw[:, :4].copy().view("<u4")[:, 0]
        self.chr = [tiles(c) for c in raw[:, 4:]]

    def __len__(self): return len(self.a)
    def pixels(self, f): return self.a[f, :61440].reshape(240, 256)
    def ram(self, f): return self.a[f, 61440:63488]
    def vram(self, f): return self.a[f, 63488:65536]
    def palette(self, f): return self.a[f, 65536:65568]
    def oam(self, f): return self.a[f, 65568:]
    def tiles(self, f): return self.chr[np.searchsorted(self.when, f, "right") - 1]

    def background(self, f):
        """Both nametables side by side, 240 x 512, as indexes into the palette (0 to 15)."""
        v, chars = self.vram(f).reshape(2, 1024), self.tiles(f)
        table = 256 if self.ram(f - 1)[0xFF] & 0x10 else 0
        out = []
        for page in v:
            attr = page[960:].reshape(8, 8)
            big = np.repeat(np.repeat(attr, 4, 0), 4, 1)[:30]
            r, c = np.mgrid[:30, :32]
            pal = big >> ((r & 2) * 2 + (c & 2)) & 3
            px = chars[table + page[:960].reshape(30, 32).astype(int)]
            px = np.where(px > 0, px + 4 * pal[:, :, None, None], 0)
            out.append(px.transpose(0, 2, 1, 3).reshape(240, 256))
        return np.concatenate(out, 1).astype(np.uint8)

    def level(self, f):
        """Whether RAM record f is plain play in level 1."""
        r = self.ram(f)
        return r[0x18] == 5 and r[0x2C] == 4 and r[0x30] == 0 and r[0x3B] == 0 and r[0x1C] == 0

    def scroll(self, f):
        r = self.ram(f)
        return int(r[0x64]) * 256 + int(r[0x65])


def tiles(c):
    p = BITS[c.reshape(512, 2, 8)]
    return p[:, 0] + 2 * p[:, 1]


def runs():
    return [Run(p[:-7]) for p in sorted(glob.glob(VIDEO + "runs/*.frames"))]


def build():
    """Each 16x16 block of the level with all looks that it had in any run, the look that it had first in front."""
    weight = np.random.default_rng(1).integers(1, 2**62, 256, dtype=np.uint64)
    seen, first = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    look = {}
    for run in runs():
        if run.name == "demos": continue
        touched, hashes = set(), None
        for f in range(1, len(run) - 1):
            if not run.level(f): continue
            x, nt = run.scroll(f), run.background(f + 1)
            lo, hi = (x + 15) // 16, (x + 256) // 16
            cols = np.arange(lo, hi)
            blocks = nt.reshape(15, 16, 32, 16).transpose(0, 2, 1, 3)[:, cols % 32]
            h = (blocks.reshape(15, len(cols), 256).astype(np.uint64) * weight).sum(-1)
            for r in range(15):
                for i, c in enumerate(cols):
                    key = (int(c), r)
                    v = int(h[r, i])
                    seen[key][v] += 1
                    if v not in look: look[v] = blocks[r, i].copy()
                    if (key) not in touched:
                        touched.add(key); first[key][v] += 1
        print(run.name, len(look), flush=True)
    width = max(k[0] for k in seen) + 1
    most = max(len(v) for v in seen.values())
    ids = {v: i for i, v in enumerate(look)}
    table = np.full((width, 15, most), -1, np.int32); counts = np.zeros((width, 15, most), np.int32)
    for (c, r), v in seen.items():
        top = first[c, r].most_common(1)[0][0]
        order = [top] + [h for h, _ in v.most_common() if h != top]
        table[c, r, :len(order)] = [ids[h] for h in order]; counts[c, r, :len(order)] = [v[h] for h in order]
    np.savez_compressed(VIDEO + "map.npz", looks=np.array(list(look.values())), table=table, counts=counts)
    print("blocks", table.shape, "looks", len(look), "blocks with more than one look", (table[:, :, 1] >= 0).sum())


if __name__ == "__main__" and sys.argv[1:] == ["map"]:
    build()
