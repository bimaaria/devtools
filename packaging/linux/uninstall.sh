#!/usr/bin/env bash
set -euo pipefail

SYSTEM_INSTALL=0

for arg in "$@"; do
  case "$arg" in
    --system)
      SYSTEM_INSTALL=1
      ;;
    *)
      echo "Usage: $0 [--system]" >&2
      exit 1
      ;;
  esac
done

if [[ "$SYSTEM_INSTALL" -eq 1 ]]; then
  PREFIX="/usr/local"
else
  PREFIX="${HOME}/.local"
fi

BIN_DIR="${PREFIX}/bin"
APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor"

rm -f \
  "${BIN_DIR}/devtools" \
  "${APP_DIR}/devtools.desktop" \
  "${ICON_DIR}/scalable/apps/devtools.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "Uninstalled Devtools from ${PREFIX}"
