#!/usr/bin/env bash
# Copy ffmpeg + sox and every non-system dylib they need into <dir> (= MP3Glitch.app/Contents/MacOS),
# rewriting install names to @loader_path so they run on a clean Mac without Homebrew.
# Usage: bundle_libs.sh <dir> <ffmpeg> <sox>
set -Eeuo pipefail
trap 'echo "bundle_libs.sh failed at line $LINENO: $BASH_COMMAND" >&2' ERR

DEST="${1:?dest dir}"; shift
mkdir -p "$DEST"

# install_name_tool without the (expected) "invalidates the code signature" noise, but with real errors shown
int() { local out; out="$(install_name_tool "$@" 2>&1)" || { echo "install_name_tool $*: $out" >&2; return 1; }; }

is_system() { case "$1" in /usr/lib/*|/System/*) return 0 ;; *) return 1 ;; esac; }

# non-system dependencies of a Mach-O file, as written in its load commands
deps() { otool -L "$1" | tail -n +2 | awk '{print $1}' | while read -r d; do is_system "$d" || echo "$d"; done; }

# resolve @rpath/@loader_path/@executable_path references relative to the file that uses them
resolve() {
  local ref="$1" from="$2" base
  case "$ref" in
    /*) echo "$ref" ;;
    @loader_path/*|@executable_path/*) echo "$(dirname "$from")/${ref#*/}" ;;
    @rpath/*)
      base="${ref#@rpath/}"
      for r in $(otool -l "$from" | awk '/LC_RPATH/{f=1} f&&/path /{print $2; f=0}'); do
        r="${r/@loader_path/$(dirname "$from")}"; r="${r/@executable_path/$(dirname "$from")}"
        [ -f "$r/$base" ] && { echo "$r/$base"; return; }
      done
      for r in /opt/homebrew/lib /usr/local/lib; do [ -f "$r/$base" ] && { echo "$r/$base"; return; }; done
      echo "$ref" ;;
    *) echo "$ref" ;;
  esac
}

declare -a QUEUE=()
for t in "$@"; do
  cp -f "$t" "$DEST/$(basename "$t")"; chmod 755 "$DEST/$(basename "$t")"
  QUEUE+=("$t")
done

seen=" "
while [ ${#QUEUE[@]} -gt 0 ]; do
  src="${QUEUE[0]}"; QUEUE=("${QUEUE[@]:1}")
  name="$(basename "$src")"; dst="$DEST/$name"
  for ref in $(deps "$dst"); do
    real="$(resolve "$ref" "$src")"
    [ -f "$real" ] || { echo "cannot resolve $ref (from $src)" >&2; exit 1; }
    real="$(cd "$(dirname "$real")" && pwd -P)/$(basename "$real")"
    lib="$(basename "$real")"
    if [[ "$seen" != *" $lib "* ]]; then
      seen="$seen$lib "
      cp -f "$real" "$DEST/$lib"; chmod 755 "$DEST/$lib"
      int -id "@loader_path/$lib" "$DEST/$lib"
      QUEUE+=("$real")
    fi
    int -change "$ref" "@loader_path/$lib" "$dst"
  done
done

# install_name_tool invalidates signatures (mandatory on arm64): re-sign ad hoc
for f in "$DEST"/*; do
  [ "$(basename "$f")" = mp3glitch-gui ] && continue  # the app's own binary is signed with the whole bundle
  file "$f" | grep -q Mach-O || continue
  codesign --force --sign - "$f" 2>/dev/null || { echo "codesign failed for $f" >&2; exit 1; }
done

# sanity: nothing may still point outside the bundle
bad=0
for f in "$DEST"/*; do
  if file "$f" | grep -q Mach-O && [ "$(basename "$f")" != "mp3glitch-gui" ]; then
    if otool -L "$f" | tail -n +2 | awk '{print $1}' | grep -Ev '^(/usr/lib/|/System/|@loader_path/)' | grep .; then
      echo "unbundled reference in $f" >&2; bad=1
    fi
  fi
done
exit $bad
