#!/bin/bash

set -euo pipefail

if [[ ! -f "./simplex-chat/cabal.project" ]]; then
    echo "ERROR: simplex-chat submodule not initialised."
    echo "Run: git submodule update --init"
    exit 1
fi

OUT_DIR="generated/ffi"

mkdir -p "$OUT_DIR"

out="$OUT_DIR/bindings.rs"

bindgen \
    --no-copy '.*' \
    ./include/simplex_ffi.h \
    -o "$OUT_DIR/bindings.rs" \

echo "written: $out"

commit=$(git -C "./simplex-chat" rev-parse HEAD)
echo "simplex-chat-ref: ${commit}"

srps=$(awk '
    /^source-repository-package/ { in_srp = 1 }
    in_srp { print }
    /^[[:space:]]*$/ { in_srp = 0 }
' "./simplex-chat/cabal.project")

index_state=$(grep '^index-state:' "./simplex-chat/cabal.project") || {
    echo "ERROR: no index-state in simplex-chat/cabal.project"
    exit 1
}

out="$OUT_DIR/cabal.project"

cat <<EOF > "$out"
${index_state}

source-repository-package
    type: git
    location: https://github.com/simplex-chat/simplex-chat
    tag: ${commit}

EOF

echo "$srps" >> "$out"

cat <<EOF >> "$out"

constraints: zip +disable-bzip2 +disable-zstd

package simplex-chat
  flags: +client_library

package cryptostore
  flags: +use_crypton

package direct-sqlcipher
  flags: +openssl
EOF

echo "written: $out"
