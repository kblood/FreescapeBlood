#!/usr/bin/env bash
# Runs the Blood port and the Rust original on the real game files and compares every line.
#   tools/parity.sh [DATA_DIR]     default: the test data of FreescapeBevy
set -eu
cd "$(dirname "$0")/.."
. tools/env.sh
DATA="${1:-../FreescapeBevy/tests/data}"
mkdir -p target
"$BLOOD" build --release freescape.tools.main -o target/freescape-dump.exe < /dev/null &
blood=$!
cargo build --release --quiet --manifest-path tools/rust-dump/Cargo.toml 2> target/rust-build.log || { cat target/rust-build.log; exit 1; }
wait $blood
target/freescape-dump.exe "$DATA" target/blood.txt &
port=$!
tools/rust-dump/target/release/rust-dump.exe "$DATA" target/rust.txt
wait $port
if cmp target/blood.txt target/rust.txt; then
    echo "PARITY OK: $(wc -l < target/rust.txt) lines, $(grep -c '^run ' target/rust.txt) VM runs, $(grep -c '^picture ' target/rust.txt) pictures"
else
    diff target/blood.txt target/rust.txt | head -20 | cut -c1-600
    exit 1
fi
