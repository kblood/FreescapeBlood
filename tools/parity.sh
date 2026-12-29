#!/usr/bin/env bash
# Runs the Blood port and the Rust original on the real game files and compares every line:
# the data, geometry and pictures, and two rounds of random play through all areas.
#   tools/parity.sh [DATA_DIR]     default: the test data of FreescapeBevy
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
DATA="${1:-../FreescapeBevy/tests/data}"
# The original is read from this commit, not from the working tree, where other work may be going on.
BEVY=6f0d1010d771caf646aed740c0ad9b069f353e88
mkdir -p target
if [ "$(cat target/bevy/COMMIT 2>/dev/null)" != $BEVY ]; then
    rm -rf target/bevy
    mkdir target/bevy
    git -C ../FreescapeBevy archive $BEVY Cargo.toml crates | tar -x -C target/bevy
    echo $BEVY > target/bevy/COMMIT
fi
"$BLOOD" build --release freescape.tools.main -o target/freescape-dump.exe < /dev/null &
blood=$!
cargo build --release --quiet --manifest-path tools/rust-dump/Cargo.toml 2> target/rust-build.log || { cat target/rust-build.log; exit 1; }
wait $blood
jobs=()
for part in "" 0 1; do
    target/freescape-dump.exe "$DATA" "target/blood$part.txt" $part & jobs+=($!)
    tools/rust-dump/target/release/rust-dump.exe "$DATA" "target/rust$part.txt" $part & jobs+=($!)
done
for job in "${jobs[@]}"; do wait $job; done
for part in "" 0 1; do
    cmp "target/blood$part.txt" "target/rust$part.txt" && continue
    diff "target/blood$part.txt" "target/rust$part.txt" | head -20 | cut -c1-600
    exit 1
done
echo "PARITY OK: $(wc -l < target/rust.txt) lines, $(grep -c '^run ' target/rust.txt) VM runs," \
    "$(grep -c '^picture ' target/rust.txt) pictures, $(cat target/rust[01].txt | grep -c '^step ') steps of play"
