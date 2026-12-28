"""Reads $35, where the game begins to write its sprites, from which sprite lies on top where two overlap: python order.py FIRST LAST

$35 grows by $4C each time that `draw_sprites` runs, once in each frame whose logic runs, so it counts logic frames modulo 64. Works where a flying capsule passes the medals or the
player and no other sprite is there. Prints the error for each value that $35 could have had in the picture of video frame 14316, if every console frame drew; the smallest is right.
"""
import json, sys
from multiprocessing import Pool
from compare import *
from measure import Scene
from sprites import parts
from table import console


def draw(scene, back, sprites, offset, lives=2):
    """`sprites` from the highest slot to the lowest, as `draw_sprites` takes them, after the medals. A lower place in OAM lies on top."""
    oam = [None] * 64
    for k in range(lives):
        oam[offset // 4] = 16, 16 + 12 * k, 10, 0; offset = offset + 0xC4 & 255
    for q in sprites:
        for y, x, tile, attr in parts(q["code"], q["attr"]):
            if 0 <= q["x"] + x < 256: oam[offset // 4] = q["y"] + y - 1, q["x"] + x, tile, attr; offset = offset + 0xC4 & 255
    lib, out = scene.library, back.copy()
    for y, x, tile, attr in filter(None, reversed(oam)):
        first = (tile & 1) * 256 + (tile & 254); px = np.concatenate([lib.tiles[first], lib.tiles[first + 1]])
        if attr & 128: px = px[::-1]
        if attr & 64: px = px[:, ::-1]
        paste(out, (0, 0, np.where(px > 0, lib.palette[16 + (attr & 3) * 4 + px].astype(int), -1)), x, y + 1)
    return out


def one(start):
    total, worst = 0, []
    for r in FRAMES:
        capsules = sorted((q for q in r["sprites"] if q["code"] == 77 and q["gain"] > .6), key=lambda q: q["y"])
        player = [q for q in r["sprites"] if "P" in q["who"] and q["seen"] > 100][:1]
        back = scene.background(scene.video.nes(r["frame"]), r["x"], r["palette"])[0].astype(int)
        j = model.judge(scene.video, r["frame"], draw(scene, back, capsules + player, start + 0x4C * (console(r["frame"]) - console(14316)) & 255), r["frame"] % 2)
        total += float((j[4] ** 2).sum()); worst.append(j[1])
    return round(total), "$%02X" % start, "worst square %.1f" % max(worst)


if __name__ == "__main__":
    FRAMES = [r for r in map(json.loads, open(VIDEO + "sprites.json")) if int(sys.argv[1]) <= r["frame"] <= int(sys.argv[2])]
    scene, model = Scene(), Model()
    with Pool(16) as pool: print(*sorted(pool.map(one, range(0, 256, 4)))[:8], sep="\n")
