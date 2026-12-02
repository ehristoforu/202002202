#!/bin/sh
# Install a portable Zolt build into the current user's home.
set -eu

prefix="${PREFIX:-$HOME/.local}"
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

install -d "$prefix/bin" "$prefix/share/applications" \
  "$prefix/share/icons/hicolor/scalable/apps"
install -m755 "$here/zolt" "$prefix/bin/zolt"
install -m644 "$here/zolt.desktop" "$prefix/share/applications/zolt.desktop"
install -m644 "$here/zolt.svg" "$prefix/share/icons/hicolor/scalable/apps/zolt.svg"

echo "Installed zolt to $prefix/bin/zolt"
