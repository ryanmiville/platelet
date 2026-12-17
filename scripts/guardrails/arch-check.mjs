// Architecture rules (ARCHITECTURE.md §4), after Rycast's scripts/guardrails/arch-check.mjs:
// downward layers from the resolved graph, zero cross-feature deps, headless engines, forbid(unsafe),
// a small App, a thin desktop root, no tests, crate naming, workspace completeness, one Rune rev.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const problems = [];
const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], { encoding: "utf8", maxBuffer: 1 << 28 }));
const members = new Set(meta.workspace_members);
const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const tier = (p) => (p.manifest_path.includes("/apps/") ? "app" : p.manifest_path.includes("/features/") ? "feature" : p.manifest_path.includes("/crates/") ? "crate" : "external");

function reach(id, seen = new Set()) {
  for (const d of nodes.get(id)?.deps ?? []) {
    if (!d.dep_kinds.some((k) => k.kind === null || k.kind === "build")) continue;
    if (seen.has(d.pkg)) continue;
    seen.add(d.pkg);
    reach(d.pkg, seen);
  }
  return seen;
}

// Engines that never reach Rune: they run in the CLI too.
const HEADLESS = new Set(["rymi-notes", "rymi-control", "rymi-platform"]);
for (const id of members) {
  const p = pkgs.get(id);
  const t = tier(p);
  for (const dep of reach(id)) {
    const d = pkgs.get(dep);
    const dt = tier(d);
    if (t === "crate" && (dt === "feature" || dt === "app")) problems.push(`${p.name} (crates/) reaches ${d.name}: dependencies flow downward`);
    if (t === "feature" && dt === "app") problems.push(`${p.name} reaches the app ${d.name}`);
    if (t === "feature" && dt === "feature") problems.push(`${p.name} reaches the feature ${d.name}: features never depend on each other`);
    if (HEADLESS.has(p.name) && d.name.startsWith("rune")) problems.push(`${p.name} is headless but reaches ${d.name}`);
  }
  if (t === "feature" && !p.name.startsWith("rymi-feature-")) problems.push(`${p.name}: features are named rymi-feature-<id>`);
  const root = [join(p.manifest_path, "../src/lib.rs"), join(p.manifest_path, "../src/main.rs")].find(existsSync);
  if (root && !readFileSync(root, "utf8").includes("#![forbid(unsafe_code)]") && !p.manifest_path.includes("/apps/desktop/")) problems.push(`${p.name}: ${root} lacks #![forbid(unsafe_code)]`);
}
if (!readFileSync("apps/desktop/src/lib.rs", "utf8").includes("#![forbid(unsafe_code)]")) problems.push("apps/desktop/src/lib.rs lacks #![forbid(unsafe_code)]");

// Every crate folder is a workspace member.
const memberPaths = new Set([...members].map((id) => pkgs.get(id).manifest_path));
for (const dir of ["apps", "crates", "features"]) {
  for (const name of readdirSync(dir)) {
    const m = join(process.cwd(), dir, name, "Cargo.toml");
    if (existsSync(m) && !memberPaths.has(m)) problems.push(`${dir}/${name} isn't in the workspace's members`);
  }
}

// One Rune: every anomalyco/rune package (rune-vim's included) resolves to the same rev.
const revs = new Set(meta.packages.filter((p) => p.source?.includes("github.com/anomalyco/rune")).map((p) => p.source.split("#")[1]));
if (revs.size > 1) problems.push(`anomalyco/rune resolves to ${revs.size} revs (${[...revs].join(", ")}): pin rune-vim to a commit built on the workspace's rev`);

// A thin desktop root and a small App.
const rootFiles = readdirSync("apps/desktop/src").filter((f) => f.endsWith(".rs"));
if (rootFiles.length > 6) problems.push(`apps/desktop/src/ has ${rootFiles.length} root .rs files (at most 6): domains live in folders`);
const app = readFileSync("apps/desktop/src/app.rs", "utf8").match(/pub struct App \{([\s\S]*?)\n\}/);
const fields = app ? app[1].split("\n").filter((l) => /^\s*pub \w+:/.test(l)).length : 0;
if (fields > 5) problems.push(`struct App has ${fields} fields (at most 5)`);

// No tests (AGENTS.md).
function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    if (name === "target" || name.startsWith(".") || name === "node_modules") continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}
for (const f of walk(".")) {
  if (!f.endsWith(".rs")) continue;
  if (/(^|\/)tests\//.test(f) || /_tests?\.rs$|(^|\/)tests\.rs$/.test(f)) problems.push(`${f}: no test files`);
  const src = readFileSync(f, "utf8");
  if (/#\[(cfg\()?test\)?\]/.test(src)) problems.push(`${f}: no #[test] or #[cfg(test)]`);
  if (/^use crate::\*;/m.test(src)) problems.push(`${f}: no use crate::*;`);
}

for (const p of problems) console.error(`arch-check: ${p}`);
process.exit(problems.length ? 1 : 0);
