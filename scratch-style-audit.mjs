import fs from "node:fs";
import path from "node:path";

const files = [];
(function walk(d) {
  for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name);
    if (e.isDirectory()) walk(p);
    else if (p.endsWith(".vue")) files.push(p);
  }
})("src");

const rules = (s) => {
  const css = (s.match(/<style scoped>([\s\S]*?)<\/style>/) || [])[1] || "";
  return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    sel: m[1].trim().replace(/\s+/g, " "),
    decl: m[2].split(";").map((x) => x.trim().replace(/\s+/g, " ")).filter(Boolean).sort().join("; "),
  }));
};

const bySel = {};
for (const f of files) {
  for (const r of rules(fs.readFileSync(f, "utf8"))) {
    (bySel[r.sel] = bySel[r.sel] || []).push({ f, decl: r.decl });
  }
}

const prefixes = process.argv.slice(2);
for (const [sel, list] of Object.entries(bySel)) {
  const uniqueFiles = [...new Set(list.map((x) => x.f))];
  if (uniqueFiles.length < 2) continue;
  if (prefixes.length && !prefixes.some((p) => sel === p || sel.startsWith(p))) continue;
  const bodies = new Set(list.map((x) => x.decl));
  console.log(`\n${sel}  [${uniqueFiles.length} files, ${bodies.size} body(ies)]`);
  for (const x of list) console.log(`    ${x.decl}   <- ${x.f}`);
}
