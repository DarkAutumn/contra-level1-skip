"""The game's sprites: which 8x16 tiles each sprite code is made of, read from the ROM at run time. `Library` draws them as brightness and mask."""
import os, re
import os
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np
from picture import VIDEO
from runs import runs

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))) + "/nes-contra-us/"
PRG = np.fromfile(HERE + "baserom.nes", np.uint8)[16:]


def label(name):
    text = open(HERE + "contra.dbg").read()
    return int(re.search(r'name="%s",[^\n]*val=0x([0-9A-F]+)' % name, text)[1], 16)


TABLE0, TABLE1 = label("sprite_ptr_tbl_0"), label("sprite_ptr_tbl_1")


def at(address, bank=1): return int(PRG[bank * 0x4000 + address - 0x8000]) if address < 0xC000 else int(PRG[0x1C000 + address - 0xC000])


def parts(code, attr):
    """(y, x, tile, attributes) of each hardware sprite relative to the position in RAM, as `load_sprite_to_cpu_mem` makes them. y is the first line drawn."""
    code &= 255
    p = TABLE0 - 2 + 2 * code if code < 128 else TABLE1 + 2 * (code - 128)
    p = at(p) + 256 * at(p + 1)
    count, out = at(p), []
    if count == 0: return out
    if count == 0xFE:
        return [(-8 + 1, -4, at(p + 1), at(p + 2) ^ attr)]
    p += 1
    flips, own = attr & 0xC8, attr & 4
    keep, extra = (0xFC, attr & 0x23) if own else (0xFF, attr & 0x20)
    for _ in range(count):
        if at(p) == 0x80:
            flips &= 0xF7
            p = at(p + 1) + 256 * at(p + 2)
        y = at(p) + (1 if flips & 8 else 0) & 255
        if flips & 0x80: y = 0xF0 - y - 0 & 255
        a = (at(p + 2) & keep | extra) ^ (flips & 0xC0)
        x = at(p + 3)
        if flips & 0x40: x = 0xF8 - x & 255
        out.append(((y + 128 & 255) - 128 + 1, (x + 128 & 255) - 128, at(p + 1), a))
        p += 4
    return out


class Library:
    """Draws sprites with one set of tiles and the sprite palettes of level 1."""
    def __init__(self, tiles, palette, luma):
        self.tiles, self.palette, self.luma, self.cache = tiles, palette, luma, {}

    def image(self, code, attr):
        """(y, x, color index or -1): NES colors, -1 where nothing is drawn. The first part lies on top."""
        key = code, attr
        if key not in self.cache:
            ps = parts(code, attr)
            if not ps: self.cache[key] = None; return None
            y0, x0 = min(p[0] for p in ps), min(p[1] for p in ps)
            y1, x1 = max(p[0] for p in ps) + 16, max(p[1] for p in ps) + 8
            im = np.full((y1 - y0, x1 - x0), -1, np.int16)
            for y, x, t, a in reversed(ps):
                first = (t & 1) * 256 + (t & 0xFE)
                px = np.concatenate([self.tiles[first], self.tiles[first + 1]])
                if a & 0x80: px = px[::-1]
                if a & 0x40: px = px[:, ::-1]
                spot = im[y - y0:y - y0 + 16, x - x0:x - x0 + 8]
                on = px > 0
                spot[on] = self.palette[16 + (a & 3) * 4 + px[on]]
            self.cache[key] = (y0, x0, im)
        return self.cache[key]


if __name__ == "__main__":
    # Checks the drawing against our own pictures: all sprites of a frame drawn over the background, against the console's pixels.
    bad = total = 0
    for run in runs():
        if run.name not in ("p1", "ledge"): continue
        for f in range(700, len(run) - 1, 97):
            if not run.level(f): continue
            r = run.ram(f); x = run.scroll(f) % 512
            nt = run.background(f + 1); bg = np.roll(np.concatenate([nt, nt], 1)[:, x:x + 256], 16, 0)
            pic = run.palette(f + 1)[bg].astype(int)
            lib = Library(run.tiles(f + 1), run.palette(f + 1), None)
            for s in range(26):
                if r[0x300 + s]:
                    im = lib.image(int(r[0x300 + s]), int(r[0x34E + s]))
                    if im is None: continue
                    y0, x0, c = im
                    for yy, xx in np.argwhere(c >= 0):
                        Y, X = int(r[0x31A + s]) + y0 + yy, int(r[0x334 + s]) + x0 + xx
                        if 0 <= Y < 240 and 0 <= X < 256: pic[Y, X] = c[yy, xx]
            e = (pic != run.pixels(f + 1)); e[:36, :80] = 0
            total += 1; bad += e.sum() > 0
            if e.sum() > 0 and bad < 25: print(run.name, f, e.sum(), np.argwhere(e)[:2].tolist(), [(int(r[0x300+s]), int(r[0x31A+s]), int(r[0x334+s]), hex(r[0x34E+s])) for s in range(26) if r[0x300+s]][:6])
    print("frames", total, "with differences", bad)
