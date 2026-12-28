"""Fits the colors and the blur of the video to the level's background, from frames of game 4 whose scroll is known. Writes $VIDEO/color.npy (64 x 3) and kernel.npy.

    python calibrate.py        needs $VIDEO/cal.pkl, a first guess: {video frame: (anything, x, palette 0 to 2)} for some 60 frames of play
"""
import pickle
import os
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np
from picture import *

PALETTES = [np.frombuffer(bytes.fromhex(s), np.uint8) for s in (
    "0f1929080f2818080f1630100f112130", "0f1929080f2818080f0630100f113021", "0f1929080f2818080f2630100f113021", "0f1929080f2818080f1630100f112130",
    "0f1929080f2818080f1630100f013010", "0f1929080f2818080f0630100f013010", "0f1929080f2818080f2630100f013010", "0f1929080f2818080f1630100f013010")]


def main():
    base = np.roll(np.load(VIDEO + "base.npy"), 16, 0)
    video, found = Video(), pickle.load(open(VIDEO + "cal.pkl", "rb"))
    kernel = KERNEL.copy(); luma = np.zeros(64)
    k = np.floor((np.arange(288) + .5) / SCALE).astype(int); inside = np.arange(12, 276)
    pages = []
    for i, (_, x, p) in found.items():
        pages.append((PALETTES[p][base[:, x:x + 256]], video.y(i)[2:238, 16:304].astype(float)))
    for c in range(64):
        v = [y[:, inside][n[4:, k[inside]] == c] for n, y in pages]
        v = np.concatenate(v)
        if len(v) > 50: luma[c] = np.median(v)
    for turn in range(8):
        total = count = 0
        for phase in range(8):
            xs = inside[inside % 8 == phase]; A, B = [], []
            for n, y in pages:
                img = luma[n[4:]]
                for x in xs:
                    a, b = img[:, k[x] - 3:k[x] + 4], y[:, x]
                    ok = np.abs(a @ kernel[phase] - b) < (40 if turn < 3 else 15)
                    A.append(a[ok]); B.append(b[ok])
            A, B = np.concatenate(A), np.concatenate(B)
            kernel[phase] = np.linalg.lstsq(A, B, rcond=None)[0]
            total += ((A @ kernel[phase] - B) ** 2).sum(); count += len(B)
        colors = np.array([c for c in range(64) if luma[c]])
        N, R = np.zeros((len(colors),) * 2), np.zeros(len(colors))
        for n, y in pages:
            img = luma[n[4:]]
            for x in inside[::3]:
                near = n[4:, k[x] - 3:k[x] + 4]
                M = np.stack([(near == c) @ kernel[x % 8] for c in colors], 1)
                ok = np.abs(M @ luma[colors] - y[:, x]) < (40 if turn < 3 else 15)
                N += M[ok].T @ M[ok]; R += M[ok].T @ y[ok, x]
        luma[colors] = np.linalg.solve(N + 1e-6 * np.eye(len(colors)), R)
        print(turn, "rms", round((total / count) ** .5, 2))
    # The colors, at half the size and more blurred: only large even places count.
    out = np.zeros((64, 3)); out[:, 0] = luma
    cu, cv, w = np.zeros((64, 64)), np.zeros((64, 2)), None
    for (i, _), (n, _) in zip(found.items(), pages):
        hot = np.eye(64)[n[4:]]                                  # 236 x 256 x 64
        across = np.einsum("xc,rck->rxk", FORWARD, hot)          # 236 x 288 x 64
        half = across.reshape(118, 2, 144, 2, 64).mean((1, 3))[4:-4, 6:-8].reshape(-1, 64)
        uv = np.stack([video.u(i)[1:119, 8:152], video.v(i)[1:119, 8:152]], -1)[4:-4, 6:-8].reshape(-1, 2) - 128.
        cu += half.T @ half; cv += half.T @ uv
    out[:, 1:] = np.linalg.solve(cu + 1e-3 * np.eye(64), cv)
    np.save(VIDEO + "kernel.npy", kernel); np.save(VIDEO + "color.npy", out)
    np.set_printoptions(precision=3, suppress=True, linewidth=160)
    print(kernel)
    for c in colors: print("%02X" % c, out[c].round(1))


if __name__ == "__main__":
    main()
