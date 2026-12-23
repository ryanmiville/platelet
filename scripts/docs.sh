#!/usr/bin/env bash
# Writes docs/cli.md from the command table (`--check` only says whether it is current).
set -euo pipefail
cd "$(dirname "$0")/.."
blood run tools/docs -- "$@"
