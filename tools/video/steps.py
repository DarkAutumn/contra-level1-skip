"""Repeats steps of our core on ratnes: python3 steps.py PADS DOT GET STEPS.. , where STEPS are files of `contra video steps STATES PADS OUT`.

ratnes plays PADS up to the frame of the file and saves its state. For each step the 2,048 bytes of RAM in that state are replaced, it is loaded, runs three frames, and its RAM after each
has to be the one that our core has. Only the RAM is replaced, so all else is the state that the PADS lead to.
"""
import os
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))) + "/"
RATNES, ROM = ROOT + "../ratnes/bazel-bin/ratnes", ROOT + "nes-contra-us/baserom.nes"
STEP = 6 + 4 * 2048


def main():
    pads, dot, get = sys.argv[1:4]
    lines = [line.split() for line in open(pads)]
    pipe = subprocess.Popen([RATNES, "pipe", ROM, "--power-on-dot-offset", dot, "--power-on-get-first", get], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    pipe.stdout.readline()  # its greeting

    def ask(*commands):
        pipe.stdin.write("".join(command + "\n" for command in commands)); pipe.stdin.flush()
        return [pipe.stdout.readline().split() for _ in commands]

    folder = tempfile.mkdtemp(dir="/dev/shm")
    base, patched = folder + "/base", folder + "/patched"
    at = steps = wrong = 0
    for name in sys.argv[4:]:
        data = open(name, "rb").read()
        frame, data = int.from_bytes(data[:4], "little"), data[4:]
        while at < frame:
            ask("step_n 1 %s %s" % tuple(lines[at])); at += 1
        # Our RAM at the frame's end can be an instruction or two later than ratnes's, so what lies in the stack's end and $1A, $34 stay ratnes's own.
        mine = bytes.fromhex(ask("peek 0000 2048")[0][3])
        assert ask("save " + base)[0][0] == "ok"
        state = open(base, "rb").read()
        assert state.count(mine) == 1, "the RAM is not there once"
        where = state.index(mine)
        for i in range(0, len(data), STEP):
            step = data[i:i + STEP]
            ram = bytearray(step[6:6 + 2048]); ram[0x1F0:0x200] = mine[0x1F0:0x200]; ram[0x1A] = mine[0x1A]; ram[0x34] = mine[0x34]
            with open(patched, "wb") as file:
                file.write(state[:where] + bytes(ram) + state[where + 2048:])
            commands = ["load " + patched]
            for n in range(3):
                commands += ["step_n 1 %02X %02X" % (step[2 * n], step[2 * n + 1]), "peek 0000 2048"]
            answers = ask(*commands)
            assert all(answer[0] == "ok" for answer in answers), answers[0]
            theirs = [bytes.fromhex(answers[k][3]) for k in (2, 4, 6)]
            ours = [step[6 + 2048 * k:][:2048] for k in (1, 2, 3)]
            steps += 1
            if theirs != ours:
                wrong += 1
                if wrong < 6:
                    k = next(k for k in range(3) if theirs[k] != ours[k])
                    print(name, "step", i // STEP, "frame", k, "differs in", ["%03X" % a for a in range(2048) if theirs[k][a] != ours[k][a]][:20], flush=True)
        ask("load " + base)
    print("%d steps of three frames, %d different" % (steps, wrong))
    for path in (base, patched): os.path.exists(path) and os.remove(path)
    os.rmdir(folder)
    sys.exit(wrong > 0)


main()
