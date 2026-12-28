#!/bin/sh
# Finds the inputs again that `contra search` has found, and says whether they are those of this folder:
#
#     crates/corpus/search.sh DIR [NAME..]
#
# DIR gets the inputs, and a log of each search. It builds first. JOBS says on how many threads (6); the result doesn't depend on it, and all of them take
# about an hour. After a change to the search or the core's timing they come out different, which is no error: what counts are the files, and seeds.tsv says
# what each reaches. To take new ones, copy them here, give their number of frames in seeds.tsv, and run `contra corpus` with --update. Then run ratnes and Mesen
# (scripts/compare.py).
#
# hstart, hbridge, hthree, hwall and hten come from earlier versions of the search, so nothing makes them again. They are kept because of what happens in them:
# logic frames that are longer than a frame, up to 171 in a row, and in three of them an NMI that starts one on top of another. Such inputs come from
# goals like `at2,busy50`, `spread,busy60` and `spread,wall,busy60`, for two players.
set -eu
[ $# -gt 0 ] || { sed -n '2,5p' "$0"; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
shift
names=${*:-w1 w2 p1 p2 p3 qthree b1}
cd "$root/crates"
cargo build --release --offline --quiet -j "${JOBS:-6}" --bin contra
cd "$root"
status=0

for name in $names; do
    case $name in
        # Level 1 by one player and by two, and a screen of level 2.
        w1) goals="--to wall,door,level2,screen1" ;;
        w2) goals="--style two --to wall,door,level2,screen1" ;;
        # The parts of the wall one after the other, in three orders.
        p1) goals="--to wall,left,right,sniper,door --seed 11" ;;
        p2)
            # The left turret hides the right one from normal guns. Here both have spread guns already.
            head -n 3860 crates/corpus/hwall.pads > "$out/before.pads"
            goals="--style two --after $out/before.pads --to wall,right,sniper,left,door --seed 12"
            ;;
        p3) goals="--style two --to wall,sniper,left,right,door --seed 13" ;;
        # Seven soldiers, both players standing still, and work for about one frame, held until the music is quiet: where a chain of nested NMIs can grow.
        qthree)
            head -n 1850 crates/corpus/hbridge.pads > "$out/before.pads"
            goals="--style two --after $out/before.pads --to steady72@31500 --beam 60 --seed 31"
            ;;
        # A short one for the goals that the heavy scenes come from.
        b1) goals="--style two --to at1,busy10 --beam 30 --tries 6" ;;
        *) echo "$name: no such input" >&2; exit 2 ;;
    esac
    # shellcheck disable=SC2086
    crates/target/release/contra search "$out/$name.pads" --jobs "${JOBS:-6}" $goals > "$out/$name.log"
    if cmp -s "$out/$name.pads" "crates/corpus/$name.pads"; then
        echo "$name: the same"
    else
        echo "$name: another input"
        status=1
    fi
done
exit $status
