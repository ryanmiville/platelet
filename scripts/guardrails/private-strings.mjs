// No personal home folders, tailnet hostnames, CGNAT IPs or personal email addresses in tracked files.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const files = execFileSync("git", ["ls-files"], { encoding: "utf8" }).split("\n").filter(Boolean);
const rules = [
  [/\/Users\/(?!<|\$|example)[a-z0-9_.-]+\//i, "a personal home folder"],
  [/\/home\/(?!<|\$|example|user\/)[a-z0-9_.-]+\//i, "a personal home folder"],
  [/[a-z0-9-]+\.ts\.net\b/i, "a tailnet hostname"],
  [/\b100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}\b/, "a CGNAT IP"],
  [/[a-z0-9._%+-]+@(gmail|icloud|me|outlook|hotmail|proton(mail)?)\.(com|me)\b/i, "a personal email address"],
];
const problems = [];
for (const f of files) {
  if (f.startsWith("scripts/guardrails/")) continue;
  let text;
  try {
    text = readFileSync(f, "utf8");
  } catch {
    continue;
  }
  for (const [re, what] of rules) if (re.test(text)) problems.push(`${f}: ${what}`);
}
for (const p of problems) console.error(`private-strings: ${p}`);
process.exit(problems.length ? 1 : 0);
