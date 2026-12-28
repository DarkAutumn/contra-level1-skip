#!/bin/sh
# Fetches the test programs. No .nes file is in this repository, and most of these carry no licence: test_roms/sources.tsv says from
# where they come, with a hash for each. The tests need them all; run this once before `cargo test`.
set -eu
cd "$(dirname "$0")/test_roms"
mkdir -p fetched

get() { # FILE URL SHA256
    if [ -f "$1" ] && echo "$3  $1" | sha256sum --check --status; then return; fi
    mkdir -p "$(dirname "$1")"
    curl -fsSL --retry 3 --max-time 120 -A "Mozilla/5.0" "$2" -o "$1.part"
    echo "$3  $1.part" | sha256sum --check --quiet
    mv "$1.part" "$1"
}

grep -v '^#' sources.tsv | while IFS="$(printf '\t')" read -r file hash url; do
    get "$file" "$url" "$hash"
done
unzip -o -q -j fetched/dmc_dma_start_test_v2.zip '*/dmc_dma_start_test_v2.nes' '*/README.txt' -d fetched
echo "$(grep -vc '^#' sources.tsv) files are there, as their hashes say."
