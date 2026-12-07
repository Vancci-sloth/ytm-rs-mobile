#!/usr/bin/env sh
# Builds the Rust core for Android and puts it in the Expo module
# (mobile/app/modules/ytm-core/android): the library in src/main/jniLibs, the Kotlin
# bindings UniFFI writes from it in src/main/java/uniffi.
#
#   sh mobile/rust/build.sh            # debug, for the emulator and phones (x86_64, arm64)
#   sh mobile/rust/build.sh --release  # release
#   TARGETS="x86_64" sh mobile/rust/build.sh   # just the emulator
#
# Needs the Android NDK (ANDROID_NDK_HOME, or the newest in the SDK), the Rust targets
# (`rustup target add aarch64-linux-android x86_64-linux-android`) and cargo-ndk
# (`cargo install cargo-ndk`).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
module="$here/../app/modules/ytm-core/android/src/main"
profile=debug
flags=""
if [ "${1:-}" = "--release" ]; then profile=release; flags="--release"; fi

if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    sdk="${ANDROID_HOME:-${LOCALAPPDATA:-$HOME}/Android/Sdk}"
    ANDROID_NDK_HOME=$(ls -d "$sdk"/ndk/* | sort -V | tail -n 1)
    export ANDROID_NDK_HOME
fi

abis=""
for t in ${TARGETS:-x86_64 arm64-v8a}; do abis="$abis -t $t"; done

cd "$here"
# API 26: AAudio, which the audio engine plays through (cpal).
# libc++_shared: OpenH264 (music videos) is C++.
# shellcheck disable=SC2086
cargo ndk $abis --platform 26 --link-libcxx-shared -o "$module/jniLibs" build --lib $flags

# Any of the built libraries carries the interface; the first one will do.
lib=$(find "$module/jniLibs" -name libytm_mobile.so | head -n 1)
cargo run --release -q --manifest-path bindgen/Cargo.toml -- \
    generate --library "$lib" --language kotlin --out-dir "$module/java" --no-format
echo "core ($profile) is in $module"
