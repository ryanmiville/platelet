#!/usr/bin/env bash
# Zero clippy diagnostics across the workspace.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo clippy --workspace --all-targets -- -D warnings
