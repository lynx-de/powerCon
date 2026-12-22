#!/usr/bin/env bash
# Build the AppImage from the release binary.
#
#   cargo xtask frontend && cargo build --release -p powercon
#   packaging/linux/build-appimage.sh target/release/powercon dist/powercon-linux-x86_64.AppImage
#
# WebKitGTK is not in the image: the system's webkit2gtk-4.1 is used (docs/decisions.md, D29).
# appimagetool and the AppImage runtime are pinned and checksummed; the runtime is passed in so
# appimagetool does not fetch one at build time. Runs without FUSE (CI containers).
set -euo pipefail

APPIMAGETOOL_VERSION=1.9.1
APPIMAGETOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME_VERSION=20251108
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

app="$1" out="$2"
here="$(cd "$(dirname "$0")" && pwd)"
icon="$here/../../src-tauri/icons/icon.png"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fetch() { # url sha256 dest
  curl --fail --silent --show-error --location -o "$3" "$1"
  echo "$2  $3" | sha256sum --check --quiet
}
fetch "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-x86_64.AppImage" \
  "$APPIMAGETOOL_SHA256" "$work/appimagetool"
fetch "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_VERSION/runtime-x86_64" \
  "$RUNTIME_SHA256" "$work/runtime"
chmod +x "$work/appimagetool"

dir="$work/powerCon.AppDir"
mkdir -p "$dir/usr/bin" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/512x512/apps"
install -m 755 "$app" "$dir/usr/bin/powercon"
# AppRun is the program itself, not a shell script: a shell keeps its script open on a file
# descriptor that every program powerCon starts would inherit, holding this image's mount (and
# its AppImage process) alive after powerCon ends.
ln -s usr/bin/powercon "$dir/AppRun"
install -m 644 "$here/powercon.desktop" "$dir/powercon.desktop"
install -m 644 "$here/powercon.desktop" "$dir/usr/share/applications/powercon.desktop"
install -m 644 "$icon" "$dir/powercon.png"
install -m 644 "$icon" "$dir/usr/share/icons/hicolor/512x512/apps/powercon.png"
ln -s powercon.png "$dir/.DirIcon"

mkdir -p "$(dirname "$out")"
# TMPDIR: it unpacks itself there; in the shared /tmp somebody else could have put files there.
TMPDIR="$work" ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$work/appimagetool" --no-appstream \
  --runtime-file "$work/runtime" "$dir" "$out"
ls -la "$out"