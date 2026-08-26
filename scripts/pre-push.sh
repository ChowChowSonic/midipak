#!/usr/bin/env bash
#
# pre-push.sh — Run the full CI pipeline before pushing.
#
# Usage:
#   ./scripts/pre-push.sh
#
# To install as a git hook:
#   git config core.hooksPath .githooks
#
set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

pass() { echo -e "${GREEN}✓ $1${NC}"; }
fail() { echo -e "${RED}✗ $1${NC}"; exit 1; }

echo "=== pre-push: running CI pipeline ==="
echo ""

echo "Checking formatting..."
cargo fmt --check || fail "cargo fmt failed. Run: cargo fmt"
pass "Formatting OK"

echo "Running clippy..."
cargo clippy -- -D warnings || fail "cargo clippy failed"
pass "Clippy OK"

echo "Running tests..."
cargo test || fail "cargo test failed"
pass "Tests OK"

echo "Building release..."
cargo build --release || fail "cargo build --release failed"
pass "Release build OK"

echo ""
echo -e "${GREEN}=== All checks passed ===${NC}"
