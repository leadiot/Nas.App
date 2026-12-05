// 汇总各平台产物与 minisign 签名，生成自动更新用的 latest.json。
// 用法：node scripts/gen-latest-json.mjs --dir <产物目录> [--out release/latest.json] [--notes 说明文本]
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i === -1 ? fallback : process.argv[i + 1];
}

const args = {
  dir: path.resolve(arg("dir", "release/artifacts")),
  out: path.resolve(arg("out", path.join(ROOT, "release/latest.json"))),
  notes: arg("notes", ""),
  baseUrl: arg("base-url", ""),
};

const app = JSON.parse(fs.readFileSync(path.join(ROOT, "src-tauri/tauri.conf.json"), "utf8"));
const version = arg("version", app.version);

// 更新包与安装包同名不同后缀，产物直接按更新用的那份记，服务端放什么就下什么。
const baseUrl = args.baseUrl || new URL(app.plugins.updater.endpoints[0], "http://localhost").href.replace(/latest\.json$/, "");

const ARCH = [
  [/aarch64|arm64/, "aarch64"],
  [/x86[_.-]?64|amd64|x64/, "x86_64"],
];

// 只有这几类产物能被 updater 安装：NSIS 的 setup.exe 和 tar.gz 打包的 AppImage。
// Android 的 APK/AAB 不参与自动更新（Tauri updater 不支持移动端），只挂 Release 手动分发。
const KINDS = [
  { suffix: "-setup.exe", key: (arch) => `windows-${arch}` },
  { suffix: ".AppImage.tar.gz", key: (arch) => `linux-${arch}` },
  { suffix: ".app.tar.gz", key: (arch) => `darwin-${arch}` },
];

function platformKey(name) {
  const kind = KINDS.find((item) => name.endsWith(item.suffix));
  if (!kind) return null;
  const arch = ARCH.map(([re, value]) => (re.test(name) ? value : "")).find(Boolean);
  if (!arch) throw new Error(`无法从文件名判断 CPU 架构: ${name}`);
  return kind.key(arch);
}

function walk(dir) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walk(p));
    else out.push(p);
  }
  return out;
}

const platforms = {};
for (const file of walk(args.dir)) {
  const name = path.basename(file);
  if (name.endsWith(".sig")) continue;

  const key = platformKey(name);
  if (!key) continue;
  if (!name.includes(version)) throw new Error(`产物版本号与 ${version} 不一致: ${name}`);
  if (platforms[key]) throw new Error(`${key} 有多个产物，请检查 ${args.dir}`);

  const sig = `${file}.sig`;
  if (!fs.existsSync(sig)) throw new Error(`缺少签名文件: ${path.basename(sig)}`);

  platforms[key] = {
    signature: fs.readFileSync(sig, "utf8").trim(),
    url: `${baseUrl}${encodeURIComponent(name)}`,
  };
}

const keys = Object.keys(platforms).sort();
if (keys.length === 0) throw new Error(`${args.dir} 里没有可用的更新产物`);

const doc = {
  version,
  notes: args.notes || `${app.productName} ${version}`,
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
  platforms: Object.fromEntries(keys.map((key) => [key, platforms[key]])),
};

fs.mkdirSync(path.dirname(args.out), { recursive: true });
fs.writeFileSync(args.out, `${JSON.stringify(doc, null, 2)}\n`);
console.log(`latest.json -> ${path.relative(ROOT, args.out)} (${keys.join(", ")})`);
