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

// 全局类名，用于判断视图里是否重新实现了同一套样式
const global = fs.readFileSync("src/styles/main.css", "utf8");
const globalClasses = new Set([...global.matchAll(/\.[a-zA-Z][-\w]+/g)].map((m) => m[0].slice(1)));

const hits = [];
for (const f of files) {
  for (const r of rules(fs.readFileSync(f, "utf8"))) {
    const name = r.sel.replace(/:.*$/, "").trim();
    if (!name.startsWith(".")) continue;
    const cls = name.slice(1);
    if (globalClasses.has(cls)) hits.push({ f, sel: r.sel, decl: r.decl, cls });
  }
}

console.log("=== scoped rules whose class name already exists globally ===");
for (const h of hits) console.log(`${h.f}\n    ${h.sel} { ${h.decl} }`);

console.log("\n=== link-style button bodies (accent + no chrome) ===");
for (const f of files) {
  for (const r of rules(fs.readFileSync(f, "utf8"))) {
    if (/color: var\(--accent\)/.test(r.decl) && /cursor: pointer/.test(r.decl) && /border/.test(r.decl) && /background: none/.test(r.decl)) {
      console.log(`${f}\n    ${r.sel} { ${r.decl} }`);
    }
  }
}
