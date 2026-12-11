#!/usr/bin/env bash
# Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
cd "$ROOT_DIR"

echo "=== 1. Running all Rust unit & integration tests ==="
cargo test --workspace --exclude mexdex-android

echo "=== 2. Building Linux release binary & installers ==="
cargo build --release -p mexdex-desktop
bash "$ROOT_DIR/packaging/linux/build-installers.sh"

echo "=== 3. Cross-compiling Windows binary & single NSIS installer ==="
cargo build --release -p mexdex-desktop --target x86_64-pc-windows-gnu
mkdir -p "$ROOT_DIR/dist"
makensis "$ROOT_DIR/packaging/windows/mexdex-setup.nsi"

echo "=== 4. Building signed Android APK ==="
bash "$ROOT_DIR/packaging/android/build-apk.sh"

echo "=== Build Artifacts in dist/ ==="
ls -lh "$ROOT_DIR/dist"
