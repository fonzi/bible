#!/bin/bash
# The whole suite, sooner: the app's tests in small batches, one per core, each
# in a process and a screen of its own (one long process grows to several GB).
# Prints only what failed. JOBS=n for more or fewer at once.
cd "$(dirname "$0")/.." || exit 1
export BIBLE_WALKS_MUST_RUN=1 CARGO_INCREMENTAL=0
out=$(mktemp -d)
cargo test --workspace --no-run >"$out/build" 2>&1 || { grep -A12 '^error' "$out/build"; exit 1; }
bin=$PWD/$(sed -n 's/.*unittests src\/main.rs (\(.*bible_app-[0-9a-f]*\)).*/\1/p' "$out/build" | head -1)
"$bin" --list 2>/dev/null | sed -n 's/: test$//p' >"$out/all"
n=12
awk -v n=$n -v d="$out" '{print > (d "/part" (NR % n))}' "$out/all"
one() { cd app && xvfb-run -a "$1" --exact $(cat "$2") >"$2.log" 2>&1; echo $? >"$2.rc"; }
export -f one
seq 0 $((n - 1)) | xargs -P "${JOBS:-$(nproc)}" -I{} bash -c "one '$bin' '$out/part{}'"
cargo test --workspace --exclude bible-app --no-fail-fast >"$out/rest.log" 2>&1; echo $? >"$out/rest.rc"
# the app's checks outside itself: what the packages install and may reach
cargo test -p bible-app --test '*' --no-fail-fast >"$out/packages.log" 2>&1; echo $? >"$out/packages.rc"
ran=$(cat "$out"/*.log | sed -n 's/^test result: .* \([0-9]*\) passed; \([0-9]*\) failed.*/\1 \2/p' | awk '{p+=$1; f+=$2} END {print p " passed, " f " failed"}')
echo "$ran ($(wc -l <"$out/all") in the app). Logs: $out"
grep -h 'panicked at' -A4 "$out"/*.log | grep -v '^ *[0-9]*:\|^ *at ' | cut -c1-300 | head -60
# GTK's complaints, but for the ones that come with how the tests are set up
odd=$(cat "$out"/part*.log | sed -nE 's/.*(CRITICAL|WARNING) \*\*: [0-9:.]+: //p; s/^[0-9: -]+(CRIT|WARN) +\[[^]]*\] //p' | grep -vf scripts/known-complaints.txt | sort | uniq -c)
[ -z "$odd" ] || { echo "GTK complained of something new:"; echo "$odd"; exit 1; }
# a batch that died without a result counts as failed
! grep -Lx 0 "$out"/*.rc | grep .
