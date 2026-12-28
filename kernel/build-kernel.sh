#!/usr/bin/env bash
# Build only the BlackBox kernel package. Run as root; the result is in out/packages/.
set -euo pipefail
cd "$(dirname "$0")/.."
exec build/blackbox-build build -w 1 linux
