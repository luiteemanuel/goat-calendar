#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ARCH_DIR="$ROOT/packaging/arch"
BIN="$ROOT/release/calendar-goat"

if [[ ! -x "$BIN" ]]; then
  echo "Binário não encontrado em release/calendar-goat"
  echo "Gere antes com: npm run tauri build"
  exit 1
fi

cp -f "$BIN" "$ARCH_DIR/calendar-goat.bin"
cp -f "$ROOT/src/assets/goat-icon.png" "$ARCH_DIR/calendar-goat.png"

# /tmp do sistema pode estar cheio — usa o home
export BUILDDIR="${BUILDDIR:-$HOME/.cache/calendar-goat-makepkg}"
export PKGDEST="${PKGDEST:-$ROOT/release}"
export SRCDEST="${SRCDEST:-$BUILDDIR/src}"
mkdir -p "$BUILDDIR" "$PKGDEST" "$SRCDEST"

cd "$ARCH_DIR"
echo "→ makepkg -si"
makepkg -si --noconfirm --cleanbuild

echo
echo "Instalado. Abra pelo menu ou rode: calendar-goat"
