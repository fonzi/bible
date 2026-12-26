#!/usr/bin/env bash
# The walks as GitHub's machine sees them, and a newcomer too: only the King
# James and the World English Bibles, no commentary, no dictionary, and not
# the Inter font. Run as root (it hides them in a namespace of its own;
# nothing on the computer changes). Build the tests first:
#   cargo test -p bible-app --no-run
set -e
cd "$(dirname "$0")/.."
bin=$(cargo test -p bible-app --no-run 2>&1 | sed -n 's/.*unittests src\/main.rs (\(.*\)).*/\1/p')
few=$(mktemp -d); none=$(mktemp -d)
trap 'rm -rf "$few" "$none"' EXIT
cp -r /usr/share/sword/. "$few"
find "$few/mods.d" -name '*.conf' ! -name 'eng*' ! -name 'globals.conf' -delete
export few none bin
BIBLE_WALKS_MUST_RUN=1 unshare -m bash -c '
  mount --bind "$few" /usr/share/sword
  [ -d /usr/share/fonts/opentype/inter ] && mount --bind "$none" /usr/share/fonts/opentype/inter
  XDG_CACHE_HOME="$none" xvfb-run -a "$bin" --test-threads=1 "$@"' _ "${@:-walks::}"
