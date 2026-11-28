#!/bin/zsh
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "$0")/.." && pwd)"
SRC="$ROOT/source/untrunc-rsv"
OUT="$ROOT/bin/untrunc-rsv"

export PATH="/opt/homebrew/opt/pkgconf/bin:$PATH"

# Target the same macOS floor as the bundled Homebrew FFmpeg dylibs instead of
# inheriting the build machine's version.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-26.0}"

FFMPEG_CFLAGS="$(pkg-config --cflags libavformat libavcodec libavutil)"
FFMPEG_LIBS="$(pkg-config --libs libavformat libavcodec libavutil)"

: "${CPPFLAGS:=$FFMPEG_CFLAGS}"
: "${LDFLAGS:=$FFMPEG_LIBS}"

cd "$SRC"
make clean
make -j2 CPPFLAGS="$CPPFLAGS" LDFLAGS="$LDFLAGS"
cp untrunc "$OUT"
chmod 700 "$OUT"

echo "Updated $OUT"
