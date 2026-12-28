"""How the console's picture gets into the recording: python3 forward.py PICTURES FIRST_VIDEO_FRAME OUT

PICTURES are ours (`contra video draw`, one for each frame of the recording from FIRST on, all known to agree). Fits, by least squares, how the brightness of each video column and the
colour of each pair of them comes from the console's columns. OUT gets a line of text for each: `y COLUMN FIRST w w ..` and `c ..`, and `p` lines with Y, U, V of the 64 colours.
"""
import sys
import numpy as np
from picture import Video

TAPS_Y, TAPS_C = 7, 11


def rows(video, i):
    y = video.y(i)[2:238, 16:304].astype(np.float64)
    return y, video.u(i)[1:119, 8:152] - 128., video.v(i)[1:119, 8:152] - 128.


def columns(count, scale, taps):
    """The first console column of each video column."""
    at = ((np.arange(count) + .5) * scale).astype(int)
    return at - taps // 2


def main():
    pictures = np.memmap(sys.argv[1], np.uint8, "r").reshape(-1, 240, 256)
    first, out = int(sys.argv[2]), sys.argv[3]
    video = Video()
    some = range(600, len(pictures), 41)
    color = np.load(sys.argv[4]) if len(sys.argv) > 4 else None
    start_y, start_c = columns(288, 7 / 8, TAPS_Y), columns(144, 7 / 4, TAPS_C)
    seen = np.unique(np.concatenate([np.unique(pictures[i][4:]) for i in some]))
    print("colours", ["%02X" % c for c in seen])
    data = [(pictures[i][4:].copy(), rows(video, first + i)) for i in some]
    palette = color.copy()
    for turn in range(6):
        # The weights, for the columns of the same place in the pattern.
        wy, wc = np.zeros((8, TAPS_Y)), np.zeros((4, TAPS_C))
        for phase in range(8):
            A, B = [], []
            for picture, (y, _, _) in data:
                image = np.pad(palette[picture, 0], ((0, 0), (16, 16)))
                for x in range(phase + 16, 272, 32):
                    A.append(image[:, 16 + start_y[x]:16 + start_y[x] + TAPS_Y]); B.append(y[:, x])
            wy[phase] = np.linalg.lstsq(np.concatenate(A), np.concatenate(B), rcond=None)[0]
        for phase in range(4):
            A, B = [], []
            for picture, (_, u, v) in data:
                for plane, theirs in ((1, u), (2, v)):
                    image = np.pad(palette[picture, plane], ((0, 0), (16, 16))).reshape(118, 2, 288).mean(1)
                    for x in range(phase + 8, 136, 8):
                        A.append(image[:, 16 + start_c[x]:16 + start_c[x] + TAPS_C]); B.append(theirs[:, x])
            wc[phase] = np.linalg.lstsq(np.concatenate(A), np.concatenate(B), rcond=None)[0]
        # The colours.
        n = len(seen); N = np.zeros((2, n, n)); R = np.zeros((n, 3)); err = np.zeros(3); count = np.zeros(3)
        for picture, (y, u, v) in data:
            hot = (picture[..., None] == seen).astype(np.float64)
            wide = np.pad(hot, ((0, 0), (16, 16), (0, 0)))
            half = wide.reshape(118, 2, 288, n).mean(1)
            for x in range(16, 272, 5):
                M = np.einsum("rkc,k->rc", wide[:, 16 + start_y[x]:16 + start_y[x] + TAPS_Y], wy[x % 8])
                N[0] += M.T @ M; R[:, 0] += M.T @ y[:, x]; err[0] += ((M @ palette[seen, 0] - y[:, x]) ** 2).sum(); count[0] += 236
            for x in range(8, 136, 3):
                M = np.einsum("rkc,k->rc", half[:, 16 + start_c[x]:16 + start_c[x] + TAPS_C], wc[x % 4])
                N[1] += M.T @ M
                for plane, theirs in ((1, u), (2, v)):
                    R[:, plane] += M.T @ theirs[:, x]; err[plane] += ((M @ palette[seen, plane] - theirs[:, x]) ** 2).sum(); count[plane] += 118
        print(turn, "rms", (err / count) ** .5)
        for plane in range(3):
            palette[seen, plane] = np.linalg.solve(N[min(plane, 1)] + np.eye(n), R[:, plane] + palette[seen, plane])
        # The weights say how much, and the colours too: white stays what it is.
        s = wy.sum(1).mean(); palette[seen, 0] *= s
        s = wc.sum(1).mean(); palette[seen, 1:] *= s
    with open(out, "w") as file:
        for x in range(288): print("y", start_y[x], *wy[x % 8].round(4), file=file)
        for x in range(144): print("c", start_c[x], *wc[x % 4].round(4), file=file)
        for c in range(64): print("p", *palette[c].round(1), file=file)
    np.set_printoptions(precision=2, suppress=True, linewidth=150)
    print(wy); print(wc)
    for c in seen: print("%02X" % c, palette[c].round(1))


if __name__ == "__main__":
    main()
