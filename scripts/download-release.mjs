// 从 GitHub Releases 下载 Nas.App 的发布产物（默认最新版）。
// 用法：node scripts/download-release.mjs [选项]
//   --repo <owner/name>       仓库，默认 leadiot/Nas.App
//   --tag <tag>               指定版本（如 v2.0.19），默认取最新 Release
//   --platform <name>         all（默认）/ windows / linux / android
//   --out <dir>               输出目录，默认 release/downloads
//   --include <glob...>       只下文件名含这些片段的产物（可多个）
//   --exclude <glob...>       排除文件名含这些片段的产物（可多个）
//   --no-verify               跳过 SHA256 校验（默认校验）
//   --overwrite              已存在且校验通过的文件也重新下载
//   --dry-run                只列出将要下载的文件，不落盘
//   --list                   列出匹配到的 Release 版本后退出
//   --limit <n>              --list 时列出多少个版本，默认 5
//
// 环境变量：GITHUB_TOKEN 可选，仅用于抬高 GitHub API 速率限制（公开仓库匿名可读）。
// 说明：校验用的 .sha256 文件由 pack.ps1 / CI 生成，格式为 "<hash>  <文件名>"。
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import crypto from "node:crypto";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = path.resolve(import.meta.dirname, "..");

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i === -1 ? fallback : process.argv[i + 1];
}
function has(name) {
  return process.argv.includes(`--${name}`);
}
function many(name) {
  const out = [];
  for (let i = 0; i < process.argv.length; i++) {
    if (process.argv[i] !== `--${name}`) continue;
    let j = i + 1;
    while (j < process.argv.length && !process.argv[j].startsWith("--")) out.push(process.argv[j++]);
    i = j - 1;
  }
  return out;
}

const cfg = {
  repo: arg("repo", "leadiot/Nas.App"),
  tag: arg("tag", ""),
  platform: arg("platform", "all"),
  out: path.resolve(arg("out", path.join(ROOT, "release/downloads"))),
  includes: many("include"),
  excludes: many("exclude"),
  verify: !has("no-verify"),
  overwrite: has("overwrite"),
  dryRun: has("dry-run"),
  list: has("list"),
  limit: Number(arg("limit", "5")),
  token: process.env.GITHUB_TOKEN || "",
};

const PLATFORMS = new Set(["all", "windows", "linux", "android"]);
// Release 里真正挂出来的文件类型（与 release.yml 的 softprops/action-gh-release files 对齐）。
const ALLOW = [
  /\.exe$/i, /\.sig$/i, /\.deb$/i, /\.AppImage$/i, /\.AppImage\.tar\.gz$/i,
  /\.zip$/i, /\.sha256$/i, /\.manifest\.json$/i, /\.apk$/i, /\.aab$/i,
  /^latest\.json$/i, /^readme\.txt$/i,
];

const mb = (bytes) => (bytes / 1024 / 1024).toFixed(1) + " MB";

// 进度显示：TTY 下用 \r 原地刷新进度条；输出被重定向时每 20% 打一行，避免日志刷屏。
function createProgress(label, total) {
  const tty = !!process.stdout.isTTY;
  const width = process.stdout.columns || 100;
  const name = label.length > 24 ? label.slice(0, 21) + "..." : label;
  const started = Date.now();
  let lastRender = 0;
  let lastPct = -20;
  function tick(bytes) {
    const now = Date.now();
    const pct = total ? Math.min(100, (bytes / total) * 100) : 0;
    if (tty) {
      if (pct < 100 && now - lastRender < 80) return; // 节流，避免每个 chunk 都重绘
      lastRender = now;
      const sec = (now - started) / 1000;
      const speed = sec > 0 ? bytes / sec : 0;
      const eta = speed > 0 ? Math.max(0, (total - bytes) / speed) : 0;
      const filled = Math.round((pct / 100) * 20);
      const bar = "=".repeat(filled) + "-".repeat(20 - filled);
      const line = `  ${name} [${bar}] ${pct.toFixed(0).padStart(3)}% ${mb(bytes)}/${mb(total)} ${mb(speed)}/s 剩余 ${eta.toFixed(0)}s`;
      process.stdout.write(`\r${line.slice(0, width).padEnd(width)}`);
    } else if (pct - lastPct >= 20) {
      lastPct = pct;
      console.log(`  ${name} [${pct.toFixed(0)}%] ${mb(bytes)}/${mb(total)}`);
    }
  }
  function done() {
    if (tty) process.stdout.write(`\r${" ".repeat(width)}\r`);
  }
  return { tick, done };
}
// 产物段形如 Nas.Net_<版本>_<平台>-<架构>-<类型>，平台段前是下划线、后是连字符。
const platformOfName = (name) => {
  const n = name.toLowerCase();
  if (/_android[-_.]/.test(n)) return "android";
  if (/_windows[-_.]/.test(n)) return "windows";
  if (/_linux[-_.]/.test(n)) return "linux";
  return "shared"; // latest.json / readme.txt / 无法判定的
};

function checkArgs() {
  if (!PLATFORMS.has(cfg.platform)) {
    throw new Error(`--platform 只能是 all/windows/linux/android，收到 ${cfg.platform}`);
  }
  if (!cfg.repo.includes("/")) throw new Error(`--repo 格式应为 owner/name，收到 ${cfg.repo}`);
  if (!Number.isFinite(cfg.limit) || cfg.limit < 1) throw new Error("--limit 必须是正整数");
}

function headers(extra = {}) {
  const h = { Accept: "application/vnd.github+json", "User-Agent": "nas-app-release-downloader", ...extra };
  if (cfg.token) h.Authorization = `Bearer ${cfg.token}`;
  return h;
}

async function api(url, opt = {}) {
  const res = await fetch(url, opt);
  const text = await res.text();
  if (!res.ok) {
    let hint = "";
    if (res.status === 403 && /rate limit/i.test(text)) {
      hint = "（GitHub 匿名 API 限流，设置 GITHUB_TOKEN 后重试）";
    } else if (res.status === 404) {
      hint = "（仓库不存在、为私有仓库或该 tag 无 Release；私有仓库需 GITHUB_TOKEN）";
    }
    throw new Error(`${res.status} ${text.slice(0, 300)}${hint}`);
  }
  return text ? JSON.parse(text) : null;
}

const apiBase = () => `https://api.github.com/repos/${cfg.repo}`;

function wanted(asset) {
  const name = asset.name;
  if (!ALLOW.some((re) => re.test(name))) return false;
  const p = platformOfName(name);
  if (cfg.platform !== "all" && p !== "shared" && p !== cfg.platform) return false;
  if (cfg.includes.length && !cfg.includes.some((s) => name.toLowerCase().includes(s.toLowerCase()))) return false;
  if (cfg.excludes.some((s) => name.toLowerCase().includes(s.toLowerCase()))) return false;
  return true;
}

// 解析 "<hash>  <文件名>" 格式的 .sha256 文件；
// 部分 .sha256 只有单独一个 hash（文件在上一行写出），这里按第一段 64 位 hex 取。
function parseSha256(text) {
  const m = text.match(/\b([a-f0-9]{64})\b/i);
  return m ? m[1].toLowerCase() : "";
}

async function sha256File(file) {
  const hash = crypto.createHash("sha256");
  for await (const chunk of fs.createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

async function main() {
  checkArgs();
  const releases = cfg.tag
    ? [await api(`${apiBase()}/releases/tags/${encodeURIComponent(cfg.tag)}`, { headers: headers() })]
    : await api(`${apiBase()}/releases?per_page=100`, { headers: headers() });

  if (cfg.list) {
    const show = releases.slice(0, cfg.limit);
    console.log(`${cfg.repo} 的 Release（显示 ${show.length}/${releases.length}）：`);
    for (const r of show) {
      const date = (r.published_at || "").slice(0, 10);
      console.log(`  ${r.tag_name.padEnd(14)} ${date.padEnd(12)} ${r.name || ""}  assets=${r.assets.length}`);
    }
    return;
  }

  const release = releases[0];
  if (!release) throw new Error("没有找到任何 Release（检查 --tag / 仓库地址）");
  const assets = release.assets.filter(wanted);
  if (!assets.length) throw new Error(`Release ${release.tag_name} 中没有匹配的产物（检查 --platform / --include）`);

  const tag = release.tag_name;
  const outDir = path.join(cfg.out, tag);
  console.log(`Release  ${release.name || tag}  (${tag})`);
  console.log(`平台筛选 ${cfg.platform}   输出目录 ${outDir}   待处理 ${assets.length} 个文件，共 ${mb(assets.reduce((n, a) => n + a.size, 0))}`);

  if (cfg.dryRun) {
    for (const a of assets) console.log(`  ${platformOfName(a.name).padEnd(8)} ${a.name}  ${mb(a.size)}`);
    return;
  }

  fs.mkdirSync(outDir, { recursive: true });

  // 1. 先下校验文件与清单，供下载后核对。
  const meta = assets.filter((a) => /\.sha256$|\.manifest\.json$/i.test(a.name));
  const payload = assets.filter((a) => !meta.includes(a));
  const expected = new Map(); // 文件名 -> 期望 sha256
  let downloaded = 0;
  let skipped = 0;

  async function download(asset) {
    const dest = path.join(outDir, asset.name);
    if (!cfg.overwrite && fs.existsSync(dest) && fs.statSync(dest).size === asset.size) {
      skipped++;
      return dest;
    }
    const res = await fetch(asset.browser_download_url, {
      headers: headers({ Accept: "application/octet-stream" }),
    });
    if (!res.ok || !res.body) throw new Error(`下载失败 ${asset.name}: ${res.status}`);
    const prog = createProgress(`下载 ${asset.name}`, asset.size);
    let received = 0;
    const counter = new Transform({
      transform(chunk, _enc, cb) {
        received += chunk.length;
        prog.tick(received);
        cb(null, chunk);
      },
    });
    const tmp = `${dest}.part`;
    try {
      await pipeline(Readable.fromWeb(res.body), counter, fs.createWriteStream(tmp));
    } catch (e) {
      prog.done();
      throw e;
    }
    prog.done();
    fs.renameSync(tmp, dest);
    downloaded++;
    console.log(`  下载  ${asset.name}  ${mb(asset.size)}`);
    return dest;
  }

  for (const asset of meta) {
    const f = await download(asset);
    if (/\.sha256$/i.test(asset.name)) {
      const target = asset.name.replace(/\.sha256$/i, "");
      const hash = parseSha256(fs.readFileSync(f, "utf8"));
      if (hash) expected.set(target, hash);
    } else if (/\.manifest\.json$/i.test(asset.name)) {
      try {
        const doc = JSON.parse(fs.readFileSync(f, "utf8"));
        for (const item of doc.artifacts || []) {
          if (item.name && /^[a-f0-9]{64}$/i.test(item.sha256 || "")) expected.set(item.name, item.sha256.toLowerCase());
        }
      } catch { /* 清单损坏不影响主流程，继续用 .sha256 */ }
    }
  }

  // 2. 下载本体。
  for (const asset of payload) {
    await download(asset);
  }

  // 3. 校验：未找到 .sha256 / manifest 记录的产物标为跳过校验。
  let verified = 0;
  let unchecked = 0;
  const failures = [];
  if (cfg.verify) {
    for (const asset of payload) {
      const want = expected.get(asset.name);
      if (!want) { unchecked++; continue; }
      const got = await sha256File(path.join(outDir, asset.name));
      if (got !== want) failures.push(`${asset.name}（期望 ${want.slice(0, 12)}…，实际 ${got.slice(0, 12)}…）`);
      else verified++;
    }
  }

  console.log(`\n完成：下载 ${downloaded}，跳过已存在 ${skipped}，共 ${assets.length} 个文件`);
  console.log(`保存位置：${outDir}`);
  if (cfg.verify) console.log(`SHA256 校验：通过 ${verified}，无校验值（跳过）${unchecked}，失败 ${failures.length}`);
  for (const f of failures) console.error(`  校验失败  ${f}`);
  if (failures.length) process.exitCode = 1;
}

main().catch((e) => {
  console.error("下载失败：", e.message);
  process.exitCode = 1;
});
