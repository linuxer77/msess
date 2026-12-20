#!/usr/bin/env bash
# Install msess for the current user: the desktop app (shows up in your app
# launcher), the `msess` CLI, an icon, and a desktop entry. No root needed.
#
#   scripts/install-linux.sh              build (release) and install
#   scripts/install-linux.sh --no-build   install what's already built
#   scripts/install-linux.sh --uninstall  remove everything this installed
#
# The release tarball ships this script as install.sh next to the binaries;
# there it installs those binaries and never builds.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ -x "$HERE/msess-app" ]]; then
  PACKAGED=1   # extracted release tarball
  ROOT="$HERE"
else
  PACKAGED=0   # source checkout
  ROOT="$(cd "$HERE/.." && pwd)"
fi
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICONS_DIR="$DATA_DIR/icons/hicolor"
DESKTOP="$APPS_DIR/msess.desktop"

refresh_caches() {
  command -v update-desktop-database >/dev/null && update-desktop-database -q "$APPS_DIR" || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$ICONS_DIR" 2>/dev/null || true
}

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$BIN_DIR/msess-app" "$BIN_DIR/msess" "$DESKTOP"
  rm -f "$ICONS_DIR"/{32x32,128x128,256x256}/apps/msess.png
  refresh_caches
  echo "msess uninstalled. (Settings and title cache are kept in ~/.config/dev.msess.app and ~/.cache/msess.)"
  exit 0
fi

if [[ $PACKAGED == 0 && "${1:-}" != "--no-build" ]]; then
  echo "building the desktop app (release)…"
  (cd "$ROOT/app" && npm install --no-fund --no-audit && npx tauri build --no-bundle)
  echo "building the CLI (release)…"
  (cd "$ROOT" && cargo build --release -p msess-cli)
fi

if [[ $PACKAGED == 1 ]]; then
  APP_BIN="$ROOT/msess-app"; CLI_BIN="$ROOT/msess"; ICONS="$ROOT/icons"
else
  APP_BIN="$ROOT/target/release/msess-app"; CLI_BIN="$ROOT/target/release/msess"; ICONS="$ROOT/app/src-tauri/icons"
fi
[[ -x "$APP_BIN" ]] || { echo "missing $APP_BIN — run without --no-build" >&2; exit 1; }

install -Dm755 "$APP_BIN" "$BIN_DIR/msess-app"
[[ -x "$CLI_BIN" ]] && install -Dm755 "$CLI_BIN" "$BIN_DIR/msess"

install -Dm644 "$ICONS/32x32.png" "$ICONS_DIR/32x32/apps/msess.png"
install -Dm644 "$ICONS/128x128.png" "$ICONS_DIR/128x128/apps/msess.png"
install -Dm644 "$ICONS/128x128@2x.png" "$ICONS_DIR/256x256/apps/msess.png"

mkdir -p "$APPS_DIR"
cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=msess
GenericName=AI Session Manager
Comment=Browse and move AI agent sessions between Claude Code, Codex, OpenCode and Antigravity
Exec=$BIN_DIR/msess-app
Icon=msess
Terminal=false
Categories=Development;Utility;
Keywords=claude;codex;opencode;antigravity;ai;agent;session;
StartupWMClass=msess-app
EOF

refresh_caches
echo "installed:"
echo "  app      $BIN_DIR/msess-app  (search \"msess\" in your launcher)"
[[ -x "$CLI_BIN" ]] && echo "  cli      $BIN_DIR/msess"
echo "  entry    $DESKTOP"
