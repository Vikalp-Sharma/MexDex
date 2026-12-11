#!/usr/bin/env bash
# Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
ANDROID_DIR="$ROOT_DIR/android"
SDK_DIR="${ANDROID_SDK_ROOT:-$HOME/.build-tools/android-sdk}"
NDK_DIR="${ANDROID_NDK_HOME:-$SDK_DIR/ndk/28.2.13676358}"
BUILD_TOOLS="$SDK_DIR/build-tools/34.0.0"
PLATFORM_JAR="$SDK_DIR/platforms/android-34/android.jar"
JDK_BIN="${JAVA_HOME:-$HOME/.build-tools/jdk-17}/bin"
KEYSTORE="${HOME}/.android/debug.keystore"
VERSION="1.2.0"

export PATH="$HOME/.cargo/bin:$JDK_BIN:$PATH"
export ANDROID_NDK_HOME="$NDK_DIR"

mkdir -p "$DIST_DIR"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
JNI_OUT="$STAGE/jniLibs"
mkdir -p "$JNI_OUT" "$STAGE/compiled_res" "$STAGE/classes" "$STAGE/gen" "$STAGE/dex"

echo "[1/5] Building Rust native libraries (arm64-v8a + armeabi-v7a)..."
cargo ndk --manifest-path "$ROOT_DIR/Cargo.toml" \
  -t arm64-v8a -t armeabi-v7a \
  --platform 24 \
  -o "$JNI_OUT" \
  build --release -p mexdex-android

echo "[2/5] Compiling Android resources with aapt2..."
"$BUILD_TOOLS/aapt2" compile --dir "$ANDROID_DIR/res" -o "$STAGE/res.zip"
"$BUILD_TOOLS/aapt2" link \
  -o "$STAGE/base.apk" \
  --manifest "$ANDROID_DIR/AndroidManifest.xml" \
  -I "$PLATFORM_JAR" \
  --java "$STAGE/gen" \
  "$STAGE/res.zip"

echo "[3/5] Compiling Java bridge classes..."
find "$ANDROID_DIR/src" "$STAGE/gen" -name "*.java" > "$STAGE/sources.txt"
"$JDK_BIN/javac" --release 11 -classpath "$PLATFORM_JAR" -d "$STAGE/classes" @"$STAGE/sources.txt"

echo "[4/5] Building classes.dex with d8..."
mapfile -t CLASS_FILES < <(find "$STAGE/classes" -name "*.class")
"$BUILD_TOOLS/d8" --min-api 24 --lib "$PLATFORM_JAR" --output "$STAGE/dex" "${CLASS_FILES[@]}"

echo "[5/5] Packaging, zipaligning, and signing APK..."
WORK_APK="$STAGE/work"
mkdir -p "$WORK_APK"
(cd "$WORK_APK" && "$JDK_BIN/jar" xf "$STAGE/base.apk")
cp "$STAGE/dex/classes.dex" "$WORK_APK/classes.dex"
mkdir -p "$WORK_APK/lib"
cp -r "$JNI_OUT/"* "$WORK_APK/lib/"

UNALIGNED="$STAGE/unaligned.apk"
ALIGNED="$STAGE/aligned.apk"
FINAL_APK="$DIST_DIR/MexDex-Android-v${VERSION}.apk"

python3 - "$WORK_APK" "$UNALIGNED" << 'PY'
import os, sys, zipfile
src, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, "w") as zf:
    for root, _, files in os.walk(src):
        for name in sorted(files):
            full = os.path.join(root, name)
            rel = os.path.relpath(full, src)
            # Store resources.arsc and .so uncompressed for Android NDK compatibility
            compress = zipfile.ZIP_STORED if (rel == "resources.arsc" or rel.endswith(".so")) else zipfile.ZIP_DEFLATED
            zf.write(full, rel, compress_type=compress)
PY

"$BUILD_TOOLS/zipalign" -f -p 4 "$UNALIGNED" "$ALIGNED"

if [[ ! -f "$KEYSTORE" ]]; then
  mkdir -p "$(dirname "$KEYSTORE")"
  "$JDK_BIN/keytool" -genkeypair -v -keystore "$KEYSTORE" -storepass android \
    -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Android Debug,O=Android,C=US"
fi

"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-pass pass:android \
  --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out "$FINAL_APK" \
  "$ALIGNED"

"$BUILD_TOOLS/apksigner" verify "$FINAL_APK"
echo "Built & verified signed APK: $FINAL_APK"
