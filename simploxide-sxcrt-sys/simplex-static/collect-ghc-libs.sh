#!/usr/bin/env bash
# collect-ghc-libs.sh <dest-dir>
#
# Copies the GHC shared libraries that a shared-ghc build needs at run time into <dest-dir>.
#
# The build is taken from out/shared-ghc next to this script, or from SIMPLEX_STATIC_DIR.
# The GHC libraries are found via `ghc --print-libdir`. Set GHC_LIBS to override.
set -euo pipefail

fail() {
    echo "error: $*" >&2
    exit 1
}

[[ $# -eq 1 ]] || fail "usage: $0 <dest-dir>"
dest="$1"

linkage="${SIMPLEX_STATIC_DIR:-$(dirname "$0")/out/shared-ghc}/linkage"
[[ -f "$linkage" && "$(head -n 1 "$linkage")" == shared-ghc ]] ||
    fail "$linkage does not describe a shared-ghc build, run 'make shared-ghc' first"

if [[ -n "${GHC_LIBS:-}" ]]; then
    ghc_lib_dir="$GHC_LIBS"
else
    libdir="$("${GHC:-ghc}" --print-libdir)"
    ghc_lib_dir="$(find "$libdir" -maxdepth 1 -type d -name '*-ghc-*' | head -1)"
fi
[[ -d "$ghc_lib_dir" ]] || fail "GHC library dir not found: '$ghc_lib_dir'"

case "$(uname -s)" in
    Darwin) ext="dylib" ;;
    *) ext="so" ;;
esac

mkdir -p "$dest"
tail -n +2 "$linkage" | while read -r lib; do
    cp -v "$ghc_lib_dir/lib$lib.$ext" "$dest/"
done
