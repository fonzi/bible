#!/bin/bash
# The golden pictures (tests/golden): draws each page and what opens on it, and
# compares it with how it's meant to look, dot for dot.
#   scripts/golden.sh [name…]            all of them, or these
#   scripts/golden.sh --accept [name…]   keep the new ones as they are now
# What differs is in a new folder each time (GOLDEN_OUT names one): the new
# picture, and where it differs in red. Kept as lossless .webp, a third the size
# (scripts/golden-pack.py, with python3-pil).
cd "$(dirname "$0")/.." || exit 1
accept=; [ "$1" = --accept ] && { accept=1; shift; }
export CARGO_INCREMENTAL=0 LC_ALL=C.UTF-8 TZ=UTC GSK_RENDERER=cairo GTK_A11Y=none GDK_BACKEND=x11
export FONTCONFIG_FILE=$PWD/tests/golden/fonts.conf XDG_CURRENT_DESKTOP=GNOME
export GOLDEN_OUT=${GOLDEN_OUT:-$(mktemp -d /tmp/golden.XXXXXX)}
GOLDEN_IN=$(mktemp -d /tmp/golden-in.XXXXXX) && export GOLDEN_IN
mkdir -p "$GOLDEN_OUT"
python3 scripts/golden-pack.py unpack tests/golden "$GOLDEN_IN" || exit 1
bin=$PWD/$(cargo test -p bible-app --no-run 2>&1 | sed -n 's/.*unittests src\/main.rs (\(.*bible_app-[0-9a-f]*\)).*/\1/p' | head -1)
[ -f "$bin" ] || { echo "It doesn't build"; exit 1; }
names=("$@")
[ ${#names[@]} -gt 0 ] || mapfile -t names < <(python3 -c 'import json; [print(p["name"]) for p in json.load(open("tests/golden/states.json"))["pictures"]]')
one() {
  cd app || exit 1
  log=$GOLDEN_OUT/$2.log
  GOLDEN=$2 timeout 150 xvfb-run -a -s "-screen 0 1600x1200x24" "$1" --ignored --exact golden::golden >"$log" 2>&1 && exit 0
  why=$(grep -A1 'panicked at' "$log" | sed -n 2p | cut -c1-400)
  echo "$2: ${why:-it ended by itself}"
}
export -f one
printf '%s\n' "${names[@]}" | xargs -P "${JOBS:-$(nproc)}" -I{} bash -c "one '$bin' '{}'" | tee "$GOLDEN_OUT/all.txt"
if [ -n "$accept" ]; then
  python3 scripts/golden-pack.py keep "$GOLDEN_OUT" tests/golden "$GOLDEN_IN" || exit 1
  exit 0
fi
if [ -s "$GOLDEN_OUT/all.txt" ]; then
  echo "$(wc -l <"$GOLDEN_OUT/all.txt") of ${#names[@]} aren't as they're meant to be. See $GOLDEN_OUT"
  exit 1
fi
echo "All ${#names[@]} are as they're meant to be, by day and by night"
