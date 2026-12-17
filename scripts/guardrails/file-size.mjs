// Every .rs file under apps/, crates/ and features/ stays at most 600 lines: split by capability.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const LIMIT = 600;
const problems = [];
function walk(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p);
    else if (p.endsWith(".rs")) {
      const n = readFileSync(p, "utf8").split("\n").length;
      if (n > LIMIT) problems.push(`${p}: ${n} lines (at most ${LIMIT})`);
    }
  }
}
["apps", "crates", "features"].forEach(walk);
for (const p of problems) console.error(`file-size: ${p}`);
process.exit(problems.length ? 1 : 0);
