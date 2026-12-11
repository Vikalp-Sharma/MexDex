#!/usr/bin/env bash
# Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
BIN_PATH="$ROOT_DIR/target/release/mexdex"
ICON_PATH="$ROOT_DIR/packaging/linux/mexdex.svg"
DESKTOP_TEMPLATE="$ROOT_DIR/packaging/linux/MexDex.desktop"
VERSION="1.2.0"

mkdir -p "$DIST_DIR"

if [[ ! -x "$BIN_PATH" ]]; then
  echo "Error: Linux release binary missing at $BIN_PATH" >&2
  exit 1
fi

command -v desktop-file-validate >/dev/null 2>&1 && desktop-file-validate "$DESKTOP_TEMPLATE"

# 1. Self-extracting single-file .sh installer
STAGE_SH="$(mktemp -d)"
trap 'rm -rf "$STAGE_SH"' EXIT
cp "$BIN_PATH" "$STAGE_SH/mexdex"
cp "$ICON_PATH" "$STAGE_SH/mexdex.svg"
cp "$DESKTOP_TEMPLATE" "$STAGE_SH/MexDex.desktop"
cp "$ROOT_DIR/LICENSE" "$STAGE_SH/LICENSE"

TAR_PAYLOAD="$STAGE_SH/payload.tar.gz"
tar -C "$STAGE_SH" -czf "$TAR_PAYLOAD" mexdex mexdex.svg MexDex.desktop LICENSE

OUT_SH="$DIST_DIR/MexDex-Linux-x86_64-Installer.sh"
cat > "$OUT_SH" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail

resolve_desktop_dir() {
  if command -v xdg-user-dir >/dev/null 2>&1; then
    xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop"
  else
    echo "$HOME/Desktop"
  fi
}

if [[ "${1:-}" == "--uninstall" ]]; then
  DESKTOP_DIR="$(resolve_desktop_dir)"
  rm -f "$HOME/.local/bin/mexdex" /usr/local/bin/mexdex 2>/dev/null || true
  rm -f "$HOME/.local/share/applications/mexdex.desktop" /usr/share/applications/mexdex.desktop 2>/dev/null || true
  rm -f "$DESKTOP_DIR/MexDex.desktop" "$HOME/Desktop/MexDex.desktop" 2>/dev/null || true
  rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/mexdex.svg" /usr/share/icons/hicolor/scalable/apps/mexdex.svg 2>/dev/null || true
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
  echo "MexDex uninstalled (including desktop & menu .desktop shortcuts)."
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

sed -e "s|^Exec=.*|Exec=$BIN_DIR/mexdex|" \
    -e "s|^Icon=.*|Icon=$ICON_DIR/mexdex.svg|" \
    "$TMP_EXTRACT/MexDex.desktop" > "$APP_DIR/mexdex.desktop"
chmod 0644 "$APP_DIR/mexdex.desktop"

DESKTOP_DIR="$(resolve_desktop_dir)"
if [[ "${EUID:-$(id -u)}" -ne 0 ]] && [[ -n "$DESKTOP_DIR" ]]; then
  mkdir -p "$DESKTOP_DIR"
  install -m 0755 "$APP_DIR/mexdex.desktop" "$DESKTOP_DIR/MexDex.desktop"
  command -v gio >/dev/null 2>&1 && gio set "$DESKTOP_DIR/MexDex.desktop" metadata::trusted true 2>/dev/null || true
  echo "Desktop launcher created at $DESKTOP_DIR/MexDex.desktop"
fi

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$(dirname "$(dirname "$ICON_DIR")")" >/dev/null 2>&1 || true

echo "Installed MexDex to $BIN_DIR/mexdex"
echo "Application menu shortcut created at $APP_DIR/mexdex.desktop"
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
  install -m 0644 "$DESKTOP_TEMPLATE" "$DEB_ROOT/usr/share/applications/mexdex.desktop"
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
  cp "$DESKTOP_TEMPLATE" "$RPM_TOP/SOURCES/mexdex.desktop"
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
install -m 0644 %{_sourcedir}/mexdex.desktop %{buildroot}/usr/share/applications/mexdex.desktop

%files
/usr/bin/mexdex
/usr/share/applications/mexdex.desktop
/usr/share/icons/hicolor/scalable/apps/mexdex.svg
SPEC
  rpmbuild --define "_topdir $RPM_TOP" -bb "$RPM_TOP/SPECS/mexdex.spec"
  cp "$RPM_TOP"/RPMS/x86_64/mexdex-*.rpm "$DIST_DIR/"
  echo "Built .rpm package in $DIST_DIR/"
fi
