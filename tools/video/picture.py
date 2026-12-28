"""Where the NES picture lies in the video, and back.

NES pixel (c, r) covers the video's x from 16 + c*8/7 to 16 + (c+1)*8/7 in row r - 2. Rows 0 to 3 and columns 252 to 255 are cut off. `KERNEL[p]` are the weights of
NES columns k-3 to k+3 in video column x, where p = (x-16) % 8 and k = floor((x+.5-16)*7/8); they come from the title picture (`calibrate.py`).
"""
import os
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np

VIDEO = os.environ.get("VIDEO", os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))) + "/wt/video/v/")
X0, SCALE, Y0 = 16, 8 / 7, 2
RATE = 60000 / 1001
FIRST_ROW, LAST_COLUMN = 4, 251
KERNEL = np.array([
    [0.01, -0.01, 0.10, 0.83, 0.08, -0.01, 0.00],
    [0.02, -0.04, 0.20, 0.80, 0.01, 0.01, -0.01],
    [0.02, -0.06, 0.32, 0.72, -0.02, 0.01, 0.01],
    [0.02, -0.06, 0.43, 0.64, -0.05, 0.01, 0.00],
    [0.00, 0.02, -0.07, 0.56, 0.51, -0.05, 0.01],
    [0.00, 0.02, -0.05, 0.67, 0.39, -0.05, 0.01],
    [-0.01, 0.03, -0.04, 0.77, 0.29, -0.06, 0.02],
    [0.01, 0.00, 0.02, 0.80, 0.19, -0.03, 0.00]])
if os.path.exists(VIDEO + "kernel.npy"):
    KERNEL = np.load(VIDEO + "kernel.npy")


def matrix():
    """288 x 256: video columns 16 to 303 from NES columns."""
    m = np.zeros((288, 256))
    for x in range(288):
        k = int((x + .5) / SCALE)
        for j in range(7):
            m[x, min(max(k - 3 + j, 0), 255)] += KERNEL[x % 8, j]
    return m


FORWARD = matrix()
# A little damping, since the last columns are cut off.
BACKWARD = np.linalg.solve(FORWARD.T @ FORWARD + 1e-3 * np.eye(256), FORWARD.T)


class Video:
    def __init__(self, path=VIDEO + "all.yuv"):
        self.a = np.memmap(path, np.uint8, "r").reshape(-1, 115200)

    def __len__(self): return len(self.a)
    def y(self, i): return self.a[i, :76800].reshape(240, 320)
    def u(self, i): return self.a[i, 76800:96000].reshape(120, 160)
    def v(self, i): return self.a[i, 96000:].reshape(120, 160)

    def nes(self, i):
        """Brightness of the NES's pixels, 240 x 256. Rows 0 to 3 are 0, columns 252 on mean nothing."""
        out = np.zeros((240, 256), np.float32)
        out[4:] = self.y(i)[2:238, 16:304].astype(np.float32) @ BACKWARD.T.astype(np.float32)
        return out


def blurred(nes):
    """What the video would show, as brightness: 240 x 256 to 240 x 320."""
    out = np.full((240, 320), 1.2, np.float32)
    out[[0, 1, 238, 239]] = 16; out[:, :4] = 16
    out[2:238, 16:304] = nes[4:] @ FORWARD.T.astype(np.float32)
    return out
