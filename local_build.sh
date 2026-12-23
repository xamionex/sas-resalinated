#!/usr/bin/env bash
# Run cargo with the local sas-parser and xnb-rs checkouts instead of the pushed versions.
# Usage: ./local_build.sh [cargo arguments]   Without arguments it runs "build --bins".
# Examples: ./local_build.sh test --lib, ./local_build.sh run --bin sas2-resalinated
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

PARSER="$(cd .. && pwd)/sas-parser"
if [ ! -f "$PARSER/Cargo.toml" ]; then
    echo "sas-parser was not found at $PARSER" >&2
    exit 1
fi
[ $# -gt 0 ] || set -- build --bins

# The xnb crate is used from its checkout too when there is one.
XNB="$(cd ../.. && pwd)/xnb-rs"
PATCHES=(--config "patch.\"https://github.com/xamionex/sas-parser.git\".sas-parser.path=\"$PARSER\"")
if [ -f "$XNB/Cargo.toml" ]; then
    PATCHES+=(--config "patch.\"https://github.com/xamionex/xnb-rs.git\".xnb.path=\"$XNB\"")
fi

# The patch rewrites Cargo.lock, so the committed state is put back afterwards.
LOCK="$(mktemp)"
cp Cargo.lock "$LOCK"
trap 'cp "$LOCK" Cargo.lock; rm -f "$LOCK"' EXIT

cargo "${PATCHES[@]}" "$@"
