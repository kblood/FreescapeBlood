#!/usr/bin/env bash
# Runs Blood on the last commit plus the working files of one lane, so that the half-done
# work of other lanes does not matter.
#   tools/lane.sh LANE check|test|lint|build ARGS...
# Output files (-o) and target/ are relative to target/lanes/LANE.
set -eu
cd "$(dirname "$0")/.."
. tools/env.sh
lane=$1; shift
case $lane in
    rules) own="src/engine/messages.blood src/engine/rules.blood" ;;
    streams) own="src/engine/streams.blood" ;;
    groups) own="src/engine/groups.blood" ;;
    player) own="src/engine/player.blood" ;;
    scene) own="src/engine/scene.blood src/engine/skybox.blood src/tools/picture.blood" ;;
    host) own="native/fs_host.c src/tools/hosttest.blood" ;;
    hud) own="src/app/hud.blood" ;;
    sound) own="src/engine/sfx.blood native/fs_audio.c src/tools/sounds.blood" ;;
    audit) own=$(ls src/tools/audit*.blood) ;;
    app) own="src/app/main.blood src/app/data.blood" ;;
    # Everything as it lies.
    all) own=$(git ls-files -mo --exclude-standard src native || true) ;;
    *) echo "no lane $lane"; exit 2 ;;
esac
dir=target/lanes/$lane
mkdir -p "$dir/target"
rm -rf "$dir/src" "$dir/native"
git archive HEAD package.blood src native tools | tar -x -C "$dir"
for f in $own; do if [ -f "$f" ]; then cp "$f" "$dir/$f"; fi; done
cd "$dir"
exec "$BLOOD" "$@" < /dev/null
