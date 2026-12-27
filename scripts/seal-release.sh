#!/bin/bash
# Seals the release that is on GitHub now. Friends' apps offer a new version only once it carries
# your seal, made with a key that is on this Mac and on no server.
#
#   bash scripts/seal-release.sh
#
# Run it when GitHub has built the Mac and Windows files and the APK is published
# (android/README.md, "Updates"). It fetches the release's files, shows you the list, asks, seals,
# puts the seal beside the files and waits until the website passes it on. Sealing again is fine,
# for example after a file came late.
#
# The key is ~/lamma-keys/lamma-release-main.key. To seal with another one, such as the spare:
#   LAMMA_SEAL_KEY=/path/to/lamma-release-spare.key bash scripts/seal-release.sh
set -euo pipefail
cd "$(dirname "$0")/.."
KEY=${LAMMA_SEAL_KEY:-$HOME/lamma-keys/lamma-release-main.key}
SITE=${LAMMA_SITE:-https://lamma-faraway.vercel.app}
[ -f "$KEY" ] || { echo "The release key is not at $KEY (how it is made, once: the top of core/examples/seal.rs)"; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build --release -q -p lamma_core --example seal
seal() { target/release/examples/seal "$@"; }

echo "Fetching the release's files from GitHub..."
gh release download latest --dir "$work/files" --pattern 'Lamma-Faraway-*'
gh release view latest --json body --jq .body > "$work/notes.txt"
# The APK is built on this Mac, so it can be compared: the one on GitHub should be that very file.
for apk in "$work"/files/*.apk; do
  mine=android/dist/$(basename "$apk")
  if [ -f "$apk" ] && [ -f "$mine" ]; then
    if cmp -s "$apk" "$mine"; then echo "The APK on GitHub is the one built on this Mac."; else echo "CAREFUL: the APK on GitHub is not the file in android/dist. Answer n below unless you know why."; fi
  fi
done

seal make "$KEY" "$work" --notes "$work/notes.txt" "$work"/files/*
gh release upload latest "$work/release.seal.json" --clobber
echo
echo "The seal is on GitHub. Waiting for the website to pass it on, which can take ten minutes..."
for try in $(seq 40); do
  code=0
  words=$(seal check-site "$SITE" "$work/release.seal.json" 2>&1) || code=$?
  if [ $code = 0 ]; then echo "$words"; echo "Done. Friends' apps will offer this version."; exit 0; fi
  # 2: the website still shows the seal before this one, or none. Anything else is worth stopping for.
  if [ $code != 2 ]; then echo "$words"; exit 1; fi
  sleep 30
done
echo "The website has not passed the new seal on after 20 minutes. Nothing is lost; look again later with"
echo "  target/release/examples/seal check-site $SITE"
exit 1
