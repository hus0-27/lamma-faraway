#!/bin/bash
# Builds the Android app:
#
#   ./build.sh                  to try on a phone, as "Lamma test" beside the real one, with its
#                               own data: app/build/outputs/apk/debug/app-debug.apk
#   ./build.sh release          for friends, signed: dist/Lamma-Faraway-<version>-Android.apk
#   ./build.sh [release] check  the same with a page under "You" that tries typing and films, and
#                               with new versions asked for at scripts/pretend-site.py. Never for friends.
#
# Needs the Android SDK and NDK, rustup with the aarch64-linux-android target, Gradle, and the
# unpacked libmpv package (dev.jdtech.mpv:libmpv 1.1.0). Every place can be set from outside.
# The package's libraries are checked against player-libs.sha256 first (check-player.sh).
# A release also needs the signing key and its password in the Mac's keychain (README, "The key").
set -euo pipefail
cd "$(dirname "$0")"
RELEASE= CHECK=
for word in "$@"; do
  case $word in release) RELEASE=yes ;; check) CHECK=yes ;; *) echo "./build.sh [release] [check]"; exit 1 ;; esac
done
# A build that accepts a test seal on its updates (README, "Updates") is never one for friends.
[ -z "${LAMMA_SEAL_TEST_KEY:-}" ] || [ -n "$CHECK" ] || { echo "LAMMA_SEAL_TEST_KEY is set: that is only for a check build (./build.sh release check)"; exit 1; }
TOOLS=${LAMMA_ANDROID_TOOLS:-$HOME/Library/Caches/lamma-android-tools}
export JAVA_HOME=${JAVA_HOME:-/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home}
export ANDROID_HOME=${ANDROID_HOME:-/opt/homebrew/share/android-commandlinetools}
MPV=${MPV_ANDROID:-$TOOLS/mpv/aar/jni/arm64-v8a}
GRADLE=${GRADLE:-$TOOLS/gradle/gradle-9.9.4/bin/gradle}
KEY=${LAMMA_KEY:-$HOME/lamma-keys/lamma-android.p12}
BIN=$(echo "$ANDROID_HOME"/ndk/30.0.16248370/toolchains/llvm/prebuilt/*/bin)
[ -f "$MPV/libmpv.so" ] || { echo "libmpv.so is not in $MPV"; exit 1; }
# The player's libraries are the published ones, byte for byte, or nothing is built.
bash ./check-player.sh "$MPV"
if [ -n "$RELEASE" ]; then
  [ -f "$KEY" ] || { echo "The signing key is not at $KEY (README, \"The key\")"; exit 1; }
  security find-generic-password -s lamma-android-key >/dev/null 2>&1 || { echo "The key's password is not in the keychain (README, \"The key\")"; exit 1; }
fi

export PATH=/opt/homebrew/opt/rustup/bin:$PATH
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$BIN/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$BIN/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$BIN/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-L native=$MPV"
(cd rust && cargo +1.100.1 build --release --target aarch64-linux-android ${CHECK:+--features check})

LIBS=app/src/main/jniLibs/arm64-v8a
mkdir -p $LIBS
cp rust/target/aarch64-linux-android/release/liblamma.so $LIBS/
for lib in "$MPV"/*.so; do [ "$(basename "$lib")" = libplayer.so ] || cp "$lib" $LIBS/; done
if [ -z "$RELEASE" ]; then
  "$GRADLE" --console=plain -q assembleDebug
  ls -l app/build/outputs/apk/debug/app-debug.apk
  exit
fi

"$GRADLE" --console=plain -q assembleRelease
VERSION=$(grep -m1 '^version' ../Cargo.toml | cut -d'"' -f2)
APK=dist/Lamma-Faraway-$VERSION-Android${CHECK:+-check}.apk
SIGNER=$ANDROID_HOME/build-tools/37.0.0/apksigner
mkdir -p dist
rm -f "$APK"
# The password goes from the keychain straight to the signer: never on the screen, in a file or in
# the list of running programs.
security find-generic-password -s lamma-android-key -w | "$SIGNER" sign --ks "$KEY" --ks-pass stdin --v4-signing-enabled false --out "$APK" app/build/outputs/apk/release/app-release-unsigned.apk
# The key's public fingerprint; the website's assetlinks.json has to name the same one.
"$SIGNER" verify --print-certs "$APK" | grep "SHA-256"
ls -l "$APK"
