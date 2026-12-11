#!/bin/bash
# Build the Arch package as an Arch user would, with makepkg and Arch's own
# makepkg.conf (LTO default and all), then install it and start the app.
# Runs as root in an archlinux container. The package lands in out/.
#
#   ci-build.sh local   from this checkout, packed like GitHub's source
#                       download (a release being made: its tag doesn't
#                       exist yet)
#   ci-build.sh tag     from the release's own source download, exactly as
#                       users get it
set -euo pipefail
mode=${1:-local}

ver=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
pkgver=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
if [ "$pkgver" != "$ver" ]; then
  echo "The PKGBUILD says $pkgver but Cargo.toml says $ver: update pkgver"
  exit 1
fi

pacman -Syu --noconfirm --needed base-devel git rust pkgconf \
  gtk4 libadwaita gst-plugins-good gst-plugins-base-libs xorg-server-xvfb

# makepkg won't run as root
id builder >/dev/null 2>&1 || useradd -m builder
rm -rf /home/builder/pkg
cp -r packaging/arch /home/builder/pkg
rm -f /home/builder/pkg/ci-build.sh
if [ "$mode" = local ]; then
  # the same layout as GitHub's tag download, so the PKGBUILD finds it
  # and makepkg uses it instead of downloading
  git config --global --add safe.directory "$PWD"
  git archive --prefix="bible-$ver/" -o "/home/builder/pkg/bible-app-$ver.tar.gz" HEAD
fi
chown -R builder /home/builder/pkg
(cd /home/builder/pkg && sudo -u builder makepkg --noconfirm)

# the app itself, not the -debug package beside it
pkg=$(ls /home/builder/pkg/bible-app-"$ver"-*-x86_64.pkg.tar.zst)
pacman -U --noconfirm "$pkg"
bible-app --help >/dev/null

# it starts and keeps running (timeout ends it: exit 124)
set +e
xvfb-run -a timeout 15 bible-app > run.log 2>&1
code=$?
set -e
cat run.log
if [ "$code" != 124 ]; then
  echo "The app quit or crashed (exit $code)"
  exit 1
fi
if grep -iE "error while loading shared libraries|Failed to load module|No GSettings schemas" run.log; then
  echo "The app is missing something it needs"
  exit 1
fi

mkdir -p out
cp "$pkg" out/
echo "Built, installed and started $(basename "$pkg")"
