#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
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

if [[ -x "${SCRIPT_DIR}/devtools" ]]; then
  BIN_SRC="${SCRIPT_DIR}/devtools"
elif [[ -x "${SCRIPT_DIR}/../../target/release/devtools" ]]; then
  BIN_SRC="${SCRIPT_DIR}/../../target/release/devtools"
else
  echo "Error: devtools binary not found. Build with 'cargo build --release' first or run from extracted release archive." >&2
  exit 1
fi

if [[ "$SYSTEM_INSTALL" -eq 1 ]]; then
  PREFIX="/usr/local"
  BIN_DIR="${PREFIX}/bin"
  APP_DIR="${PREFIX}/share/applications"
  ICON_DIR="${PREFIX}/share/icons/hicolor"
else
  PREFIX="${HOME}/.local"
  BIN_DIR="${PREFIX}/bin"
  APP_DIR="${PREFIX}/share/applications"
  ICON_DIR="${PREFIX}/share/icons/hicolor"
fi

install -Dm755 "$BIN_SRC" "${BIN_DIR}/devtools"
install -Dm644 "${SCRIPT_DIR}/devtools.desktop" "${APP_DIR}/devtools.desktop"
install -Dm644 "${SCRIPT_DIR}/devtools.svg" "${ICON_DIR}/scalable/apps/devtools.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "Installed Devtools to ${BIN_DIR}/devtools"
if [[ "$SYSTEM_INSTALL" -eq 0 ]] && [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Note: add ${BIN_DIR} to your PATH to run 'devtools' from the terminal."
fi
