"""Checks the movies for Mesen: python3 movies.py MOVIE.mmo CORE.. [--lua SCRIPT --poke FRAME:ADDR=VALUE] [-- LUMA START A-B N [LUMA START A-B N ..]]

1. Reads the buttons out of the MOVIE itself and runs them on our core, switched on as Mesen is. That has to be the same with both rules for an NMI in a taken branch, since Mesen 2.1.1 and
   MesenCE differ there.
2. Plays the movie in each Mesen (the path of MesenCore.so, see mesen.py; one at least), with baserom.nes and with the user's contra.nes. All 2,048 bytes of RAM have to be our core's, in
   every frame. With --lua the script runs beside it, and --poke says what it should do.
3. Compares our core's pictures with the recording (`contra video agree`): LUMA from luma.py, the frames A to B, START the console's frame that A shows. N of them have to agree, no more and
   no fewer. Since all of RAM and so all that the game writes to the PPU is the same, Mesen's pictures are those.

Exit status 1 if anything of that isn't so. The ROMs lie in the main checkout, also for a worktree, or in $CONTRA_ROOT. $CONTRA is the tool, if not this checkout's.
"""
import os
import subprocess
import sys
import tempfile
import time

import mesen

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.environ.get("CONTRA_ROOT") or os.path.dirname(subprocess.run(
    ["git", "-C", HERE, "rev-parse", "--path-format=absolute", "--git-common-dir"], capture_output=True, text=True, check=True).stdout.strip())
ROMS = [os.path.join(ROOT, "nes-contra-us", "baserom.nes"), os.path.join(ROOT, "contra.nes")]
CONTRA = os.environ.get("CONTRA", os.path.join(HERE, "../../crates/target/release/contra"))
RAM = 2048
CONSOLE = ["--rom", ROMS[0], "--dot-offset", "1", "--get-first", "1", "--first-tick", "427", "--early-chip"]


def option(words, name):
    if name not in words: return []
    at = words.index(name)
    found = words[at:at + 2]
    del words[at:at + 2]
    return found


def play(words, folder):
    """One run of mesen.py. About one in fifteen stands still before the first frame: it seems that Mesen's threads block each other when a movie is started while it is paused, as mesen.py has to. Nothing has
    been played then, so it is started again. In Mesen's window that was never seen."""
    trace = words[3]
    for _ in range(5):
        if os.path.exists(trace):
            os.remove(trace)
        run = subprocess.Popen([sys.executable, os.path.join(HERE, "mesen.py"), "play", *words], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=dict(os.environ, TMPDIR=folder))
        limit = time.monotonic() + 30
        while run.poll() is None and not os.path.exists(trace) and time.monotonic() < limit:
            time.sleep(.2)
        if run.poll() is None and not os.path.exists(trace):
            run.kill()
            run.wait()
            continue
        out, err = run.communicate()
        return subprocess.CompletedProcess(words, run.returncode, out, err)
    raise RuntimeError("Mesen never began")


def main():
    words = sys.argv[1:]
    lua, poke = option(words, "--lua"), option(words, "--poke")
    split = words.index("--") if "--" in words else len(words)
    movie, *cores = words[:split] or [None]
    parts = words[split + 1:]
    if not cores or len(parts) % 4:
        sys.exit(__doc__)
    frames, failed = mesen.read(movie), []
    # Everything that Mesen makes in a temporary folder goes with this one, also if it had to be killed.
    with tempfile.TemporaryDirectory() as folder:
        path = lambda name: os.path.join(folder, name)
        with open(path("pads"), "w") as pads:
            pads.writelines("%02X %02X\n" % frame for frame in frames)
        ours = lambda *more: subprocess.run([CONTRA, "replay", path("pads"), *CONSOLE, *poke, *more], capture_output=True, text=True)
        done = ours("--mesen-branches", "--trace", path("trace"))
        if done.returncode or not os.path.exists(path("trace")) or os.path.getsize(path("trace")) != RAM * len(frames):
            sys.exit("our core didn't run all %d frames: %s" % (len(frames), done.stderr))
        with open(path("trace"), "rb") as file:
            right = file.read()
        if ours("--compare", path("trace")).returncode:
            failed.append("the rule for branches makes a difference")
        print("%d frames. The rule for branches makes %s" % (len(frames), "A DIFFERENCE" if failed else "no difference"), flush=True)
        for core in cores:
            for rom in ROMS:
                done = play([core, rom, movie, path("mesen"), *lua], folder)
                theirs = b""
                if done.returncode == 0:
                    with open(path("mesen"), "rb") as file:
                        theirs = file.read()
                verdict = "RAM equal in all frames"
                if theirs != right:
                    first = next((i // RAM for i in range(0, len(right), RAM) if right[i:i + RAM] != theirs[i:i + RAM]), len(frames))
                    verdict = "DIFFERENT from frame %d on %s" % (first, done.stderr[-300:])
                    failed.append("%s with %s" % (core, rom))
                print("%s with %s: %s" % (core, os.path.basename(rom), verdict), flush=True)
        for luma, start, shown, wanted in zip(*[iter(parts)] * 4):
            done = subprocess.run([CONTRA, "video", "agree", luma, path("pads"), start, "--frames", shown, "--mesen-branches", *CONSOLE, *poke], capture_output=True, text=True)
            print("%s: %s" % (shown, (done.stdout + done.stderr).strip()), flush=True)
            if done.returncode or done.stdout.splitlines()[-1].split(" of ")[0] != wanted:
                failed.append("%s: not %s pictures" % (shown, wanted))
    if failed:
        sys.exit("FAILED: " + "; ".join(failed))


if __name__ == "__main__":
    main()
