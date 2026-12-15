import fs from "node:fs";
import cp from "node:child_process";

const read = (p) => fs.readFileSync(p, "utf8");
const head = (p) => cp.execSync(`git show HEAD:${p}`).toString();
const oldList = head("src/views/mobile/local/FoldersList.vue");
const oldView = head("src/views/mobile/local/FoldersView.vue");
const cur = read("src/views/mobile/local/FoldersView.vue");

const keys = (s) => [...new Set([...s.matchAll(/(?:sync|app|common|menu)\.[A-Za-z0-9_.]+/g)].map((x) => x[0]))].sort();
const a = keys(oldList + "\n" + oldView);
const b = keys(cur);
console.log("i18n keys  old/new:", a.length, b.length);
console.log("  lost:", a.filter((k) => !b.includes(k)));
console.log("  added:", b.filter((k) => !a.includes(k)));

const classes = (s) => [...new Set([...s.matchAll(/class="([a-zA-Z0-9_ -]+)"/g)].flatMap((x) => x[1].trim().split(/\s+/))) ].sort();
const ca = classes(oldList + "\n" + oldView);
const cb = classes(cur);
console.log("classes    old/new:", ca.length, cb.length);
console.log("  lost:", ca.filter((k) => !cb.includes(k)));

const funcs = (s) => [...new Set([...s.matchAll(/(?:async )?function ([A-Za-z0-9_]+)\(/g)].map((x) => x[1]))].sort();
const fa = funcs(oldList + "\n" + oldView);
const fb = funcs(cur);
console.log("functions  old/new:", fa.length, fb.length);
console.log("  lost:", fa.filter((k) => !fb.includes(k)));
console.log("  added:", fb.filter((k) => !fa.includes(k)));

// 模板中引用的顶层标识符（粗筛未定义变量）
const tpl = cur.slice(cur.indexOf("<template>"), cur.lastIndexOf("</template>"));
const script = cur.slice(cur.indexOf("<script setup>"), cur.indexOf("</script>"));
const declared = new Set([
  ...[...script.matchAll(/(?:const|let|var|function|async function|import)\s+(?:\{([^}]*)\}|([A-Za-z0-9_$]+))/g)]
    .flatMap((m) => (m[1] ? m[1].split(",").map((x) => x.trim().split(/\s+as\s+/).pop()) : [m[2]]))
    .filter(Boolean),
]);
const used = new Set([...tpl.matchAll(/(?:^|[\s"':=({,])([a-zA-Z_$][A-Za-z0-9_$]*)\s*(?:\(|\.|,|\)|;|\s)/g)].map((x) => x[1]));
const builtins = new Set(["$t", "$attrs", "$event", "true", "false", "null", "undefined", "v-if", "v-else", "v-else-if", "v-for", "in", "of", "key", "class", "type", "template", "div", "span", "button", "input", "label", "p", "ul", "li", "ScPage", "ScDialog", "ScIcon", "ScButton", "ScSwipeRow", "ScFullscreenDialog", "SyncFolderEditor", "WATCH"]);
const missing = [...used].filter((x) => !declared.has(x) && !builtins.has(x) && !/^(row|item|event|key|el|n)$/.test(x));
console.log("template identifiers possibly undeclared:", missing.join(", ") || "none");
