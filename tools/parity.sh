#!/usr/bin/env bash
# Runs the Blood port and the Rust original on the real game files and compares every line: the
# data, geometry and pictures; random play of the whole game; random play on the rules alone; and
# the original's saved routes from the start of the game to its end.
#   tools/parity.sh [DATA_DIR]     default: the test data of FreescapeBevy
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
DATA="${1:-../FreescapeBevy/tests/data}"
# The original is read from this commit, not from the working tree, where other work may be going on.
BEVY=554b83d23037b9393914ed9ffe48ac0cf3a765c7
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
ROUTES=target/bevy/crates/freescape-data/tests
parts=("data:" "play0:0" "play1:1" "play2:2" "rules0:r0" "rules1:r1" "rules2:r2" "routes:route $(echo $ROUTES/route_*.txt)")
jobs=()
for part in "${parts[@]}"; do
    name=${part%%:*}
    # shellcheck disable=SC2086
    target/freescape-dump.exe "$DATA" "target/blood-$name.txt" ${part#*:} & jobs+=($!)
    # shellcheck disable=SC2086
    tools/rust-dump/target/release/rust-dump.exe "$DATA" "target/rust-$name.txt" ${part#*:} & jobs+=($!)
done
for job in "${jobs[@]}"; do wait $job; done
for part in "${parts[@]}"; do
    name=${part%%:*}
    cmp "target/blood-$name.txt" "target/rust-$name.txt" && continue
    diff "target/blood-$name.txt" "target/rust-$name.txt" | head -20 | cut -c1-600
    exit 1
done
count() { cat $2 | grep -c "$1"; }
echo "PARITY OK: $(count '' target/rust-data.txt) lines of data, $(count '^picture ' target/rust-data.txt) pictures," \
    "$(count '^step ' 'target/rust-play0.txt target/rust-play1.txt target/rust-play2.txt') frames of play," \
    "$(count ' at ' 'target/rust-rules0.txt target/rust-rules1.txt target/rust-rules2.txt') acts on the rules," \
    "$(count '^end 1 ' target/rust-routes.txt) routes won"
