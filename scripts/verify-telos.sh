#!/usr/bin/env bash
set -euo pipefail

# tpt-telos Formal Verification Gate
# Verifies all .telos specs in settlement/telos/

TELOS_DIR="settlement/telos"
TELOS_BIN="${TELOS_BIN:-tpt-telos}"

echo "=== tpt-telos Formal Verification Gate ==="
echo ""

if ! command -v "$TELOS_BIN" &>/dev/null; then
    echo "WARNING: tpt-telos binary not found on PATH."
    echo "Install with: cargo install tpt-telos"
    echo "Or set TELOS_BIN=/path/to/tpt-telos"
    echo ""
    echo "Skipping formal verification (non-fatal for development)."
    exit 0
fi

TOTAL_FILES=0
TOTAL_PASSED=0
TOTAL_FAILED=0

for spec in "$TELOS_DIR"/*.telos; do
    if [ ! -f "$spec" ]; then
        echo "No .telos files found in $TELOS_DIR"
        exit 0
    fi

    NAME=$(basename "$spec" .telos)
    TOTAL_FILES=$((TOTAL_FILES + 1))
    echo -n "[$NAME] verifying... "

    if "$TELOS_BIN" verify "$spec" 2>/dev/null; then
        echo "PASS"
        TOTAL_PASSED=$((TOTAL_PASSED + 1))
    else
        echo "FAIL"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
    fi
done

echo ""
echo "=== Results: $TOTAL_PASSED/$TOTAL_FILES passed, $TOTAL_FAILED failed ==="

if [ "$TOTAL_FAILED" -gt 0 ]; then
    exit 1
fi
