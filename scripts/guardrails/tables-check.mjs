// The command table: every example parses back to its command, and docs/cli.md is current.
import { execFileSync } from "node:child_process";

if (process.env.RYMI_GUARDRAILS_NO_CARGO) {
  console.error("tables-check: skipped (RYMI_GUARDRAILS_NO_CARGO)");
  process.exit(0);
}
try {
  execFileSync("cargo", ["run", "-q", "-p", "rymi-control", "--", "--check"], { stdio: "inherit" });
} catch {
  process.exit(1);
}
