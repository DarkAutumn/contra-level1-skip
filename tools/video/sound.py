"""Sound: where the recording's music lies on the console's clock, when it stops, and the sound effects.

    python sound.py align                   offset between the recording and $VIDEO/idle.wav (level 1's music alone, from `render` and `sound`) through game 4
    python sound.py stop                    when the music stops, against runs k3110 to k3114, in which $3B was set before that frame
    python sound.py effects OUT.tsv         effects of game 4, by console frame
    python sound.py test RUN                the same on one of our runs (RUN.wav and RUN.frames), whose RAM says what was played

A console frame n of game 4 (counted as in our runs, where the stage's screen goes black in record 556) begins at n * FRAME + OFFSET seconds of the recording.
"""
import collections, os, subprocess, sys, wave
for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"): os.environ.setdefault(_name, "1")
import numpy as np
from scipy.signal import resample_poly, stft
from runs import Run, VIDEO, runs

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RECORDING = ROOT + "/wt/video/audio.wav"
SOUND = os.path.join(os.path.dirname(os.path.abspath(__file__)), "render/target/release/sound")
ROM = ROOT + "/nes-contra-us/baserom.nes"
CLOCK = 1789772.727
FRAME, OFFSET, HZ = 29780.5 / CLOCK, 188.0817, 48000


def load(path):
    w = wave.open(path); return np.frombuffer(w.readframes(w.getnframes()), np.int16).astype(np.float32)


def spectrum(a, hop=48, size=512):
    return np.log(1 + np.abs(stft(a, HZ, nperseg=size, noverlap=size - hop, boundary=None)[2])[2:150])


def alike(a, b):
    n = min(a.shape[1], b.shape[1]); a, b = a[:, :n], b[:, :n]
    a, b = a - a.mean(1, keepdims=True), b - b.mean(1, keepdims=True)
    return float((a * b).sum() / np.sqrt((a * a).sum() * (b * b).sum() + 1e-9))


def cut(a, start, length): return a[int(round(start * HZ)):int(round((start + length) * HZ))]


def align():
    rec, syn = load(RECORDING), load(VIDEO + "idle.wav")
    for t in np.arange(199, 239.5, 2):
        r = spectrum(cut(rec, t, .8))
        print("%.1f s: offset %.3f, likeness %.2f" % (t, *max(((OFFSET + d / 1000, alike(r, spectrum(cut(syn, t - OFFSET - d / 1000, .8)))) for d in range(-40, 41)), key=lambda p: p[1])))


def click(a, t):
    """The sharpest step within 2 ms of t: how many ms later than t."""
    s = int(round((t - .002) * HZ)); y = resample_poly(a[s - 200:s + 440], 8, 1)[1600:3520]
    return int(np.argmax(np.abs(np.diff(y)))) / 8 / 48 - 2


def stop():
    rec = load(RECORDING); r = spectrum(cut(rec, 239.7, 1), 12, 256)
    for k in range(3110, 3115):
        print("$3B set before frame %d: likeness of 239.7 to 240.7 s %.3f" % (k, alike(r, spectrum(cut(load(VIDEO + "k%d.wav" % k), 239.7 - OFFSET, 1), 12, 256))))
    # Each write to $4011 is a click. Those of the drums give the offset, the one that begins sound $46 the place in the frame.
    late, end = [], None
    for f, c, r, v in (l.split() for l in open(VIDEO + "k3112.apu")):
        if r == "4011" and 2950 <= int(f) <= 3113:
            d = click(rec, (int(f) * 29780.5 + int(c)) / CLOCK + OFFSET)
            if int(f) == 3113: end = int(c), d
            else: late.append(d)
    m = np.median(late)
    print("%d drums: %.2f ms, half of them within %.2f ms" % (len(late), m, np.median(np.abs(late - m))))
    print("sound $46 begins in frame 3113 at cycle %.0f; in our run at %d" % (end[0] + (end[1] - m) / 1000 * CLOCK, end[0]))


def templates():
    """The sound of each effect alone, from the writes that our runs made while it had a channel."""
    out = {}
    for run in runs():
        if run.name == "demos": continue
        ram = run.a[:, 61440:63488]; lines = None
        for slot, low in ((4, 0x4000), (5, 0x400C)):
            code = ram[:, 0x106 + slot].astype(int)
            # The same code again shows only in the pointer that jumps back; take the ones that end by themselves.
            starts = np.flatnonzero((code[1:] != code[:-1]) & (code[1:] > 0)) + 1
            for s in starts:
                e = s + 1
                while e < len(code) - 1 and code[e] == code[s]: e += 1
                if not run.level(s) or code[e] or (slot, code[s]) in out and out[slot, code[s]][0] >= e - s: continue
                if lines is None:
                    lines = collections.defaultdict(list)
                    for l in open(VIDEO + "runs/" + run.name + ".apu"):
                        w = l.split(); lines[int(w[0])].append((int(w[1]), int(w[2], 16), w[3]))
                part = [(f - s + 4, c, r, v) for f in range(s, e + 1) for c, r, v in lines[f] if low <= r < low + 4]
                out[slot, int(code[s])] = (e - s, part)
    sounds = {}
    for code in {k[1] for k in out}:
        part = sorted(sum((out[s, code][1] for s in (4, 5) if (s, code) in out), []))
        with open(VIDEO + "one.apu", "w") as f:
            print("0 10 4015 0F", file=f)
            for n, c, r, v in part: print(n, c, "%04X" % r, v, file=f)
            print("90 0 4000 30", file=f)
        subprocess.run([SOUND, ROM, VIDEO + "one.apu", VIDEO + "one.wav"], check=True)
        length = max(out[s, code][0] for s in (4, 5) if (s, code) in out)
        sounds[code] = cut(load(VIDEO + "one.wav"), 4 * FRAME, min(length, 24) * FRAME), length
    return sounds


def effects(sound, offset, first, last):
    """(frame, code, score): how well what the music doesn't explain fits the effect, if it began in that frame. The best of each 4 frames, if good."""
    lin = lambda a: np.abs(stft(a, HZ, nperseg=512, noverlap=512 - 200, boundary=None)[2])[3:160]
    music = load(VIDEO + "idle.wav"); T = {}
    for code, (a, n) in templates().items():
        t = lin(a)[:, :48]; T[code] = t / np.sqrt((t * t).sum())
    rows = []
    a, b = first * FRAME, (last + 40) * FRAME
    r, m = lin(cut(sound, a + offset, b - a)), lin(cut(music, a, b - a)); n = min(r.shape[1], m.shape[1]); r, m = r[:, :n], m[:, :n]
    gain = np.median(r[m > 50] / m[m > 50]); left = r / gain - m
    pos, all_ = np.maximum(left, 0), None
    for f in range(first, last):
        k = int(round((f - first) * FRAME * HZ / 200)); best = []
        for code, t in T.items():
            for d in (0, 1, 2):
                w = pos[:, k + d:k + d + t.shape[1]]
                if w.shape[1] == t.shape[1]: best.append((float((w * t).sum() / np.sqrt((w * w).sum() + 1e4)), code, float((w * t).sum())))
        best.sort(reverse=True); rows.append((f, best[0][1], best[0][0], best[0][2]))
    out = []
    for i, r in enumerate(rows):
        near = rows[max(i - 3, 0):i + 4]
        if r[2] >= max(q[2] for q in near) and r[2] > .55: out.append(r)
    return out


def main():
    what = sys.argv[1]
    if what == "align": align()
    elif what == "stop": stop()
    elif what == "effects":
        with open(sys.argv[2], "w") as f:
            print("console_frame\tvideo_frame\tcode\tscore", file=f)
            for n, code, score, _ in effects(load(RECORDING), OFFSET, 616, 3112):
                i = n + 11267; i -= 2 * sum(i - 2 * k >= c for k, c in enumerate((12440, 13188, 13936), 1)); print(n, i, "%02X" % code, "%.2f" % score, sep="\t", file=f)
    elif what == "test":
        run = Run(VIDEO + sys.argv[2]); found = effects(load(VIDEO + sys.argv[2] + ".wav"), 0, 616, min(len(run) - 60, 3600)); ram = run.a[:, 61440:63488]
        true = collections.defaultdict(set)
        for f in range(616, min(len(run) - 60, 3600)):
            for s in (4, 5):
                # The same code begins anew if its pointer into the sound's data goes back.
                at = lambda g: int(ram[g, 0x112 + s]) + 256 * int(ram[g, 0x118 + s])
                if ram[f, 0x106 + s] and (ram[f, 0x106 + s] != ram[f - 1, 0x106 + s] or at(f) < at(f - 1)): true[f].add(int(ram[f, 0x106 + s]))
        hit = collections.Counter(); miss = collections.Counter()
        for f, codes in true.items():
            for c in codes: (hit if any(abs(q[0] - f) <= 1 and q[1] == c for q in found) else miss)["%02X" % c] += 1
        print("found", dict(hit), "missed", dict(miss))
        print("frames between truth and find:", collections.Counter(q[0] - f for q in found for f in range(q[0] - 3, q[0] + 4) if q[1] in true.get(f, ())))
        print("of", len(found), "found there is one of that code within a frame:", sum(any(q[1] in true.get(q[0] + d, ()) for d in (-1, 0, 1)) for q in found))


if __name__ == "__main__":
    main()
