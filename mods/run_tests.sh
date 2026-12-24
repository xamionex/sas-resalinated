#!/usr/bin/env bash
# Run the mod tests that need no game files.
# Usage: mods/run_tests.sh [value_expr_vectors.json]   The file is in tests/fixtures of sas-parser. Without it the expression tests are skipped.
set -euo pipefail
expressions="$(realpath -m "${1:-$(dirname "${BASH_SOURCE[0]}")/../../sas-parser/tests/fixtures/value_expr_vectors.json}")"
cd "$(dirname "${BASH_SOURCE[0]}")/tests"

run() {
    echo "== $1"
    dotnet run --project "$1" -- "${@:2}"
}

run SaS1Rules "$PWD/fixtures/affix_vectors.json"
run SaS2Rules
run Scripts "$PWD/../../tests/fixtures/script_vectors.json"
if [ -f "$expressions" ]; then
    run SaS1ValueExpr "$expressions"
    run SaS2ValueExpr "$expressions"
else
    echo "Skipped the expression tests, $expressions was not found"
fi
