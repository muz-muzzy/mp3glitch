#!/usr/bin/env bash
# Build a minimal, dependency-free sox (raw I/O + built-in effects only: that is all MP3Glitch uses).
# Usage: packaging/build_sox.sh <output-dir>      (Linux, macOS, or MSYS2 mingw64 on Windows)
set -euo pipefail

VER=14.4.2
OUT="$(mkdir -p "${1:?output dir}" && cd "$1" && pwd)"
WORK="$(mktemp -d)"
cd "$WORK"

curl -fsSL --retry 5 -o sox.tar.gz "https://downloads.sourceforge.net/project/sox/sox/$VER/sox-$VER.tar.gz" \
  || curl -fsSL --retry 5 -o sox.tar.gz "https://sourceforge.net/projects/sox/files/sox/$VER/sox-$VER.tar.gz/download"
tar xzf sox.tar.gz
cd "sox-$VER"

# sox 14.4.2 predates modern toolchains: refresh config.guess/sub (arm64 macOS, mingw) and relax new-compiler errors
for f in config.guess config.sub; do
  curl -fsSL --retry 5 -o "$f" "https://git.savannah.gnu.org/cgit/config.git/plain/$f" || true
  chmod +x "$f" || true
done

CFLAGS="-O2 -Wno-implicit-function-declaration -Wno-int-conversion -Wno-incompatible-pointer-types"
LDFLAGS=""
case "$(uname -s)" in
  Darwin) CFLAGS="$CFLAGS -mmacosx-version-min=11.0" ;;
  MINGW*|MSYS*) LDFLAGS="-static" ;;
  Linux) LDFLAGS="-static" ;;
esac

CFLAGS="$CFLAGS" LDFLAGS="$LDFLAGS" ./configure \
  --disable-shared --enable-static --disable-openmp --disable-symlinks \
  --without-png --without-flac --without-mad --without-lame --without-twolame --without-oggvorbis \
  --without-opus --without-sndfile --without-gsm --without-ladspa --without-id3tag --without-magic \
  --without-amrnb --without-amrwb --without-wavpack --without-sndio --without-alsa --without-ao \
  --without-pulseaudio --without-coreaudio --without-oss --without-ffmpeg --without-libltdl >/dev/null

make -j"$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)" -s
# the `sox` binary is a libtool wrapper in some setups: take the real one
if [ -f src/.libs/sox ] && file src/.libs/sox | grep -qiE 'executable|PE32'; then BIN=src/.libs/sox; else BIN=src/sox; fi
[ -f "$BIN.exe" ] && BIN="$BIN.exe"
EXT=""; [ -f src/sox.exe ] && EXT=".exe"
cp "$BIN" "$OUT/sox$EXT"
strip "$OUT/sox$EXT" 2>/dev/null || true
echo "built: $OUT/sox$EXT"
