"""Searches every piece from the files of the last commit, and says which promises are kept, at which depths, and what nobody has.

    python3 join.py search [PIECE ...]     finds the maps. A piece whose files haven't changed is left alone
    python3 join.py take PIECE MAP         takes a map that its owner has found with the same files, instead of a search
    python3 join.py check [PIECE ...]      checks each map by itself, at the highest depth of each entry
    python3 join.py table                  every contract that a piece relies on: who has it, whether it fits, at which depths it's needed
    python3 join.py map [KIND ...]         joins as many pieces as fit together: whole.map from RESET, later.map from the title of a later game, both.map
    python3 join.py size                   how much a check of the two has to do
    python3 join.py cover [CODE] [PLACES ...]   which instructions no piece has. CODE is what `../reach.py code` prints, PLACES what `contra table --places` writes

All goes to JOIN_OUT (wt/join, one folder for each branch); nothing of it may be committed, since maps hold bytes of the ROM. The files are those of the branch in which this script lies.
JOIN_CLAIM says which claim (t1.claim), JOIN_CORES on which cores (8-13).
The verdicts are those of `spancheck --join`, asked for one contract at a time, so that every seam shows and not only the first. The depths are counted here, from the `call`s in the maps.
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from program import ROOT  # noqa: E402

OUT = Path(os.environ.get("JOIN_OUT", ROOT / "wt/join"))
SRC = OUT / "src"
FACTS = SRC / "proof/pieces/sound.facts"
BIN = ROOT / "wt/share/bin"
# The newest search and the newest proved checker.
GEN, CHECK = (max(BIN.glob(f"{kind}-*"), key=lambda p: p.stat().st_mtime) for kind in ("spangen", "spancheck-proved"))
GEN = Path(os.environ.get("JOIN_GEN", GEN))
ROM, CLAIM, DEEP = ROOT / "nes-contra-us/baserom.nes", SRC / "proof" / os.environ.get("JOIN_CLAIM", "t1.claim"), 0xBD
# The lowest S at which a frame begins (DEEP), and an NMI inside of one, as t3.claim has it. t1.claim and t2.claim stop all three below BD.
LAG = {"lag": 0xA7, "lag_quiet": 0x9C}
CORES = os.environ.get("JOIN_CORES", "8-13")
THREADS = str(len(os.sched_getaffinity(0))) if CORES == "all" else str(sum(int(b or a) - int(a) + 1 for a, _, b in (part.partition("-") for part in CORES.split(","))))


# Pieces that a script writes. The sound's are never committed: they are read off the ROM.
WRITTEN = {
    "draw-drain": "draw.py drain", "draw-write": "draw.py write", "draw-scroll": "draw.py scroll", "nmi-parts": "nmi.py parts",
    "flow": "flow.py flow", "load": "flow.py load", "title": "flow.py title", "title-sound": "flow.py title_sound", "start": "mkpiece.py start", "heads": "mkpiece.py heads", "engine": "mkpiece.py engine",
    "enemy-loop": "enemy.py loop", "enemy-types": "enemy.py types", "enemy-makers": "enemy.py makers",
}

def write(command):
    script, *more = command.split()
    return subprocess.run([sys.executable, SRC / "proof/pieces" / script, *more], check=True, capture_output=True, text=True).stdout


def commit():
    """The files of the last commit, not those that somebody is working on. What the sound's data say of the table is put behind it,
    and the words that all others have to carry for the sound into every calm entry and exit of a piece that doesn't have them."""
    subprocess.run(["rm", "-rf", str(SRC)], check=True)
    SRC.mkdir(parents=True)
    tree = subprocess.run(["git", "-C", str(HERE.parent.parent), "archive", "--format=tar", "HEAD:proof"], check=True, capture_output=True).stdout
    (SRC / "proof").mkdir()
    subprocess.run(["tar", "-x", "-C", str(SRC / "proof")], input=tree, check=True)
    # The scripts look for the disassembly above their own folder.
    if not (OUT / "nes-contra-us").exists():
        (OUT / "nes-contra-us").symlink_to(ROOT / "nes-contra-us")
    folder = SRC / "proof/pieces"
    table = SRC / "proof/table.set"
    FACTS.write_text(write("mkpiece.py facts"))
    table.write_text(table.read_text() + FACTS.read_text())
    for name, command in WRITTEN.items():
        there = folder / f"{name}.piece"
        if there.exists() and not command.startswith("mkpiece") and there.read_text() != write(command):
            print(f"{name}.piece isn't what {command} writes; taken as the script writes it")
    words = write("mkpiece.py words").strip()
    (folder / "sound.words").write_text(words + "\n")
    for name, command in WRITTEN.items():
        if (folder / f"{name}.set").exists():
            text = write(command)
            # The sound's own files say these facts too.
            head, sign, rest = text.partition("\ncontract ") if command.startswith("mkpiece") else ("", "", text)
            (folder / f"{name}.piece").write_text("\n".join(line for line in head.splitlines() if not line.startswith(("fact", "pair"))) + sign + rest)
    if words:
        track = "track " + " ".join(sorted(set(re.findall(r"\b0[0-7][0-9A-F]{2}(?:-0[0-7][0-9A-F]{2})?", words))))
        for name in pieces():
            there, settings, lines, bare = folder / f"{name}.piece", folder / f"{name}.set", [], False
            for line in there.read_text().splitlines():
                bare = " bare" in line if line.startswith("contract") else bare
                calm = line.startswith(("exit", "row")) and "001B=01" in line.split() and not bare
                lines.append(f"{line} {words}" if calm and words.split()[0] not in line else line)
            there.write_text("\n".join(lines) + "\n")
            if track not in settings.read_text():
                settings.write_text(settings.read_text().rstrip("\n") + f"\n{track}\n")
    return subprocess.run(["git", "-C", str(HERE), "rev-parse", "--short", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()


def pieces():
    """A piece is a file with settings; one without only states what others may use."""
    folder = SRC / "proof/pieces"
    return sorted(p.stem for p in folder.glob("*.piece") if p.with_suffix(".set").exists())


def run(args, out):
    """Exit code, seconds, peak memory in GB of this one process."""
    begin = time.time()
    with open(out, "w") as f:
        child = subprocess.Popen(["taskset", "-c", CORES, "nice", "-n", "10", *map(str, args)], stdout=f, stderr=subprocess.STDOUT)
        _, status, used = os.wait4(child.pid, 0)
    return os.waitstatus_to_exitcode(status), round(time.time() - begin), round(used.ru_maxrss / 1048576, 1)


# ---------------------------------------------------------------- the search


# Maps that a script writes instead of the search: `python3 SCRIPT WORD FOUND`, where FOUND is any found map, for the words of its table.
MADE = {"nmi": "nmi.py map", "nmi-title": "nmi.py title", "title-on": "nmi.py handover", "start0": "both.py"}
# These need a certain map: the title's first frame ends its search where the usual frames take over.
FROM = {"title-on": "title", "start0": "nmi"}
STOPS = {"title": "stop C0AB"}
# Seconds for one search. The sound engine needs longer, so it's only searched if it's named.
LIMIT = int(os.environ.get("JOIN_LIMIT", "2400"))
DONE = OUT / "done.json"


def known():
    return json.loads(DONE.read_text()) if DONE.exists() else {}


def note(name, **more):
    done = known()
    done[name] = done.get(name, {}) | more
    DONE.write_text(json.dumps(done, indent=1))
    print(name, {k: v for k, v in done[name].items() if k != "key"}, flush=True)


def sources(name):
    folder = SRC / "proof/pieces"
    own = [folder / MADE[name].split()[0], folder / "draw.py", folder / "flow.py"] if name in MADE else [folder / f"{name}.piece", folder / f"{name}.set", folder / f"{name}.with"]
    return [p for p in [*own, SRC / "proof/table.set", CLAIM] if p.exists()]


def state(name):
    """What a map was made from. The sound's facts don't count but for the sound's own pieces: see `dress`."""
    text = b"".join(p.read_bytes() for p in sources(name)) + STOPS.get(name, "").encode() + FROM.get(name, "").encode() + known().get(FROM.get(name), {}).get("key", "").encode()
    return hashlib.sha256(text if WRITTEN.get(name, "").startswith("mkpiece") else text.replace(FACTS.read_bytes(), b"")).hexdigest()


def dress():
    """Puts the present table into maps that were found with an older state of the sound's facts. That saves a search; whether the rows still hold is asked by the check in any case.
    The table in the words of a found map comes from `heads`, which takes a second."""
    model = Map(OUT / "heads.map")
    want = model.slice()
    for name, entry in known().items():
        there = OUT / f"{name}.map"
        if name == "heads" or not entry["closed"]:
            continue
        old = Map(there, head=True)
        if [line for line in old.slice().splitlines() if line.startswith(("set", "relation", "fact", "pair"))] == [line for line in want.splitlines() if line.startswith(("set", "relation", "fact", "pair"))]:
            continue
        mine, its = old.lists(), model.lists()
        keep = [line for line in old.top if not line.startswith(("set", "relation", "fact", "pair", "span-map"))]

        def number(kind, n):
            text = its[kind][n - (kind == "set")]
            if text not in mine[kind]:
                mine[kind].append(text)
            return mine[kind].index(text) + (kind == "set")

        def turn(m):
            return m[1] + (str(number("set", int(m[2]))) if m[2] != "0" else "0")

        table = []
        for line in model.top:
            words = line.split()
            if words[0] == "fact":
                table.append(re.sub(r"(=)(\d+)", turn, line))
            if words[0] == "pair":
                table.append(re.sub(r"(=)(\d+)$", turn, " ".join([*words[:3], str(number("relation", int(words[3]))), *words[4:]])) + "\n")
        new = OUT / "dress.map"
        with open(there) as source, open(new, "w") as f:
            f.write("span-map 1\n")
            f.writelines(f"set {n} {t}\n" for n, t in enumerate(mine["set"], 1))
            f.writelines(f"relation {n} {t}\n" for n, t in enumerate(mine["relation"]))
            f.writelines(table + keep)
            begun = False
            for line in source:
                begun = begun or line.startswith("contract")
                if begun:
                    f.write(line)
        new.rename(there)
        note(name, dressed=True, check=None, verdict=None)


def take(name, path):
    """The join asks for the same table everywhere, and `check` for the rest."""
    print("commit", commit())
    text = Path(path).read_text()
    (OUT / f"{name}.map").write_text(text)
    note(name, key=state(name), search=["found by its owner", path], closed=True, rows=len(re.findall(r"^row", text, re.M)), check=None, verdict=None)
    dress()


def search(names):
    print("commit", commit(), GEN.name, CHECK.name, flush=True)
    for name in names or [*(n for n in pieces() if n != "engine"), *(n for n, how in MADE.items() if (SRC / "proof/pieces" / how.split()[0]).exists())]:
        files, key = sources(name), state(name)
        claim = CLAIM
        if name in STOPS:
            claim = SRC / f"proof/{name}.claim"
            claim.write_text(CLAIM.read_text().replace("stop E740", STOPS[name] + "\nstop E740"))
        if known().get(name, {}).get("key") == key:
            continue
        found = OUT / f"{name}.map"
        found.unlink(missing_ok=True)
        if name in MADE:
            if not known().get(FROM.get(name, "heads"), {}).get("closed"):
                note(name, closed=False)
                continue
            other = OUT / f"{FROM[name]}.map" if name in FROM else next(OUT / f"{n}.map" for n in pieces() if known().get(n, {}).get("closed"))
            _, seconds, size = run([sys.executable, files[0], *MADE[name].split()[1:], other], found)
        else:
            orders = ["--with", files[2]] if files[2].suffix == ".with" else []
            _, seconds, size = run(["timeout", LIMIT, GEN, ROM, claim, files[1], found, "--piece", files[0], *orders, "--log", OUT / f"{name}.log", "--rows", "3000000"], OUT / f"{name}.out")
        rows = sum(line.startswith("row") for line in open(found)) if found.exists() else 0
        note(name, key=key, search=[seconds, size, GEN.name], closed=rows > 0, rows=rows, check=None, verdict=None, dressed=False)
    dress()


def check(names):
    for name in names or known():
        if not known()[name]["closed"] or known()[name]["verdict"]:
            continue
        one = OUT / f"{name}.one"
        one.write_text(re.sub(r"^at (\S+)$", lambda m: f"at {max(depths(m[1])):02X}", (OUT / f"{name}.map").read_text(), flags=re.M))
        code, seconds, size = run([CHECK, ROM, CLAIM, one, "--piece", "--threads", THREADS], OUT / f"{name}.ck")
        verdict = [line for line in (OUT / f"{name}.ck").read_text().splitlines() if line.startswith(("piece", "refused"))]
        note(name, check=[seconds, size], verdict=verdict[0] if verdict else f"exit {code}")


# ---------------------------------------------------------------- reading maps


def depths(text):
    return {n for part in text.split(",") for a, _, b in (part.partition("-"),) for n in range(int(a, 16), int(b or a, 16) + 1)}


def spans(values):
    runs = []
    for v in sorted(values):
        if runs and runs[-1][1] == v - 1:
            runs[-1][1] = v
        else:
            runs.append([v, v])
    return ",".join(f"{a:02X}" if a == b else f"{a:02X}-{b:02X}" for a, b in runs)


class Contract:
    __slots__ = ("assumed", "at", "bare", "calls", "head", "kind", "most", "name", "open", "rows")

    def __init__(self, words):
        self.kind, self.name, self.assumed = words[2], words[3], "assumed" in words[4:]
        self.bare = "bare" in words[4:]
        self.head, self.at, self.calls, self.open, self.rows, self.most = [], set(), set(), set(), 0, 0


class Map:
    """The contracts of a map without their rows: how each begins, what it writes, its exits, and what it calls with how much on the stack."""

    def lists(self):
        """The sets and relations by number."""
        out = {"set": [], "relation": []}
        for line in self.top:
            words = line.split(None, 2)
            if words[0] in out:
                out[words[0]].append(words[2].strip() if len(words) > 2 else "")
        return out

    def __init__(self, path, head=False):
        self.path, self.top, self.contracts, self.places = path, [], [], set()
        c = None
        for line in open(path):
            words = line.split()
            if not words or words[0].startswith("#"):
                continue
            if words[0] == "contract":
                if head:
                    break
                c = Contract(words)
                self.contracts.append(c)
                first = True
            elif c is None:
                self.top.append(line)
            elif words[0] in ("row", "row+"):
                fact = line.split("|")
                if first:
                    c.head.append(fact[0].rstrip() + "\n")
                    first = False
                if c.assumed:
                    continue
                more = next((int(w[2:]) for w in words if w.startswith("s=")), 0)
                c.rows += 1
                c.most = max(c.most, more)
                bank = next((w[2:] for w in words if re.match(r"b=\d", w)), "0-7")
                pc = int(words[1], 16)
                for b in [7] if pc >= 0xC000 else depths(bank):
                    self.places.add(b << 14 | pc & 0x3FFF)
                if len(fact) > 1 and fact[1].split()[0] == "call":
                    c.calls.add((int(fact[1].split()[1]), more))
                elif "i=1" not in words and "q=0" not in words:
                    if "001B=00" not in words:
                        c.open.add((more, "001B=01" in words, "001B=81" in words))
            else:
                if words[0] == "at":
                    c.at = depths(words[1])
                c.head.append(line)
        self.by_name = {c.name: c for c in self.contracts}

    def slice(self, name=None, assumed=False):
        """The table, or with it this contract alone, with only the sets and relations that they use. Without its other rows it's no map, but a join doesn't look at rows."""
        lists = self.lists()
        rest = [line for line in self.top if line.split()[0] not in lists]
        used = {"set": [], "relation": []}

        def number(kind, old):
            text = lists[kind][int(old) - (kind == "set")]
            if text not in used[kind]:
                used[kind].append(text)
            return used[kind].index(text) + (kind == "set")

        def word(m):
            left, sign, old = m.groups()
            return m[0] if sign == ":" and old == "0" and "~" not in left else f"{left}{sign}{number('relation' if '~' in left else 'set', old)}"

        def plain(line):
            words = line.split()
            if words[0] in ("fact", "puts"):
                return " ".join([words[0], *(re.sub(r"^(\S+)(=)(\d+)$", lambda m: m[0] if m[3] == "0" else word(m), w) for w in words[1:])])
            if words[0] == "pair":
                more = [re.sub(r"\d+$", lambda m: str(number("set", m[0])), w) if "=" in w else w for w in words[4:]]  # unless CELL=N
                return " ".join([*words[:3], str(number("relation", words[3])), *more])
            if words[0] in ("exit", "row"):
                return " ".join(re.sub(r"^([^\s:{}]+)(:)(\d+)$", word, w) for w in words)
            return line.strip()

        c = self.by_name.get(name)
        own = [] if c is None else [f"contract 0 {c.kind} {name}{' bare' if c.bare else ''}{' assumed' if assumed else ''}\n", *(h for h in c.head if not (assumed and h.startswith("at")))]
        body = [plain(line) for line in rest + own]
        head = [line for line in body if line.startswith("span-map")] or ["span-map 1"]
        sets = [f"set {n} {text}" for n, text in enumerate(used["set"], 1)] + [f"relation {n} {text}".rstrip() for n, text in enumerate(used["relation"])]
        return "\n".join([*head, *sets, *(line for line in body if not line.startswith("span-map"))]) + "\n"


def closed():
    """The pieces of the present commit that have a map."""
    return [name for name, entry in known().items() if entry["closed"] and (name in MADE or name in pieces())]


def maps():
    return {name: Map(OUT / f"{name}.map") for name in closed()}


# ---------------------------------------------------------------- the seams


def join(files, out):
    return subprocess.run(["taskset", "-c", CORES, "nice", "-n", "10", CHECK, "--join", *files, "-o", out], capture_output=True, text=True)


def ask(have, relies, name):
    """What `spancheck --join` says of this one contract."""
    a, b, out = OUT / "a.map", OUT / "b.map", OUT / "ab.map"
    a.write_text(have.slice(name, False))
    b.write_text(relies.slice(name, True))
    got = join([a, b], out)
    text = (got.stdout + got.stderr).splitlines()
    if any(line.startswith("joined") for line in text):
        return "joined"
    words = text[0].split() if text else [f"exit {got.returncode}"]
    return " ".join(w for w in words if not w.startswith(("refused", "why=", "name=", "file=", "told=")))


def demand(found, start):
    """The depths at which each contract is entered, by name. Only calls carry a depth on; `start` are the depths of the entries that nobody here calls."""
    owner = {}
    for piece, m in found.items():
        for c in m.contracts:
            if not c.assumed:
                owner.setdefault(c.name, (piece, c))
    need = defaultdict(set)
    todo = []

    def enter(name, at):
        new = at - need[name]
        if new:
            need[name] |= new
            todo.append((name, new))

    for name, at in start.items():
        enter(name, at)
    while todo:
        name, at = todo.pop()
        if name not in owner:
            continue
        piece, c = owner[name]
        for number, more in c.calls:
            enter(found[piece].contracts[number].name, {d - more for d in at})
        for more, one, quiet in c.open:
            # An NMI pushes 3 bytes. With S below the limit there it's a stop.
            for handler, fits in (("lag", not quiet), ("lag_quiet", not one)):
                there = {d - more - 3 for d in at if d - more - 3 >= LAG[handler]}
                if fits and there and c.kind != "handler":
                    enter(handler, there)
    return need


def begins(found):
    """All begins with RESET, the title of a later game, and an NMI at any depth from the limit on. Without a piece for the handler: with the frames, where it calls them."""
    ours = [c for m in found.values() for c in m.contracts if not c.assumed]
    start = {c.name: c.at or {0xFF} for c in ours if c.kind == "root" or c.kind == "handler" and not c.name.startswith("lag")}
    start |= {c.name: set(range(DEEP, 0xFD)) for c in ours if c.name.startswith("nmi_")}
    return start or {c.name: set(range(0xB7, 0xF7)) for c in ours if c.name.startswith("frame_")}


def size():
    """How much a check of what is joined has to do: each row at each depth at which its contract is entered."""
    for kind in BEGINS:
        if (OUT / f"{kind}.map").exists():
            one = {kind: Map(OUT / f"{kind}.map")}
            need = demand(one, begins(one))
            ours = [c for c in one[kind].contracts if not c.assumed]
            low = min((min(need[c.name]) - c.most, c.name) for c in ours if need.get(c.name))
            print(f"{kind}: {len(ours)} contracts, {sum(c.rows for c in ours)} rows, {sum(c.rows * len(need.get(c.name, ())) for c in ours)} checks, lowest S {low[0]:02X} in {low[1]}, {len(one[kind].places)} instructions")


def table():
    found = maps()
    checked = defaultdict(list)
    for piece, m in found.items():
        for c in m.contracts:
            if not c.assumed and c.at:
                checked[c.name].append(piece)
    ours = [c for m in found.values() for c in m.contracts if not c.assumed and c.at]
    need = demand(found, begins(found))
    rows = []
    for piece, m in found.items():
        for c in m.contracts:
            if not c.assumed:
                continue
            by = checked.get(c.name, [])
            wanted = need.get(c.name, set())
            if not by:
                verdict, short = "NOBODY", ""
            else:
                verdict = ask(found[by[0]], m, c.name)
                gone = wanted - found[by[0]].by_name[c.name].at
                short = spans(gone) if gone else ""
            rows.append((c.name, by[0] if by else "-", piece, verdict, spans(wanted), short))
    text = ["contract\thas it\trelies on it\tverdict\tneeded at\tmissing depths"] + ["\t".join(r) for r in sorted(rows)]
    (OUT / "table.tsv").write_text("\n".join(text) + "\n")
    print("\n".join(text))
    print("\nstated and never entered:", " ".join(sorted(c.name for c in ours if not need.get(c.name))))


# ---------------------------------------------------------------- the whole


# The wholes: from RESET on, from the title of a later game, and both in one map in the order that both.py names. The rest goes into each.
BEGINS = {"whole": ["nmi"], "later": ["title-sound", "title-on", "nmi-title"], "both": ["start0", "title-sound", "title-on", "nmi-title", "nmi"]}


def whole(kinds):
    """Piece after piece into one map. What doesn't fit is tried again behind the others, as it may lean on two that only state the same thing."""
    for kind, own in ((k, BEGINS[k]) for k in kinds or BEGINS):
        out, names, last = OUT / f"{kind}.map", [], {}
        others = {name for names_ in BEGINS.values() for name in names_} | {"title"}
        left = [name for name in own + sorted((n for n in closed() if n not in others), key=lambda n: (n not in ("heads", "start", "engine", "load"), n == "flow", n)) if name in closed()]
        while True:
            before = len(names)
            for name in list(left):
                begin = time.time()
                got = join([*([out] if names else []), OUT / f"{name}.map"], OUT / "trial.map") if names else subprocess.run(["cp", OUT / f"{name}.map", OUT / "trial.map"], capture_output=True, text=True)
                last[name] = ((got.stdout + got.stderr).splitlines() or ["joined"])[0][:300]
                if last[name].startswith("joined"):
                    (OUT / "trial.map").rename(out)
                    names.append(name)
                    left.remove(name)
                print(f"{kind}\t{name}\t{time.time() - begin:.0f} s\t{last[name]}", flush=True)
            if not left or len(names) == before:
                break
        rows = sum(line.startswith("row") for line in open(out))
        open_ = [line.split()[3] for line in open(out) if line.startswith("contract") and " assumed" in line]
        print(f"{kind}: {' '.join(names)}\n  {out.stat().st_size / 1e6:.0f} MB, {rows} rows, not in it: {' '.join(left) or 'none'}\n  still assumed: {' '.join(open_) or 'none'}")


def cover(files):
    found = maps()
    has = set().union(*(m.places for m in found.values()))

    def read(path):
        out = {}
        for line in open(path):
            words = line.split()
            if words and re.match(r"\d:[0-9A-F]{4}$", words[0]):
                bank, pc = words[0].split(":")
                out[int(bank) << 14 | int(pc, 16) & 0x3FFF] = words[1]
        return out

    for path in files:
        all_ = read(path)
        gone = defaultdict(list)
        for at, routine in sorted(all_.items()):
            if at not in has:
                gone[at >> 14, routine].append(at & 0x3FFF | (0xC000 if at >> 14 == 7 else 0x8000))
        print(f"{path}: {len(all_)} places, {sum(map(len, gone.values()))} in no piece")
        for (bank, routine), at in sorted(gone.items(), key=lambda item: (item[0][0], item[1][0])):
            print(f"  {bank}:{at[0]:04X}-{at[-1]:04X}\t{len(at)}\t{routine}")


if __name__ == "__main__":
    what, more = sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:]
    OUT.mkdir(exist_ok=True)
    {"search": lambda: search(more), "check": lambda: check(more), "take": lambda: take(*more), "table": table, "map": lambda: whole(more), "size": size, "cover": lambda: cover(more)}.get(what, lambda: sys.exit(__doc__))()
