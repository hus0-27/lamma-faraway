#!/bin/bash
# Puts this version's files on the Releases page (tag "latest"), where the website and the app's
# own "Update" button look. Run by the last job of .github/workflows/build.yml with the Windows
# and Mac files together, and by hand with the Android APK.
#
#   scripts/publish-release.sh FILE...
#
# With LAMMA_PUBLISH_REHEARSAL=1 it only says what it would do and writes nothing (test builds).
# Only a new version is published: raise `version` in Cargo.toml and write its lines in NEWS.md.
# With the version unchanged nothing happens, so every push doesn't tell friends to update.
# Friends' apps offer it once it is sealed too: scripts/seal-release.sh, on Hussam's Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

# The website's second way to read the release (site/lib/release.ts).
write_list() {
  gh api "repos/{owner}/{repo}/releases/tags/latest" --jq '{body, published_at, assets: [.assets[] | select(.name != "release.json") | {name, size, digest, updated_at, url, browser_download_url}]}' > release.json
  gh release upload latest release.json --clobber
  rm release.json
}

REHEARSAL=${LAMMA_PUBLISH_REHEARSAL:-}
if [ -z "$REHEARSAL" ]; then
  gh release view latest >/dev/null 2>&1 || gh release create latest --prerelease --title "Lamma $VERSION" --notes "" || true
fi
have=$(gh release view latest --json assets --jq '.assets[].name')
new=no
for file in "$@"; do
  name=$(basename "$file")
  [ -f "$file" ] || { echo "$file is not there"; exit 1; }
  case "$name" in *"-$VERSION-"*) ;; *) echo "$name should have the version $VERSION in its name"; exit 1 ;; esac
  grep -qxF "$name" <<<"$have" || new=yes
done
if [ -n "$REHEARSAL" ]; then
  # A test build: the files arrived and the Releases page can be read. Say what would happen.
  echo "Rehearsal only, nothing is written. These files arrived:"
  ls -l "$@"
  if [ $new = no ]; then
    echo "From main: Lamma $VERSION is already out, so nothing would be published."
  else
    echo "From main: these would be published as Lamma $VERSION, in place of the files with the same ending."
    echo "Keys in core/release-keys.txt: $(grep -cE '^[0-9a-f]{64}$' core/release-keys.txt || true) of 2 (a version goes out only with both)."
  fi
  exit 0
fi
if [ $new = no ]; then
  echo "::notice::Lamma $VERSION is already out, so nothing was published. To send this to friends, raise the version in Cargo.toml and add its lines to NEWS.md."
  write_list
  exit 0
fi

# A version goes out only with Hussam's two public keys inside it (core/release-keys.txt). Without
# them it could never be told about the version after it.
[ "$(grep -cE '^[0-9a-f]{64}$' core/release-keys.txt || true)" = 2 ] || { echo "Nothing was published: core/release-keys.txt needs its two keys first (the top of core/examples/seal.rs says how they are made)."; exit 1; }
[ -z "${LAMMA_SEAL_TEST_KEY:-}" ] || { echo "Nothing was published: this build accepts a test seal."; exit 1; }

gh release upload latest "$@" --clobber
# What friends read in the app before they update.
awk '/^## /{n++} n==1 && /^- /' NEWS.md | tr -d '\r' > news.txt
printf '\nNot signed: Windows and macOS warn once on the first open.\n' >> news.txt
gh release edit latest --title "Lamma $VERSION" --notes-file news.txt
rm news.txt
# The files these replace: the same ending under another version (or, before 0.2.0, none).
for file in "$@"; do
  name=$(basename "$file")
  ending=${name##*"-$VERSION-"}
  while IFS= read -r old; do
    if [ -n "$old" ] && [ "$old" != "$name" ] && [[ "$old" == Lamma-Faraway-*"$ending" ]]; then
      gh release delete-asset latest "$old" --yes
    fi
  done <<<"$have"
done
write_list
echo "Lamma $VERSION is on the Releases page: $*"
echo "::notice::Friends' apps offer Lamma $VERSION once it is sealed. When every file is there, on your Mac: bash scripts/seal-release.sh"
