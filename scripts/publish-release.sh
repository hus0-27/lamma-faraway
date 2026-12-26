#!/bin/bash
# Puts this version's files on the Releases page (tag "latest"), where the website and the app's
# own "Update" button look. Run by .github/workflows/build.yml, once for Windows, once for the Mac.
#
#   scripts/publish-release.sh FILE...
#
# Only a new version is published: raise `version` in Cargo.toml and write its lines in NEWS.md.
# With the version unchanged nothing happens, so every push doesn't tell friends to update.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

# The website's second way to read the release (site/lib/release.ts).
write_list() {
  gh api "repos/{owner}/{repo}/releases/tags/latest" --jq '{body, published_at, assets: [.assets[] | select(.name != "release.json") | {name, size, digest, updated_at, url, browser_download_url}]}' > release.json
  gh release upload latest release.json --clobber
  rm release.json
}

gh release view latest >/dev/null 2>&1 || gh release create latest --prerelease --title "Lamma $VERSION" --notes "" || true
have=$(gh release view latest --json assets --jq '.assets[].name')
new=no
for file in "$@"; do
  name=$(basename "$file")
  case "$name" in *"-$VERSION-"*) ;; *) echo "$name should have the version $VERSION in its name"; exit 1 ;; esac
  grep -qxF "$name" <<<"$have" || new=yes
done
if [ $new = no ]; then
  echo "::notice::Lamma $VERSION is already out, so nothing was published. To send this to friends, raise the version in Cargo.toml and add its lines to NEWS.md."
  write_list
  exit 0
fi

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
echo "Lamma $VERSION is out: $*"
