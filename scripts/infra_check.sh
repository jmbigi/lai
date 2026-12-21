#!/usr/bin/env bash
# scripts/infra_check.sh — verifies the local LLM infrastructure before running
# the autonomous-programming tablero (Regla 21).
# Usage: bash scripts/infra_check.sh [--today YYYY-MM-DD]

set -uo pipefail

while [[ $# -gt 0 ]]; do
  case "$1" in
    --today)
      [[ $# -ge 2 ]] || { echo "--today requires YYYY-MM-DD" >&2; exit 2; }
      shift 2
      ;;
    --today=*)
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--today YYYY-MM-DD]"
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LLAMA_CANDIDATES=(
  "/home/kubuntu/llama.cpp/build/bin/llama-cli"
  "/home/kubuntu/llama.cpp-bin/llama-b12567/llama-cli"
)

PASS=0
FAIL=0
WARN=0

ok() {
  echo "[OK] $*"
  PASS=$((PASS + 1))
}

warn() {
  echo "[WARN] $*"
  WARN=$((WARN + 1))
}

fail() {
  echo "[FAIL] $*"
  FAIL=$((FAIL + 1))
}

echo "=== Infrastructure check ($ROOT) ==="

llama_found=0
for entry in "${LLAMA_CANDIDATES[@]}"; do
  if [[ -x "$entry" ]]; then
    ok "$entry found"
    llama_found=1
  else
    fail "$entry NOT found"
  fi
done

if [[ $llama_found -eq 0 ]]; then
  echo ""
  echo "RESULT: FAIL (no llama-cli candidate found)"
  exit "$FAIL"
fi

if command -v python3 >/dev/null 2>&1; then
  ok "python3 available ($(python3 --version 2>&1 | awk '{print $2}'))"
else
  fail "python3 not found"
fi

if command -v go >/dev/null 2>&1; then
  ok "go available ($(go version | awk '{print $3}'))"
else
  warn "go not found"
fi

cargo_manifest="$ROOT/lai_rust/Cargo.toml"
if [[ -f "$cargo_manifest" ]]; then
  ok "Cargo.toml present ($cargo_manifest)"
else
  fail "Rust manifest not found at $cargo_manifest"
fi

echo ""
if [[ $FAIL -eq 0 ]]; then
  echo "RESULT: OK (pass=$PASS warn=$WARN)"
else
  echo "RESULT: FAIL (fail=$FAIL pass=$PASS warn=$WARN)"
fi
exit "$FAIL"
