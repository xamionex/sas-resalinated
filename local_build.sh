#!/usr/bin/env bash
# Run cargo with the sas-parser checkout next to this repo instead of the pushed version.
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

# The patch rewrites Cargo.lock, so the committed state is put back afterwards.
LOCK="$(mktemp)"
cp Cargo.lock "$LOCK"
trap 'cp "$LOCK" Cargo.lock; rm -f "$LOCK"' EXIT

cargo --config "patch.\"https://github.com/xamionex/sas-parser.git\".sas-parser.path=\"$PARSER\"" "$@"
