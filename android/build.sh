#!/bin/bash
# Builds the Android app: ./build.sh [check]
# "check" adds a page under "You" that tries typing, the film player and rooms on a phone.
# Needs the Android SDK and NDK, rustup with the aarch64-linux-android target, Gradle, and the
# unpacked libmpv package (dev.jdtech.mpv:libmpv 1.1.0). Every place can be set from outside.
set -euo pipefail
cd "$(dirname "$0")"
TOOLS=${LAMMA_ANDROID_TOOLS:-$HOME/Library/Caches/lamma-android-tools}
export JAVA_HOME=${JAVA_HOME:-/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home}
export ANDROID_HOME=${ANDROID_HOME:-/opt/homebrew/share/android-commandlinetools}
MPV=${MPV_ANDROID:-$TOOLS/mpv/aar/jni/arm64-v8a}
GRADLE=${GRADLE:-$TOOLS/gradle/gradle-9.9.4/bin/gradle}
BIN=$(echo "$ANDROID_HOME"/ndk/30.0.16248370/toolchains/llvm/prebuilt/*/bin)
[ -f "$MPV/libmpv.so" ] || { echo "libmpv.so is not in $MPV"; exit 1; }

export PATH=/opt/homebrew/opt/rustup/bin:$PATH
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$BIN/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$BIN/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$BIN/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-L native=$MPV"
(cd rust && cargo +1.100.1 build --release --target aarch64-linux-android ${1:+--features "$1"})

LIBS=app/src/main/jniLibs/arm64-v8a
mkdir -p $LIBS
cp rust/target/aarch64-linux-android/release/liblamma.so $LIBS/
for lib in "$MPV"/*.so; do [ "$(basename "$lib")" = libplayer.so ] || cp "$lib" $LIBS/; done
"$GRADLE" --console=plain -q assembleDebug
ls -l app/build/outputs/apk/debug/app-debug.apk
