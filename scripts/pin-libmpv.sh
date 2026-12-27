#!/bin/bash
# Names the build of libmpv (the player) that goes into the Windows app.
#
#   bash scripts/pin-libmpv.sh             the newest build
#   bash scripts/pin-libmpv.sh 20261210    the build of that day
#
# The build file (.github/workflows/build.yml) names one exact build and its SHA-256, so that
# nothing else can be put into the app in its place. The people who make these builds take old
# ones away after some weeks, so before a release the build file sometimes has to name a newer
# one. This fetches the file, works out its SHA-256 on this computer, checks it against the one
# GitHub lists for it, and rewrites the three MPV_ lines. Nothing is committed: look at the
# change, start "Build apps" by hand on the branch to try it, then commit it.
# Needs GitHub's `gh`, signed in.
set -euo pipefail
cd "$(dirname "$0")/.."
FROM=shinchiro/mpv-winbuild-cmake
BUILD_FILE=.github/workflows/build.yml

tag=${1:-$(gh api "repos/$FROM/releases/latest" --jq .tag_name)}
case "$tag" in '' | *[!0-9A-Za-z._-]*) echo "That is not the name of a build: $tag"; exit 1 ;; esac
found=$(gh api "repos/$FROM/releases/tags/$tag" --jq '.assets[] | select(.name | test("^mpv-dev-x86_64-[0-9]+-git-[0-9a-f]+[.]7z$")) | .name + " " + (.digest // "")')
if [ -z "$found" ] || [ "$(printf '%s\n' "$found" | wc -l | tr -d ' ')" != 1 ]; then
  echo "Build $tag does not have exactly one libmpv file for 64-bit Windows. Nothing was changed."
  exit 1
fi
name=${found%% *}
listed=${found#* }
listed=${listed#sha256:}

folder=$(mktemp -d)
gh release download "$tag" --repo "$FROM" --pattern "$name" --dir "$folder"
sum=$( (shasum -a 256 "$folder/$name" 2>/dev/null || sha256sum "$folder/$name") | cut -d' ' -f1)
rm -f "$folder/$name"
rmdir "$folder"
case "$sum" in *[!0-9a-f]*) sum="" ;; esac
[ ${#sum} = 64 ] || { echo "Could not work out the file's SHA-256. Nothing was changed."; exit 1; }
if [ -n "$listed" ] && [ "$listed" != "$sum" ]; then
  echo "The file's SHA-256 is not the one GitHub lists for it. Nothing was changed."
  exit 1
fi

sed -i.bak -E "s|^(  MPV_BUILD: ).*|\\1\"$tag\"|; s|^(  MPV_FILE: ).*|\\1$name|; s|^(  MPV_SHA256: ).*|\\1$sum|" "$BUILD_FILE"
rm -f "$BUILD_FILE.bak"
if [ "$(grep -cE "^  MPV_(BUILD: \"$tag\"|FILE: $name|SHA256: $sum)\$" "$BUILD_FILE")" != 3 ]; then
  echo "The build file does not have its three MPV_ lines as this script expects them. Look at it before going on."
  exit 1
fi
echo "The Windows app will be built with libmpv $tag:"
echo "  $name"
echo "  SHA-256 $sum"
echo "Now: look at the change (git diff), try a test build (GitHub, Actions, Build apps,"
echo "Run workflow, this branch), then commit it."
