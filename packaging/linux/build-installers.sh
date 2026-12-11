#!/usr/bin/env bash
# Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
BIN_PATH="$ROOT_DIR/target/release/mexdex"
ICON_PATH="$ROOT_DIR/packaging/linux/mexdex.svg"
VERSION="1.2.0"

mkdir -p "$DIST_DIR"

if [[ ! -x "$BIN_PATH" ]]; then
  echo "Error: Linux release binary missing at $BIN_PATH" >&2
  exit 1
fi

# 1. Self-extracting single-file .sh installer
STAGE_SH="$(mktemp -d)"
trap 'rm -rf "$STAGE_SH"' EXIT
cp "$BIN_PATH" "$STAGE_SH/mexdex"
cp "$ICON_PATH" "$STAGE_SH/mexdex.svg"
cp "$ROOT_DIR/LICENSE" "$STAGE_SH/LICENSE"

TAR_PAYLOAD="$STAGE_SH/payload.tar.gz"
tar -C "$STAGE_SH" -czf "$TAR_PAYLOAD" mexdex mexdex.svg LICENSE

OUT_SH="$DIST_DIR/MexDex-Linux-x86_64-Installer.sh"
cat > "$OUT_SH" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$HOME/.local/bin/mexdex" /usr/local/bin/mexdex 2>/dev/null || true
  rm -f "$HOME/.local/share/applications/mexdex.desktop" /usr/share/applications/mexdex.desktop 2>/dev/null || true
  rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/mexdex.svg" 2>/dev/null || true
  echo "MexDex uninstalled."
  exit 0
fi

if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
  BIN_DIR="/usr/local/bin"
  APP_DIR="/usr/share/applications"
  ICON_DIR="/usr/share/icons/hicolor/scalable/apps"
else
  BIN_DIR="$HOME/.local/bin"
  APP_DIR="$HOME/.local/share/applications"
  ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
TMP_EXTRACT="$(mktemp -d)"
trap 'rm -rf "$TMP_EXTRACT"' EXIT

ARCHIVE_LINE=$(awk '/^__ARCHIVE_BELOW__$/{print NR + 1; exit 0;}' "$0")
tail -n +"$ARCHIVE_LINE" "$0" | tar -xz -C "$TMP_EXTRACT"

install -m 0755 "$TMP_EXTRACT/mexdex" "$BIN_DIR/mexdex"
install -m 0644 "$TMP_EXTRACT/mexdex.svg" "$ICON_DIR/mexdex.svg"

cat > "$APP_DIR/mexdex.desktop" << DESKTOP
[Desktop Entry]
Name=MexDex
Comment=Hardware button gesture deck for XIAO RP2040 & Arduino
Exec=$BIN_DIR/mexdex
Icon=mexdex
Terminal=false
Type=Application
Categories=Utility;HardwareSettings;
DESKTOP

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true

echo "Installed MexDex to $BIN_DIR/mexdex"
echo "Desktop shortcut created at $APP_DIR/mexdex.desktop"
if [[ ! -w /dev/uinput ]]; then
  echo "Note: For global Wayland/X11 key shortcuts without root, ensure /dev/uinput is writable or ydotool is running."
fi
exit 0
__ARCHIVE_BELOW__
EOF
cat "$TAR_PAYLOAD" >> "$OUT_SH"
chmod +x "$OUT_SH"
echo "Built single .sh installer: $OUT_SH"

# 2. Single .deb package (if dpkg-deb available)
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_ROOT="$STAGE_SH/deb"
  mkdir -p "$DEB_ROOT/DEBIAN" "$DEB_ROOT/usr/bin" "$DEB_ROOT/usr/share/applications" "$DEB_ROOT/usr/share/icons/hicolor/scalable/apps"
  install -m 0755 "$BIN_PATH" "$DEB_ROOT/usr/bin/mexdex"
  install -m 0644 "$ICON_PATH" "$DEB_ROOT/usr/share/icons/hicolor/scalable/apps/mexdex.svg"
  cat > "$DEB_ROOT/usr/share/applications/mexdex.desktop" << DESKTOP
[Desktop Entry]
Name=MexDex
Comment=Hardware button gesture deck
Exec=/usr/bin/mexdex
Icon=mexdex
Terminal=false
Type=Application
Categories=Utility;
DESKTOP
  cat > "$DEB_ROOT/DEBIAN/control" << CTRL
Package: mexdex
Version: $VERSION
Architecture: amd64
Maintainer: Vikalp Sharma <m4xcyan@gmail.com>
Description: MexDex Gesture Deck controller for XIAO RP2040 and Arduino
Section: utils
Priority: optional
CTRL
  dpkg-deb --build --root-owner-group "$DEB_ROOT" "$DIST_DIR/mexdex_${VERSION}_amd64.deb"
  echo "Built .deb package: $DIST_DIR/mexdex_${VERSION}_amd64.deb"
fi

# 3. Single .rpm package (if rpmbuild available)
if command -v rpmbuild >/dev/null 2>&1; then
  RPM_TOP="$STAGE_SH/rpmbuild"
  mkdir -p "$RPM_TOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,BUILDROOT}
  cp "$BIN_PATH" "$RPM_TOP/SOURCES/mexdex"
  cp "$ICON_PATH" "$RPM_TOP/SOURCES/mexdex.svg"
  cat > "$RPM_TOP/SPECS/mexdex.spec" << SPEC
%global debug_package %{nil}
Name:           mexdex
Version:        $VERSION
Release:        1
Summary:        MexDex Gesture Deck controller for XIAO RP2040 & Arduino
License:        Proprietary
BuildArch:      x86_64

%description
Single-button multi-gesture serial deck controller in Rust.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications %{buildroot}/usr/share/icons/hicolor/scalable/apps
install -m 0755 %{_sourcedir}/mexdex %{buildroot}/usr/bin/mexdex
install -m 0644 %{_sourcedir}/mexdex.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/mexdex.svg
cat > %{buildroot}/usr/share/applications/mexdex.desktop << 'EOF'
[Desktop Entry]
Name=MexDex
Comment=Hardware button gesture deck
Exec=/usr/bin/mexdex
Icon=mexdex
Terminal=false
Type=Application
Categories=Utility;
EOF

%files
/usr/bin/mexdex
/usr/share/applications/mexdex.desktop
/usr/share/icons/hicolor/scalable/apps/mexdex.svg
SPEC
  rpmbuild --define "_topdir $RPM_TOP" -bb "$RPM_TOP/SPECS/mexdex.spec"
  cp "$RPM_TOP"/RPMS/x86_64/mexdex-*.rpm "$DIST_DIR/"
  echo "Built .rpm package in $DIST_DIR/"
fi
