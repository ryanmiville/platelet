#!/usr/bin/env bash
# Cheap guardrails (seconds): run before pushing. Needs Bun or Node.js 18+.
# Slow checks run separately: scripts/clippy.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
run() { if command -v bun >/dev/null; then bun "$@"; else node "$@"; fi; }
status=0
for check in arch-check file-size private-strings tables-check; do
  if run "scripts/guardrails/$check.mjs"; then echo "ok: $check"; else echo "FAILED: $check"; status=1; fi
done
exit $status
