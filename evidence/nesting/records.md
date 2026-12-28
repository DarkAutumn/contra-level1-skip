# Chains of nested logic frames, made by buttons alone

Unchanged ROM, RAM zero at power-on, no pokes. `scripts/chain.py FILE PHASE` replays a file on the proof-checked `ratnes` and reads the chain from its own stack bytes. Bytes = what the
suspended handlers leave on the stack: `$FF` minus the stack pointer just before the last nested NMI. All but the last were found with `contra nesting chase`, the search of `0d4e40d`, and all may press opposite directions. `hbridge` and `qthree` are in `crates/corpus/`. On several threads the search then was not the same twice, so none of these runs can be repeated exactly.

| File | Phase | Depth | Bytes | In frame | Return addresses from the idle loop up, all `$C0xx` | Search |
|---|---|---|---|---|---|---|
| `depth-3.pads` | 1/1 | 3 | 13 | 7814 | 5D, B3 B5 B2 | corpus input c41, 7700-8060, first version of the search, seed 1 |
| `depth-5-bridge.pads` | 0/0 | 5 | 27 | 1786 | 5D, AF B2 B5 B0 B1 | `hbridge` 1700-2440, first version, seed 1 |
| `depth-8-bridge.pads` | 0/0 | 8 | 36 | 1787 | 5D, B5 B3 B2 B5 AF B4 B5 B0 | `hbridge` 1700-2440, walk and beam, seed 1, 7 jobs, 57 s |
| `depth-10-bridge.pads` | 0/0 | 10 | 45 | 1793 | 5D, B5 B5 AF B4 B5 B0 B2 B5 B4 AF | the same run, 88 s |
| `bytes-089-bridge.pads` | 0/0 | 16 | 89 | 1797 | 5D, B2 B0 B2 B0 B0 B1 B5 B4 B5 B3 B0 AF AF AF AF B0 | `hbridge` 1700-2440, with the music's timetable, seed 4, 16 jobs, 92 s |
| `bytes-101-screen3.pads` | 0/0 | 21 | 101 | 3427 | 59, B5 B5 B0 AF B5 B5 AF B2 B2 B5 B0 B4 B4 B5 B0 B1 B5 AF B2 B1 B0 | `contra nesting beam qthree.pads DIR --frames 3370-3400 --seed 1 --width 800 --jobs 20`, 53 s |
