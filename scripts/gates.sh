#!/usr/bin/env bash
# EntengRS verification gates (Git Bash / WSL / CI).
# Usage:
#   scripts/gates.sh              # full gates: UI typecheck+build, fmt, clippy, tests
#   scripts/gates.sh --quick      # fast pre-commit subset: fmt check + UI typecheck
#   scripts/gates.sh --release    # full gates + cargo build --release
#   SKIP_UI=1 scripts/gates.sh    # skip UI gates (e.g. node_modules not installed)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

QUICK=0
RELEASE=0
for arg in "$@"; do
  case "$arg" in
    --quick) QUICK=1 ;;
    --release) RELEASE=1 ;;
    -h|--help)
      sed -n '2,9p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

step() {
  echo ""
  echo "==> $*"
  "$@"
}

if [ "${SKIP_UI:-0}" != "1" ]; then
  if [ ! -d "ui/node_modules" ]; then
    echo "ui/node_modules missing. Run: npm --prefix ui ci" >&2
    exit 1
  fi
  step npm --prefix ui run typecheck
fi

step cargo fmt --check

if [ "$QUICK" = "1" ]; then
  echo ""
  echo "Quick gates passed."
  exit 0
fi

if [ "${SKIP_UI:-0}" != "1" ]; then
  # ui/dist must exist before any cargo build because tauri::generate_context! embeds it.
  # Removing the old dist first avoids Vite's prepareOutDir rmSync hitting sandbox shims.
  rm -rf ui/dist
  step npm --prefix ui run build
fi

step cargo clippy --all-targets -- -D warnings
step cargo test

if [ "$RELEASE" = "1" ]; then
  step cargo build --release
fi

echo ""
echo "All gates passed."
