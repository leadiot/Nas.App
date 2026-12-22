// 汇总各平台产物与 minisign 签名，生成自动更新用的 latest.json。
// 用法：node scripts/gen-latest-json.mjs --dir <产物目录> [--out release/latest.json]
//       [--changelog CHANGELOG.md] [--notes 说明文本] [--notes-out notes.md]
// notes 优先取 --notes，否则从 CHANGELOG.md 按版本号提取对应段落；供客户端更新对话框与 Release 正文共用。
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
  changelog: path.resolve(arg("changelog", path.join(ROOT, "CHANGELOG.md"))),
  notes: arg("notes", ""),
  notesOut: arg("notes-out", ""),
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

// 这几个平台走 Tauri updater。Tauri 2 的 createUpdaterArtifacts: true 直接复用
// 安装包本体作为更新包（Windows 的 setup.exe、Linux 的 AppImage），不再产出 tar.gz/zip；
// 签名是同名 .sig。Android 不走 Tauri updater，APK 在下面的 android 段单独输出给自研更新流程。
const KINDS = [
  { suffix: "-setup.exe", key: (arch) => `windows-${arch}` },
  { suffix: ".AppImage", key: (arch) => `linux-${arch}` },
];

// portable 免安装版不走 Tauri updater，单独放在 portable 段供桌面自研流程读取。
// 产物名由 pack.ps1 生成：Nas.App_<version>_<rid>-portable.zip（rid 含平台与架构）。
function portableKey(name) {
  if (!name.endsWith("-portable.zip")) return null;
  if (/windows/.test(name)) {
    return /aarch64|arm64/.test(name) ? "windows-aarch64" : "windows-x86_64";
  }
  if (/linux/.test(name)) return "linux-x86_64";
  return null;
}

// Android 不走 Tauri updater（插件不支持移动端），单独放在 android 段供客户端自研流程读取。
// 产物名由 release.yml 生成：Nas.App_<version>_android-<abi>.apk。
function androidKey(name) {
  const match = name.match(/android-(arm64|arm|x86_64|x86|universal)\.apk$/i);
  return match ? match[1].toLowerCase() : null;
}

function readSha256(file) {
  const sidecar = `${file}.sha256`;
  if (!fs.existsSync(sidecar)) {
    throw new Error(`缺少校验文件: ${path.basename(sidecar)}`);
  }
  const hash = fs.readFileSync(sidecar, "utf8").trim().split(/\s+/)[0];
  if (!/^[0-9a-f]{64}$/i.test(hash)) {
    throw new Error(`校验文件内容无效: ${path.basename(sidecar)}`);
  }
  return hash.toLowerCase();
}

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
const androidPackages = {};
const portablePackages = {};
for (const file of walk(args.dir)) {
  const name = path.basename(file);
  if (name.endsWith(".sig") || name.endsWith(".sha256")) continue;

  const pkey = portableKey(name);
  if (pkey) {
    if (!name.includes(version)) throw new Error(`产物版本号与 ${version} 不一致: ${name}`);
    if (portablePackages[pkey]) throw new Error(`portable-${pkey} 有多个产物，请检查 ${args.dir}`);
    portablePackages[pkey] = {
      sha256: readSha256(file),
      url: `${baseUrl}${encodeURIComponent(name)}`,
    };
    continue;
  }

  const abi = androidKey(name);
  if (abi) {
    if (!name.includes(version)) throw new Error(`产物版本号与 ${version} 不一致: ${name}`);
    if (androidPackages[abi]) throw new Error(`android-${abi} 有多个产物，请检查 ${args.dir}`);
    androidPackages[abi] = {
      sha256: readSha256(file),
      url: `${baseUrl}${encodeURIComponent(name)}`,
    };
    continue;
  }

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
const portableKeys = Object.keys(portablePackages).sort();
if (keys.length === 0 && Object.keys(androidPackages).length === 0 && portableKeys.length === 0) {
  throw new Error(`${args.dir} 里没有可用的更新产物`);
}

/** 从 CHANGELOG.md 提取指定版本的正文（不含版本标题），找不到返回空串。 */
function extractChangelogNotes(file, ver) {
  if (!fs.existsSync(file)) return "";
  const escaped = ver.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const heading = new RegExp(`^#{1,6}\\s+\\[?v?${escaped}\\]?\\s*$`, "i");
  const lines = fs.readFileSync(file, "utf8").replace(/\r\n?/g, "\n").split("\n");
  const start = lines.findIndex((line) => heading.test(line.trim()));
  if (start === -1) return "";
  const baseLevel = /^#+/.exec(lines[start].trim())[0].length;
  const body = [];
  for (let i = start + 1; i < lines.length; i += 1) {
    const nextHeading = /^(#{1,6})\s+/.exec(lines[i]);
    if (nextHeading && nextHeading[1].length <= baseLevel) break;
    body.push(lines[i]);
  }
  return body.join("\n").trim();
}

const changelogNotes = args.notes ? "" : extractChangelogNotes(args.changelog, version);
if (!args.notes && !changelogNotes) {
  console.warn(`CHANGELOG.md 中未找到 ${version} 的更新说明，将使用默认文案`);
}
const notes = args.notes || changelogNotes || `${app.productName} ${version}`;
if (args.notesOut) {
  fs.mkdirSync(path.dirname(path.resolve(args.notesOut)), { recursive: true });
  fs.writeFileSync(path.resolve(args.notesOut), `${notes}\n`);
}
const pubDate = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
const doc = {
  version,
  notes,
  pub_date: pubDate,
  platforms: Object.fromEntries(keys.map((key) => [key, platforms[key]])),
};

// portable 段供桌面免安装版自研更新读取（安装版 updater 忽略此段）。
if (portableKeys.length > 0) {
  doc.portable = {
    version,
    notes,
    pub_date: pubDate,
    packages: Object.fromEntries(portableKeys.map((key) => [key, portablePackages[key]])),
  };
}

// 额外的 android 段不影响桌面 updater（它只按自己的 target 平台键取值）。
if (Object.keys(androidPackages).length > 0) {
  doc.android = {
    version,
    notes,
    pub_date: pubDate,
    packages: Object.fromEntries(
      Object.keys(androidPackages)
        .sort()
        .map((abi) => [abi, androidPackages[abi]]),
    ),
  };
}

fs.mkdirSync(path.dirname(args.out), { recursive: true });
fs.writeFileSync(args.out, `${JSON.stringify(doc, null, 2)}\n`);
const allKeys = [
  ...keys,
  ...portableKeys.map((key) => `portable-${key}`),
  ...Object.keys(androidPackages).map((abi) => `android-${abi}`),
].sort();
console.log(`latest.json -> ${path.relative(ROOT, args.out)} (${allKeys.join(", ")})`);
