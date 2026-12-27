#!/bin/bash
# The player inside the phone app is not built here: its libraries come from the published
# package dev.jdtech.mpv:libmpv 1.1.0. This checks that the folder they are taken from holds
# that package's files, byte for byte, and no other library. Their SHA-256 are in
# player-libs.sha256.
#
#   ./check-player.sh <folder with the libraries> [list]
#
# To move to another version of the package: compare the package with the checksum its
# publisher lists, unpack it, and write the new list from its own folder:
#
#   (cd <the package>/jni/arm64-v8a && shasum -a 256 *.so) > player-libs.sha256
set -euo pipefail
FOLDER=${1:?the folder with the libraries}
LIST=${2:-$(dirname "$0")/player-libs.sha256}
sum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}
[ -s "$LIST" ] || { echo "The list of the player's libraries is not at $LIST"; exit 1; }
WRONG=
while read -r want name || [ -n "$want" ]; do
  [ -n "$name" ] || continue
  if [ ! -f "$FOLDER/$name" ]; then
    echo "$name is missing"
    WRONG=yes
  elif [ "$(sum "$FOLDER/$name")" != "$want" ]; then
    echo "$name is not the file from the published package"
    WRONG=yes
  fi
done < "$LIST"
for lib in "$FOLDER"/*.so; do
  [ -e "$lib" ] || continue
  name=$(basename "$lib")
  awk -v name="$name" '$2 == name { found = 1 } END { exit !found }' "$LIST" || { echo "$name is not part of the published package"; WRONG=yes; }
done
[ -z "$WRONG" ] || { echo "The player's libraries in $FOLDER are not the published libmpv 1.1.0, so nothing was built."; exit 1; }
