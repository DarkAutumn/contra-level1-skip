#!/usr/bin/env python3
"""Compares the RAM of our core with that of ratnes, Mesen or ckrun, 2,048 bytes in every frame.

    scripts/compare.py ratnes corpus           the two inputs in traces/ and the 57 of crates/corpus, 562,282 frames; about 10 minutes
    scripts/compare.py ratnes programs A-B     our synthetic programs A to B, 400 frames each, by turns in the six phases
    scripts/compare.py mesen corpus            the same inputs on a CPU of the early kind, which is the one Mesen has; about 25 minutes
    scripts/compare.py ckrun corpus            the same inputs, about 2 minutes
    scripts/compare.py ckrun clocked N         programs 0 to N-1 of ../ratnes/tests/test_clocked.py in all six phases; 300 is the full set
    scripts/compare.py selftest                plants differences and sees whether they are found. Every other command begins with this

ratnes is the reference. Mesen is the witness that nobody here wrote. ckrun is the quick check.

Exit status 1 if a run differs without a known reason. A run with a known reason is counted by that reason and never as equal:
- ratnes, synthetic programs only: the programs that use $2004, $2006 or $2007 while the picture is drawn, which our PPU is known to get wrong. Counted apart:
  those that read them across the border from VBlank to the pre-render line, where it is open who is right. All that this can't explain is compared to the
  last frame.
There is none for Contra, and none on ckrun. Mesen runs all with --mesen-branches, since its rule for an NMI in a taken branch is another one, and all have to be equal
then. How many differ without it is told as well.

Needs nes-contra-us/baserom.nes, ../ratnes/bazel-bin/ratnes (`make check` builds it), Mesen 2.1.1 in /usr/lib/mesen or bin/ckrun, and an installed Rust. Writes
nothing outside a temporary folder and crates/target.
"""
import collections
import concurrent.futures
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True  # nothing is written into ../ratnes/
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROM = os.path.join(ROOT, "nes-contra-us", "baserom.nes")
CKRUN = os.path.join(ROOT, "bin", "ckrun")
RATNES = os.path.join(ROOT, "..", "ratnes", "bazel-bin", "ratnes")
MESEN = "/usr/lib/mesen/Mesen"
CONTRA = os.path.join(ROOT, "crates", "target", "release", "contra")
SEEDS = os.path.join(ROOT, "crates", "corpus", "seeds.tsv")
# SHA-1 of the RAM of all frames of the inputs in traces/, as in crates/core/tests/contra.rs.
TRACES = {"none": "cd773166b413a990ef21f307fbd53d1197093b35", "random": "882563879a033f8ad11ae841bf621068e088962e"}
JOBS = 6
RAM = 2048

# Program 122 has read $2007 while the picture was drawn as an NMI comes, which pushes that byte and the flags that it left.
PUSHED = {("122", "2/0"): (range(92, 101), {0x1F4, 0x1F5, 0x1F6})}
DRAWN = "$2004, $2006 or $2007 used while the picture is drawn. All else equal"
BORDER = "read across the border to the pre-render line. All else equal"
UNKNOWN = "no known reason"

# `trace` is the SHA-1 of the RAM of all frames, if it is written down.
Run = collections.namedtuple("Run", "name rom pads phase program trace")
# `why` is None for a run that is equal, else a known reason or UNKNOWN or "error". `also` is what to count beside that.
Result = collections.namedtuple("Result", "why text also", defaults=((),))


def ckrun(run, trace):
    dot, get = run.phase.split("/")
    subprocess.run([CKRUN, run.rom, run.pads, "--dot-offset", dot, "--get-first", get, "--trace", trace], check=True, stdout=subprocess.DEVNULL)


def ratnes(run, trace):
    dot, get = run.phase.split("/")
    with open(run.pads) as pads:
        lines = [line.split() for line in pads]
    commands = "".join("step_n 1 %s %s\npeek 0000 %d\n" % (one, two, RAM) for one, two in lines) + "quit\n"
    done = subprocess.run([RATNES, "pipe", run.rom, "--power-on-dot-offset", dot, "--power-on-get-first", get],
                          input=commands, capture_output=True, text=True, check=True)
    frames = [bytes.fromhex(line.split()[3]) for line in done.stdout.splitlines() if line.startswith("ok peek")]
    if len(frames) != len(lines) or any(len(frame) != RAM for frame in frames):
        raise RuntimeError("ratnes gave %d frames of %d" % (len(frames), len(lines)))
    with open(trace, "wb") as out:
        out.write(b"".join(frames))


def mesen(run, trace):
    """One run of Mesen from a home of its own, with none of the user's settings and saves."""
    with tempfile.TemporaryDirectory() as home:
        path = lambda name: os.path.join(home, name)
        shutil.copy(MESEN, path("Mesen"))
        shutil.copy(run.rom, path("contra.nes"))
        shutil.copy(os.path.join(ROOT, "scripts", "mesen.lua"), path("run.lua"))
        with open(path("settings.json"), "w") as settings:
            settings.write('{"Debug":{"ScriptWindow":{"AllowIoOsAccess":true}}}')
        with open(run.pads) as text, open(path("pads"), "wb") as pads:
            pads.write(bytes(int(byte, 16) for byte in text.read().split()))
        start = ""
        if run.phase != "mesen":
            dot, get = map(int, run.phase.split("/"))
            start = "%d/%d/%d" % (24 + dot, 8 - get, 1016 - get)
        done = subprocess.run(["./Mesen", "--testRunner", "--timeout=3000", "--nes.region=Ntsc", "--nes.ramPowerOnState=AllZeros",
                               "--nes.randomizeCpuPpuAlignment=false", "--nes.allowInvalidInput=true", "--nes.autoConfigureInput=false",
                               "--nes.port1.type=NesController", "--nes.port2.type=NesController", "contra.nes", "run.lua"],
                              cwd=home, env=dict(os.environ, CONTRA_TRACE=trace, CONTRA_PADS="pads", CONTRA_START=start, CONTRA_REPORT="report"),
                              stdout=subprocess.DEVNULL)
        # The script writes the report last of all.
        if done.returncode or not os.path.exists(path("report")):
            raise RuntimeError("Mesen or its script failed, status %d" % done.returncode)
        with open(path("report")) as report:
            return int(report.read())


REFERENCES = {"ratnes": ratnes, "mesen": mesen, "ckrun": ckrun}


def replay(tool, run, *more):
    """Our core with `run` on the console that `tool` has it on. Gives the exit status and the last line."""
    if run.phase == "mesen":
        console = ["--dot-offset", "1", "--get-first", "1", "--first-tick", "427"]
    else:
        dot, get = run.phase.split("/")
        console = ["--dot-offset", dot, "--get-first", get]
    if tool == "mesen":
        console += ["--early-chip"]
    done = subprocess.run([CONTRA, "replay", run.pads, "--rom", run.rom, *console, *["--other-rom"] * run.program, *more], capture_output=True, text=True)
    return done.returncode, (done.stderr.strip() or done.stdout.strip() or "no output").splitlines()[-1]


# An access of a synthetic program to $2004, $2006 or $2007 with LDA or STA: the first frame whose RAM can know of it, the address, whether it loads, and
# its `place`.
Access = collections.namedtuple("Access", "copy address loads place")


def place(begins, ends):
    """Where in the frame an instruction makes its access, which is in its last cycle, by the dots at which it and the next one begin: in the picture with the
    pre-render line ("drawn"), in line 240 or VBlank (None), or from line 260 to dot 0, 1 or 2 of the pre-render line ("border")."""
    drawn = lambda dot: not 240 * 341 <= dot % (262 * 341) < 261 * 341
    if drawn(ends - 3):
        return "drawn"
    return "border" if drawn(ends) and begins // 341 == 260 else None


def video(run):
    """The accesses of a synthetic program, in order. If the picture is off, the place of all is None."""
    dot, get = run.phase.split("/")
    with open(run.pads) as pads:
        frames = "0-%d" % (len(pads.readlines()) - 1)
    with open(run.rom, "rb") as rom:
        last = rom.read()[-0x4000:]
    # Of millions of lines, those with LDA or STA to a full address in the last bank: how often VBlank began before, where the instruction and the next one
    # begin, the address of its code, the opcode, and A.
    pick = ('!/^#/ { if (kept) print kept, $3 * 341 + $4; kept = ""; now = $3 >= 241 && $3 < 261; if (now && !was) began++; was = now;'
            ' if (($6 == "AD" || $6 == "8D") && $5 ~ /^7:/) kept = began + 0 " " substr($5, 3) " " $6 " " $7 " " $3 * 341 + $4 }')
    rows = subprocess.Popen([CONTRA, "instructions", run.pads, "--rom", run.rom, "--other-rom", "--dot-offset", dot, "--get-first", get, "--frames", frames],
                            stdout=subprocess.PIPE)
    text = subprocess.run(["awk", pick], stdin=rows.stdout, capture_output=True, text=True, check=True).stdout
    rows.stdout.close()
    if rows.wait():
        raise RuntimeError("contra instructions failed")
    found, on = [], False
    for row in text.splitlines():
        began, pc, opcode, a, begins, ends = row.split()
        at, begins, ends = int(pc, 16) - 0xC000, int(begins), int(ends)
        address = last[at + 1] | last[at + 2] << 8
        if opcode == "8D" and address == 0x2001:
            on = int(a, 16) & 0x18 != 0
        elif address in (0x2004, 0x2006, 0x2007):
            # A STA to the zero page that follows writes 9 dots after it began.
            found.append(Access(int(began) + (begins < 241 * 341 <= ends + 9), address, opcode == "AD", place(begins, ends) if on else None))
    return found


def reasons(name, phase, ours, theirs, uses):
    """Why a synthetic program that makes the accesses `uses` differs from ratnes: DRAWN or BORDER and the details, or UNKNOWN if one byte has no known reason.

    The programs store what they load from $2007 at $0007 and from $2004 at $0008. They never test V, which BIT $2002 takes from the bit for sprite 0, but push it."""
    # The first frames that can know that $2006 or $2007 was used outside VBlank. From then on there can be something else in video RAM.
    first = {where: min((use.copy for use in uses if use.place == where and use.address != 0x2004), default=len(ours)) for where in ("drawn", "border")}

    def since(frame):
        return next((where for where in ("drawn", "border") if first[where] <= frame), None)

    details, before = set(), {}
    frames, pushed = PUSHED.get((name, phase), ((), ()))
    for frame in range(len(ours) // RAM):
        a, b = ours[frame * RAM:][:RAM], theirs[frame * RAM:][:RAM]
        differ = {at: (a[at], b[at]) for at in range(RAM) if a[at] != b[at]} if a != b else {}
        for at, pair in differ.items():
            if at in (7, 8):
                if before.get(at) == pair:
                    continue  # loaded in an earlier frame, and judged there
                address = 0x2007 if at == 7 else 0x2004
                load = next((use for use in reversed(uses) if use.loads and use.address == address and use.copy <= frame), None)
                if load and load.place:
                    details.add((load.place, "$%04X read" % address))
                elif load and address == 0x2007 and since(load.copy):
                    details.add((since(load.copy), "$2007 read in VBlank after such an access"))
                else:
                    return UNKNOWN, ""
            elif frame in frames and at in pushed:
                details.add(("drawn", "an NMI pushes what $2007 gave"))
            elif 0x100 <= at < 0x200 and pair[0] ^ pair[1] == 0x40 and since(frame):
                details.add((since(frame), "sprite 0 hits another background"))
            else:
                return UNKNOWN, ""
        before = differ
    if not details:
        return UNKNOWN, ""
    return BORDER if any(where == "border" for where, _ in details) else DRAWN, ", ".join("%s: %s" % detail for detail in sorted(details))


def judge(tool, run, theirs, folder):
    """Compares our core with the reference's RAM in the file `theirs`."""
    with open(theirs, "rb") as file:
        trace = file.read()
    with open(run.pads) as pads:
        frames = len(pads.readlines())
    if len(trace) != frames * RAM:
        return Result("error", "the reference has %d bytes for %d frames" % (len(trace), frames))
    if run.trace and tool == "ratnes" and hashlib.sha1(trace).hexdigest() != run.trace:
        return Result("error", "%s's RAM is not the one that is written down" % tool)
    if tool == "mesen":
        status, text = replay(tool, run, "--compare", theirs, "--mesen-branches")
        if status == 0:
            without, how = replay(tool, run, "--compare", theirs)
            if without == 1:
                return Result(None, text, ("%s: without --mesen-branches %s" % (run.name, how),))
            return Result(None, text) if without == 0 else Result("error", how)
    else:
        status, text = replay(tool, run, "--compare", theirs)
    if status == 0:
        return Result(None, text)
    if status != 1:
        return Result("error", text)
    if tool == "ratnes" and run.program:
        ours = os.path.join(folder, "ours")
        status, how = replay(tool, run, "--trace", ours)
        if status:
            return Result("error", how)
        with open(ours, "rb") as file:
            why, details = reasons(run.name, run.phase, file.read(), trace, video(run))
            return Result(why, "%s (%s)" % (text, details) if details else text)
    return Result(UNKNOWN, text)


def compare(tool, run):
    with tempfile.TemporaryDirectory() as folder:
        theirs = os.path.join(folder, "theirs")
        try:
            late = REFERENCES[tool](run, theirs)
        except (RuntimeError, subprocess.CalledProcessError) as error:
            return Result("error", str(error))
        result = judge(tool, run, theirs, folder)
        # Each such write shows that Mesen's RAM is taken in the right cycle for this phase.
        return result if late is None else result._replace(text="%s, %d writes in the cycle in which Mesen's RAM is taken" % (result.text, late))


def corpus(folder, phases):
    subprocess.run([CONTRA, "corpus", SEEDS, folder, "--rom", ROM], check=True, stdout=subprocess.DEVNULL)
    for phase in phases:
        for name, trace in TRACES.items():
            yield Run(name, ROM, os.path.join(ROOT, "traces", name + ".pads"), phase, False, trace)
    with open(SEEDS) as seeds:
        for line in seeds:
            if not line.startswith("#"):
                name, _, _, phase, _, _, trace = line.split("\t")[:7]
                yield Run(name, ROM, os.path.join(folder, name + ".pads"), phase, False, trace)


def programs(folder, first, last):
    subprocess.run([CONTRA, "programs", folder, str(last + 1)], check=True)
    for seed in range(first, last + 1):
        rom, pads = (os.path.join(folder, "%d.%s" % (seed, kind)) for kind in ("nes", "pads"))
        yield Run(str(seed), rom, pads, "%d/%d" % (seed % 3, seed // 3 % 2), True, None)


def clocked(folder, count):
    sys.path.insert(0, os.path.join(ROOT, "..", "ratnes", "tests"))
    import test_clocked
    for seed in range(count):
        rom, pads = (os.path.join(folder, "%d.%s" % (seed, kind)) for kind in ("nes", "pads"))
        with open(rom, "wb") as out:
            out.write(test_clocked.game(seed))
        with open(pads, "w") as out:
            out.writelines("%02X %02X\n" % pair for pair in test_clocked.inputs(seed))
        for phase in ("0/0", "1/0", "2/0", "0/1", "1/1", "2/1"):
            yield Run(str(seed), rom, pads, phase, True, None)


def selftest():
    """Our own RAM as the reference's, with planted differences. A tool that calls these equal or known is worth nothing."""
    with tempfile.TemporaryDirectory() as folder:
        runs = {int(run.name): run for run in programs(folder, 0, 20)}
        uses = {seed: b"\x8d\x06\x20" in open(run.rom, "rb").read()[-0x3000:-0x2000] for seed, run in runs.items()}
        plain = next(run for seed, run in runs.items() if not uses[seed])
        # Some programs that use the PPU only do so in VBlank.
        touches = lambda run: any(use.place == "drawn" and use.address != 0x2004 for use in video(run))
        other = next(run for seed, run in runs.items() if uses[seed] and touches(run))
        theirs = os.path.join(folder, "theirs")

        def plant(tool, run, frame=None, at=0, bits=0, length=400 * RAM):
            status, text = replay(tool, run, "--trace", theirs)
            assert status == 0, text
            with open(theirs, "r+b") as file:
                if frame is not None:
                    file.seek(frame * RAM + at)
                    byte = file.read(1)[0]
                    file.seek(-1, os.SEEK_CUR)
                    file.write(bytes([byte ^ bits]))
                file.truncate(length)
            return judge(tool, run, theirs, folder).why

        def border(address, ends):
            """A single load that ends there, of 4 cycles, and what it gave is another byte."""
            ours, at = bytearray(400 * RAM), 200 * RAM + (7 if address == 0x2007 else 8)
            other = ours[:]
            other[at] = 1
            return reasons("", "", ours, other, [Access(200, address, True, place(ends - 12, ends))])[0]

        used = video(other)
        first = min(use.copy for use in used if use.place and use.address != 0x2004)
        reads = [use for use in used if use.loads and use.address == 0x2007]
        for what, got, want in [
            ("nothing planted", plant("ratnes", plain), None),
            ("nothing planted, for Mesen", plant("mesen", plain), None),
            ("bit 6 of $0034", plant("ratnes", plain, 200, 0x34, 0x40), UNKNOWN),
            ("bit 6 in the stack, of a program that leaves the PPU alone", plant("ratnes", plain, 200, 0x1F6, 0x40), UNKNOWN),
            ("bit 6 of $0034, of one that doesn't", plant("ratnes", other, 399, 0x34, 0x40), UNKNOWN),
            ("bit 5 in the stack", plant("ratnes", other, 399, 0x1F6, 0x20), UNKNOWN),
            ("$0007 before $2007 is read", plant("ratnes", other, reads[0].copy - 1, 0x07, 0x01), UNKNOWN),
            ("bit 6 in the stack before the picture is touched", plant("ratnes", other, first - 1, 0x1F6, 0x40), UNKNOWN),
            ("a trace without its last frame", plant("ratnes", plain, length=399 * RAM), "error"),
            ("a trace without its last byte", plant("ratnes", plain, length=400 * RAM - 1), "error"),
            ("a trace with a frame too many", plant("ratnes", plain, length=401 * RAM), "error"),
            ("a trace that isn't the one written down", plant("ratnes", plain._replace(trace="0" * 40)), "error"),
            ("any difference from ckrun", plant("ckrun", plain, 200, 0x34, 0x01), UNKNOWN),
            ("any difference from Mesen", plant("mesen", plain, 399, 0x1F6, 0x40), UNKNOWN),
            ("a sprite that hits another background", plant("ratnes", other, 399, 0x1F6, 0x40), DRAWN),
        ] + [
            ("$%04X read, up to line %d, dot %d" % (address, *divmod(ends, 341)), border(address, ends), want)
            for address in (0x2004, 0x2007)
            for ends, want in ((261 * 341 - 1, UNKNOWN), (261 * 341, BORDER), (261 * 341 + 2, BORDER), (261 * 341 + 3, DRAWN))
        ]:
            if got != want:
                sys.exit("selftest: %s: %r, not %r" % (what, got, want))


def main(args):
    if args == ["selftest"]:
        runs = None
    elif len(args) == 2 and args[0] in REFERENCES and args[1] == "corpus":
        # Mesen's own way to start as well.
        runs = lambda folder: corpus(folder, ["0/0"] + ["mesen"] * (args[0] == "mesen"))
    elif len(args) == 3 and args[:2] == ["ratnes", "programs"]:
        first, last = map(int, args[2].split("-"))
        runs = lambda folder: programs(folder, first, last)
    elif len(args) == 3 and args[:2] == ["ckrun", "clocked"]:
        runs = lambda folder: clocked(folder, int(args[2]))
    else:
        sys.exit(__doc__)
    tool = args[0]
    subprocess.run(["cargo", "build", "--release", "--offline", "--quiet", "-j", str(JOBS), "--bin", "contra"], cwd=os.path.join(ROOT, "crates"), check=True)
    selftest()
    print("the planted differences are found", flush=True)
    if runs is None:
        return 0
    if tool == "mesen":
        # Its threads would spin on every CPU there is.
        os.sched_setaffinity(0, sorted(os.sched_getaffinity(0))[:2 * JOBS])
    counts, also = collections.Counter(), []
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        jobs = [(run, pool.submit(compare, tool, run)) for run in runs(folder)]
        for run, job in jobs:
            why, text, more = job.result()
            counts[why] += 1
            also += more
            if why or not run.program:
                print("%s, phase %s: %s%s" % (run.name, run.phase, text[:300], " [%s]" % why if why else ""), flush=True)
    print("\n%d runs, %d equal to %s in every byte of every frame%s" % (len(jobs), counts[None], tool, " with --mesen-branches" * (tool == "mesen")))
    for why, count in counts.items():
        if why:
            print("%d differ: %s" % (count, why))
    if tool == "mesen":
        print("%d differ without it" % len(also))
        for line in also:
            print("  " + line)
    return 1 if not jobs or counts[UNKNOWN] or counts["error"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
