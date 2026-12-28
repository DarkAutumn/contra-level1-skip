"""The video as the NES's pixels, for `contra video follow`: python3 luma.py FIRST LAST OUT

OUT gets 240 x 256 bytes for each frame, the brightness of each pixel, and OUT.info the first frame, then the brightness of the palette's 64 colours, 0 for one not seen yet, and the
frames before which two of the console's are lost (every 748th).
Rows 0 to 3 and the last four columns mean nothing.
"""
import sys
import numpy as np
from picture import VIDEO, Video

first, last, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
video = Video()
with open(out, "wb") as file:
    for frame in range(first, last + 1):
        file.write(video.nes(frame).round().clip(0, 255).astype(np.uint8).tobytes())
colors = np.load(VIDEO + "color.npy")[:, 0].round().clip(0, 255).astype(int)
with open(out + ".info", "w") as file:
    print(first, *colors, *range(11692 % 748, last + 1, 748), file=file)
