"""Who calls play_sound in T1, and with which sound numbers: from the walk in reach.py. Untrusted, no proof.

    python3 callers.py > sounds.tsv        some 5 minutes
"""

import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import reach  # noqa: E402
from program import Instruction, show  # noqa: E402

PLAY = reach.place(reach.N["play_sound"])[1]
walk = reach.walk()
sounds = defaultdict(int)
for (_, at, *_), state in walk.states.items():
    i = Instruction(at)
    if i.name in ("JSR", "JMP") and i.arg == PLAY:
        sounds[at] |= state.a
print("# Made by callers.py. place, routine, the sound numbers as far as the walk knows them", "" if walk.complete else "(NOT COMPLETE)")
for at in sorted(sounds):
    print(show(at), reach.S.routine(at), reach.text(sounds[at]), sep="\t")
