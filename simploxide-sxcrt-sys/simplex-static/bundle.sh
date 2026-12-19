#!/usr/bin/env bash
# Packs what cabal has built into out/<mode>/:
#   libsimplex.a    simplex-chat with its dependencies, plus the GHC libraries in bundled-ghc
#   libsqlcipher.a  the SQLCipher embedded in libsimplex.a, for crates such as rusqlite
#   sqlite3.h
#   linkage         the mode, then the GHC libraries to link at run time. Written last
#
# Usage: bundle.sh bundled-ghc|shared-ghc    (run by the Makefile after `cabal build`)
set -euo pipefail

MODE="$1"
GHC="${GHC:-ghc}"
GHC_PKG="${GHC_PKG:-ghc-pkg}"
HERE="$(cd "$(dirname "$0")" && pwd)"
STORE_DIR="$HERE/cabal-store"
OUT="$HERE/out/$MODE"

fail() {
    echo "ERROR: $*" >&2
    exit 1
}

GHC_VERSION="$("$GHC" --numeric-version)"

mkdir -p "$OUT"
rm -f "$OUT/linkage" "$OUT/libsimplex.a" "$OUT/libsqlcipher.a"

# The store keeps packages of earlier builds, so start from the exact unit cabal has planned
plan="$HERE/dist-newstyle/$MODE/cache/plan.json"
root="$(grep -o '"id":"simplex-chat-[0-9][^"]*"' "$plan" | cut -d'"' -f4 | sort -u || true)"
[[ -n "$root" && "$root" != *$'\n'* ]] || fail "expected one simplex-chat unit in $plan, found: '$root'"

package_dbs=()
for db in "$STORE_DIR/ghc-$GHC_VERSION"*/package.db; do
    package_dbs+=("--package-db=$db")
done

closure="$("$GHC_PKG" dump --global --expand-pkgroot --no-user-package-db \
    --global-package-db="$("$GHC" --print-global-package-db)" "${package_dbs[@]}" |
    awk -v root="$root" -f "$HERE/closure.awk")"

archives=()
shared=()
sqlcipher_dir=""
sqlcipher_lib=""

while IFS=$'\t' read -r package dir lib; do
    if [[ "$dir" == */cabal-store/* ]]; then
        # The store may have been built under another path, e.g. inside a container
        dir="$STORE_DIR/${dir#*/cabal-store/}"
        archives+=("$dir/lib$lib.a")
    else
        # Only the threaded runtime is supported
        if [[ "$lib" == HSrts-* ]]; then lib="${lib}_thr"; fi

        if [[ "$MODE" == bundled-ghc ]]; then
            archives+=("$dir/lib$lib.a")
        else
            shared+=("$lib-ghc$GHC_VERSION")
        fi
    fi

    if [[ "$package" == direct-sqlcipher ]]; then
        sqlcipher_dir="$dir"
        sqlcipher_lib="$lib"
    fi
done <<<"$closure"

[[ -n "$sqlcipher_dir" ]] || fail "direct-sqlcipher is not a dependency of $root"
for archive in "${archives[@]}"; do
    [[ -f "$archive" ]] || fail "missing $archive"
done

echo "Merging ${#archives[@]} archives into $OUT/libsimplex.a"

# GNU ar merges archives with an MRI script without extracting objects, which matters for the GHC
# RTS whose objects have unusual extensions. macOS ar lacks MRI support, so use libtool there.
if [[ "$(uname -s)" == "Darwin" ]]; then
    libtool -static -o "$OUT/libsimplex.a" "${archives[@]}"
    strip -S "$OUT/libsimplex.a"
else
    (
        cd "$OUT"
        {
            echo "CREATE libsimplex.a"
            printf 'ADDLIB %s\n' "${archives[@]}"
            echo "SAVE"
            echo "END"
        } | ar -M
    )
    strip --strip-unneeded "$OUT/libsimplex.a"
fi

# Take SQLCipher from the package cabal compiled, so both libraries hold the same code
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
(cd "$tmp" && ar x "$sqlcipher_dir/lib$sqlcipher_lib.a" sqlite3.o)
ar rcs "$OUT/libsqlcipher.a" "$tmp/sqlite3.o"
cp "$sqlcipher_dir/include/sqlite3.h" "$OUT/sqlite3.h"

require_symbols() {
    local library="$1" symbols symbol
    shift
    # macOS prefixes C symbols with an underscore
    symbols="$(nm "$library" 2>/dev/null | grep -E ' T _?(chat_|sqlite3_)' || true)"
    for symbol; do
        grep -qE " T _?$symbol\$" <<<"$symbols" || fail "$symbol is not defined in $library"
    done
}

require_symbols "$OUT/libsqlcipher.a" sqlite3_open sqlite3_key
require_symbols "$OUT/libsimplex.a" sqlite3_open chat_migrate_init chat_migrate_init_queue \
    chat_send_cmd chat_recv_msg_wait chat_close_store

{
    echo "$MODE"
    if [[ ${#shared[@]} -gt 0 ]]; then printf '%s\n' "${shared[@]}"; fi
} >"$OUT/linkage"

echo "Done: $OUT ($(du -sh "$OUT/libsimplex.a" | cut -f1))"
if [[ "$MODE" == bundled-ghc ]]; then
    echo "All binaries linking it must be built with -no-pie."
fi
