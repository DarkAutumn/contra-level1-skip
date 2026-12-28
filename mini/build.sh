#!/bin/sh
# Builds every program into mini/out and compares its SHA-256. Needs ca65 and ld65.
# Beside each .nes: the listing (.lst) and the labels (.lbl), which don't go into git either.
set -eu
cd "$(dirname "$0")"
mkdir -p out

build() { # name, SHA-256, source, options
    name=$1 hash=$2 source=$3
    shift 3
    ca65 -g "$@" -l "out/$name.lst" "src/$source" -o "out/$name.o"
    ld65 -C src/unrom.cfg "out/$name.o" -o "out/$name.nes" -Ln "out/$name.lbl"
    if ! echo "$hash  out/$name.nes" | sha256sum --check --quiet; then
        sha256sum "out/$name.nes"
        exit 1
    fi
}

# The first four hashes are those of docs/research/checker-design.md, section 4.
build toy-true   182ad5b4d306cd5607236bd1b2ba48afba2e45b7b6867e6f869ba11df9f02056 toy.s -D COARSE=23 -D FINE=253
build toy-every  8b7c2c6168c097be34bca74397eebf185d885d1b6d964ad8d569fc7d9e21247c toy.s -D COARSE=23 -D FINE=253 -D EVERY=1
build toy-peek2  63e730cb1b116cfd69cac9e35b928d8c368d27a92c77f7cd0592d638d37fc163 toy.s -D COARSE=23 -D FINE=253 -D PEEK=2
build toy-peek4  631044e0bc918bc60a4450abe85147232f0365d2175feb9c1ebe403dff026c02 toy.s -D COARSE=23 -D FINE=253 -D PEEK=4
build toy-any    66367ed3e5ece07def9c5e7253a326461665df9308ef64321cad1c89a5ddb32e toy.s -D COARSE=23 -D FINE=253 -D ANY=1
build toy-second 75d420706b82b42768545dd0bcf3fa620b5cf588b1146d872b27c047440cf27b toy.s -D COARSE=23 -D FINE=236 -D SECOND=1
build mini-easy  aca7d0631228590d41b560aa53b628c1978102d01db67613c1285ba84c90fceb mini.s -D EASY=1
build mini-easy-bug 10e235f4017e925bddd4f9706b46dc760afaec3054d3121072a2cd1387faac58 mini.s -D EASY=1 -D BUG=1
build mini-blind-1 746bfa8fea9165492d0d176953c2ac7817c52e7bb2eea699606da68643c7cf2f mini.s -D EASY=1 -D BLIND_BUG=1
build mini-blind-2 66c09e5ff0947f3a92e54af8b9890ec971d8f36b4bffb5418eb099a79445b38f mini.s -D EASY=1 -D BLIND_CORRECT=1
build mini       05a3da9ae2dacc1399778ce7e990a98eefeb81ab09125972b07589c4962dae3a mini.s
build mini-bug   4cf4238307fcf7922ad41db6833864c82676d2a0597e8f06596afb4a3ec1d229 mini.s -D BUG=1
build mini-nest  f8b2e70d0e926beda0617b2addebb3201eff1007af44607bc8d1875cf4d0fd5b mini.s -D COARSE=22 -D FINE=197
