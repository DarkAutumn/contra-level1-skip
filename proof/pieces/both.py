"""Power-on and any later title in one map: writes the start behind RESET as a map of its own.

    python3 both.py nmi.map > start0.map
    spancheck --join start0.map title-sound.map title-on.map nmi-title.map nmi.map nmi-parts.map draw-drain.map flow.map load.map draw-scroll.map draw-write.map player.map enemy-loop.map enemy-types.map enemy-makers.map engine.map heads.map start.map -o both.map

Contract 0 of a map has to be the one that RESET enters, and the silent sound of the title has to stand before the usual lag handler. So the start goes first, with `main` only stated. The claim is `nmi.py claim`.
"""

import sys
from pathlib import Path

lines = Path(sys.argv[1]).read_text().splitlines()
at = [i for i, line in enumerate(lines) if line.startswith("contract")]
main = lines[at[1]:at[2]]
said = [line for line in main if line.startswith(("writes", "puts"))] + [next(line for line in main if line.startswith("row"))]
print("\n".join([*lines[:at[1]], "contract 1 root main assumed", *said]))
