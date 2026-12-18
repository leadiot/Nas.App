// 从 Gitee Release 下载 Nas.App 的发布产物（默认最新版），按 tag 分目录保存。
// 与 download-release-atomgit.mjs / download-release-github.mjs 为同一套工具。
//
// 用法：node release/download-release-gitee.mjs [选项]
//   --repo <owner/name>       仓库，默认取 GITEE_OWNER / GITEE_REPO，否则 leadiot/nas.app
//   --tag <tag>               指定版本（如 v2.0.26），默认取最新正式版
//   --platform <name>         all（默认）/ windows / linux / android
//   --out <dir>               输出根目录，默认 release/downloads；实际保存到 <out>/<tag>/
//   --include <片段...>       只下文件名含这些片段的产物（可多个）
//   --exclude <片段...>       排除文件名含这些片段的产物（可多个）
//   --no-verify               跳过 SHA256 校验（默认校验）
//   --overwrite              已存在的文件也重新下载（默认续传/跳过）
//   --retries <n>             单文件重试次数，默认 3
//   --dry-run                只列出将要下载的文件，不落盘
//   --list                   列出最近的 Release 版本后退出
//   --limit <n>              --list 时列出多少个版本，默认 5
//
// 环境变量：GITEE_TOKEN 可选。公开仓库可完全匿名下载；私有仓库或 API 限流时才需要。
//
// 断点续传：脚本按 <文件名>.part + Range 头实现续传，并在服务器忽略 Range 时自动整文件重下。
//           注意：Gitee 的附件下载直链（foruda.gitee.com）目前**不支持 Range**（无 Accept-Ranges，
//           带 Range 仍返回 200 全量），所以在 Gitee 上中断后实际是重新下载完整文件，
//           已完成的文件仍会跳过；AtomGit 源支持真正的字节级续传。
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import crypto from "node:crypto";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = path.resolve(import.meta.dirname, "..");
const API_BASE = "https://gitee.com/api/v5";

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i === -1 || !process.argv[i + 1] || process.argv[i + 1].startsWith("--") ? fallback : process.argv[i + 1];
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

const defaultRepo = [
  process.env.GITEE_OWNER || "leadiot",
  process.env.GITEE_REPO || "nas.app",
].join("/");

const cfg = {
  repo: arg("repo", defaultRepo),
  tag: arg("tag", ""),
  platform: arg("platform", "all"),
  out: path.resolve(arg("out", path.join(ROOT, "release/downloads"))),
  includes: many("include"),
  excludes: many("exclude"),
  verify: !has("no-verify"),
  overwrite: has("overwrite"),
  retries: Number(arg("retries", "3")),
  dryRun: has("dry-run"),
  list: has("list"),
  limit: Number(arg("limit", "5")),
  token: arg("token", process.env.GITEE_TOKEN || ""),
};

const PLATFORMS = new Set(["all", "windows", "linux", "android"]);
const ALLOW = [
  /\.exe$/i, /\.sig$/i, /\.deb$/i, /\.AppImage$/i, /\.AppImage\.tar\.gz$/i,
  /\.zip$/i, /\.sha256$/i, /\.manifest\.json$/i, /\.apk$/i, /\.aab$/i,
  /^latest\.json$/i, /^readme\.txt$/i,
];

const mb = (bytes) => (bytes / 1024 / 1024).toFixed(1) + " MB";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const encPath = (s) => String(s).split("/").map(encodeURIComponent).join("/");
const apiBase = () => `${API_BASE}/repos/${encPath(cfg.repo)}`;

let outDir = "";
let downloaded = 0;
let resumed = 0;
let skipped = 0;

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
      if (pct < 100 && now - lastRender < 80) return;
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
      console.log(`  ${name} [${pct.toFixed(0)}%] ${mb(bytes)}/${mb(total || bytes)}`);
    }
  }
  function done() {
    if (tty) process.stdout.write(`\r${" ".repeat(width)}\r`);
  }
  return { tick, done };
}

const platformOfName = (name) => {
  const n = name.toLowerCase();
  if (/_android[-_.]/.test(n)) return "android";
  if (/_windows[-_.]/.test(n)) return "windows";
  if (/_linux[-_.]/.test(n)) return "linux";
  return "shared";
};

function checkArgs() {
  if (!PLATFORMS.has(cfg.platform)) {
    throw new Error(`--platform 只能是 all/windows/linux/android，收到 ${cfg.platform}`);
  }
  if (!cfg.repo.includes("/")) throw new Error(`--repo 格式应为 owner/name，收到 ${cfg.repo}`);
  if (!Number.isFinite(cfg.limit) || cfg.limit < 1) throw new Error("--limit 必须是正整数");
  if (!Number.isFinite(cfg.retries) || cfg.retries < 1) throw new Error("--retries 必须是正整数");
}

function headers(extra = {}) {
  const h = {
    Accept: "application/json",
    "User-Agent": "nas-app-release-downloader-gitee",
    ...extra,
  };
  return h;
}

// Gitee 用 access_token 查询参数鉴权；签名后的 foruda 直链不再带 token。
function withToken(url) {
  if (!cfg.token) return url;
  let u;
  try { u = new URL(url); } catch { return url; }
  if (u.hostname !== "gitee.com") return url;
  if (!u.searchParams.has("access_token")) u.searchParams.set("access_token", cfg.token);
  return u.toString();
}

async function api(url) {
  const res = await fetch(withToken(url), { headers: headers() });
  const text = await res.text();
  if (!res.ok) {
    let hint = "";
    if (res.status === 404) hint = "（仓库不存在/为私有仓库，或该 tag 没有 Release；检查 --repo、--tag 与 GITEE_TOKEN）";
    else if (res.status === 401 || res.status === 403) hint = "（token 无效或权限不足；私有仓库需要 projects 权限）";
    throw new Error(`Gitee API ${res.status} ${text.slice(0, 300)}${hint}`);
  }
  return text ? JSON.parse(text) : null;
}

async function fetchReleases() {
  const listUrl = `${apiBase()}/releases?per_page=100`;
  if (cfg.tag) {
    try {
      return [await api(`${apiBase()}/releases/tags/${encodeURIComponent(cfg.tag)}`)];
    } catch (e) {
      if (!/Gitee API 404/.test(e.message)) throw e;
      const all = await api(listUrl);
      const found = (Array.isArray(all) ? all : []).filter((r) => r.tag_name === cfg.tag);
      if (!found.length) throw new Error(`没有找到 tag 为 ${cfg.tag} 的 Release`);
      return found;
    }
  }
  const all = await api(listUrl);
  if (!Array.isArray(all)) throw new Error("Gitee Release 列表返回格式异常");
  return all;
}

// Gitee 的 release.assets 不含 size，需要从 /releases/{id}/attach_files 拿完整信息。
// 该接口只返回真正上传的附件，恰好排除了 Gitee 自动追加的源码归档。
async function listAssets(release) {
  if (release.id) {
    const data = await api(`${apiBase()}/releases/${release.id}/attach_files?per_page=100`);
    if (Array.isArray(data) && data.length) return data;
  }
  if (Array.isArray(release.assets) && release.assets.length) {
    return release.assets.filter((a) => /\/releases\/download\//.test(a.browser_download_url || ""));
  }
  return [];
}

function wanted(asset) {
  const name = asset.name || "";
  if (!ALLOW.some((re) => re.test(name))) return false;
  const p = platformOfName(name);
  if (cfg.platform !== "all" && p !== "shared" && p !== cfg.platform) return false;
  if (cfg.includes.length && !cfg.includes.some((s) => name.toLowerCase().includes(s.toLowerCase()))) return false;
  if (cfg.excludes.some((s) => name.toLowerCase().includes(s.toLowerCase()))) return false;
  return true;
}

function assetUrls(asset, releaseId) {
  const urls = [];
  if (asset.browser_download_url) urls.push(asset.browser_download_url);
  if (releaseId && asset.id != null) {
    urls.push(`${apiBase()}/releases/${releaseId}/attach_files/${encodeURIComponent(asset.id)}/download`);
  }
  return [...new Set(urls)].map(withToken);
}

function parseSha256(text) {
  const m = text.match(/\b([a-f0-9]{64})\b/i);
  return m ? m[1].toLowerCase() : "";
}

async function sha256File(file) {
  const hash = crypto.createHash("sha256");
  for await (const chunk of fs.createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

class UrlError extends Error {}

async function commitPart(tmp, dest, expectedHash, kind) {
  if (cfg.verify && expectedHash) {
    const got = await sha256File(tmp);
    if (got !== expectedHash) {
      fs.rmSync(tmp, { force: true });
      throw new Error(`${path.basename(dest)} SHA256 校验失败（期望 ${expectedHash.slice(0, 12)}…，实际 ${got.slice(0, 12)}…）`);
    }
  }
  fs.rmSync(dest, { force: true });
  fs.renameSync(tmp, dest);
  if (kind === "resumed") resumed++;
  else downloaded++;
}

async function tryDownload(url, asset, expectedHash) {
  const dest = path.join(outDir, asset.name);
  const tmp = `${dest}.part`;
  const total = Number(asset.size) > 0 ? Number(asset.size) : 0;

  for (let attempt = 1; attempt <= cfg.retries; attempt++) {
    let resumeFrom = !cfg.overwrite && fs.existsSync(tmp) ? fs.statSync(tmp).size : 0;
    if (total && resumeFrom > total) {
      fs.rmSync(tmp, { force: true });
      resumeFrom = 0;
    }

    const h = { Accept: "application/octet-stream", "User-Agent": "nas-app-release-downloader-gitee" };
    if (resumeFrom > 0) h.Range = `bytes=${resumeFrom}-`;

    let res;
    try {
      res = await fetch(url, { headers: h, redirect: "follow" });
    } catch (e) {
      console.log(`  连接失败（${attempt}/${cfg.retries}）${asset.name}：${e.message}`);
      if (attempt < cfg.retries) { await sleep(1000 * attempt); continue; }
      throw e;
    }

    if (res.status === 401 || res.status === 403 || res.status === 404) {
      await res.arrayBuffer().catch(() => {});
      throw new UrlError(`HTTP ${res.status}`);
    }
    if (res.status === 416) {
      await res.arrayBuffer().catch(() => {});
      if (total && fs.existsSync(tmp) && fs.statSync(tmp).size === total) {
        if (!cfg.verify || !expectedHash || (await sha256File(tmp)) === expectedHash) {
          await commitPart(tmp, dest, expectedHash, "resumed");
          return;
        }
      }
      fs.rmSync(tmp, { force: true });
      if (attempt < cfg.retries) continue;
      throw new Error(`${asset.name}：Range 请求无法满足，且本地 .part 不完整`);
    }
    if ((res.status !== 200 && res.status !== 206) || !res.body) {
      await res.arrayBuffer().catch(() => {});
      throw new UrlError(`HTTP ${res.status}`);
    }

    let append = false;
    let expectedTotal = total;
    if (res.status === 206) {
      const cr = res.headers.get("content-range") || "";
      const m = /bytes\s+(\d+)-(\d+)\/(\d+|\*)/i.exec(cr);
      if (m && Number(m[1]) === resumeFrom) {
        append = true;
        if (m[3] !== "*") expectedTotal = Number(m[3]);
      } else {
        resumeFrom = 0;
      }
    } else if (resumeFrom > 0) {
      // Gitee 目前会走这里：忽略 Range，返回 200 全量，改为从头写。
      resumeFrom = 0;
    }

    const contentLength = Number(res.headers.get("content-length") || 0);
    const prog = createProgress(`下载 ${asset.name}`, expectedTotal || (resumeFrom + contentLength));
    let received = resumeFrom;
    const counter = new Transform({
      transform(chunk, _enc, cb) {
        received += chunk.length;
        prog.tick(received);
        cb(null, chunk);
      },
    });

    try {
      await pipeline(Readable.fromWeb(res.body), counter, fs.createWriteStream(tmp, { flags: append ? "a" : "w" }));
    } catch (e) {
      prog.done();
      console.log(`  传输中断（${attempt}/${cfg.retries}），保留已下载部分：${asset.name}`);
      if (attempt < cfg.retries) { await sleep(1000 * attempt); continue; }
      throw e;
    }
    prog.done();

    const size = fs.statSync(tmp).size;
    if (expectedTotal && size !== expectedTotal) {
      console.log(`  大小不符（${size} / ${expectedTotal}），重下：${asset.name}`);
      fs.rmSync(tmp, { force: true });
      if (attempt < cfg.retries) continue;
      throw new Error(`${asset.name} 大小不符：期望 ${expectedTotal}，实际 ${size}`);
    }
    if (cfg.verify && expectedHash) {
      const got = await sha256File(tmp);
      if (got !== expectedHash) {
        console.log(`  校验失败，丢弃重下：${asset.name}`);
        fs.rmSync(tmp, { force: true });
        if (attempt < cfg.retries) continue;
        throw new Error(`${asset.name} SHA256 校验失败`);
      }
    }
    await commitPart(tmp, dest, expectedHash, append || resumeFrom > 0 ? "resumed" : "fresh");
    return;
  }
}

async function downloadOne(asset, expectedHash, releaseId) {
  const dest = path.join(outDir, asset.name);
  const tmp = `${dest}.part`;
  const total = Number(asset.size) > 0 ? Number(asset.size) : 0;

  if (!cfg.overwrite) {
    for (const [file, kind] of [[dest, "skip"], [tmp, "resumed"]]) {
      if (!fs.existsSync(file)) continue;
      if (total && fs.statSync(file).size !== total) continue;
      if (cfg.verify && expectedHash && (await sha256File(file)) !== expectedHash) continue;
      if (kind === "skip") skipped++;
      else {
        fs.rmSync(dest, { force: true });
        fs.renameSync(tmp, dest);
        resumed++;
      }
      return;
    }
  } else {
    fs.rmSync(tmp, { force: true });
  }

  const urls = assetUrls(asset, releaseId);
  if (!urls.length) throw new Error(`${asset.name} 没有可用的下载地址`);
  let lastErr;
  for (const url of urls) {
    try {
      await tryDownload(url, asset, expectedHash);
      return;
    } catch (e) {
      lastErr = e;
      if (!(e instanceof UrlError)) throw e;
    }
  }
  throw lastErr || new Error(`${asset.name} 下载失败`);
}

async function main() {
  checkArgs();
  const releases = await fetchReleases();
  if (cfg.list) {
    const show = releases.slice(0, cfg.limit);
    console.log(`${cfg.repo} 的 Gitee Release（显示 ${show.length}/${releases.length}）：`);
    for (const r of show) {
      const date = (r.created_at || "").slice(0, 10);
      console.log(`  ${(r.tag_name || "").padEnd(14)} ${date.padEnd(12)} ${r.name || ""}`);
    }
    return;
  }

  const release = cfg.tag ? releases[0] : (releases.find((r) => !r.prerelease) || releases[0]);
  if (!release) throw new Error("没有找到任何 Release（检查 --tag / --repo）");
  const tag = release.tag_name;
  const allAssets = await listAssets(release);
  const assets = allAssets.filter(wanted);
  if (!assets.length) throw new Error(`Release ${tag} 中没有匹配的产物（检查 --platform / --include）`);

  outDir = path.join(cfg.out, tag);
  const totalBytes = assets.reduce((n, a) => n + (Number(a.size) || 0), 0);
  console.log(cfg.token ? "已启用 token 鉴权" : "匿名模式：公开仓库可直接下载（私有仓库请设置 GITEE_TOKEN）");
  console.log("提示：Gitee 下载直链不支持 Range，中断后会重新下载完整文件；已完成的文件会跳过。");
  console.log(`Release  ${release.name || tag}  (${tag})`);
  console.log(`平台筛选 ${cfg.platform}   输出目录 ${outDir}   待处理 ${assets.length} 个文件，共 ${mb(totalBytes)}`);

  if (cfg.dryRun) {
    for (const a of assets) console.log(`  ${platformOfName(a.name).padEnd(8)} ${a.name}  ${mb(Number(a.size) || 0)}`);
    return;
  }

  fs.mkdirSync(outDir, { recursive: true });

  const meta = assets.filter((a) => /\.sha256$|\.manifest\.json$/i.test(a.name));
  const payload = assets.filter((a) => !meta.includes(a));
  const expected = new Map();
  for (const asset of meta) {
    await downloadOne(asset, undefined, release.id);
    const f = path.join(outDir, asset.name);
    if (/\.sha256$/i.test(asset.name)) {
      const hash = parseSha256(fs.readFileSync(f, "utf8"));
      if (hash) expected.set(asset.name.replace(/\.sha256$/i, ""), hash);
    } else {
      try {
        const doc = JSON.parse(fs.readFileSync(f, "utf8"));
        for (const item of doc.artifacts || []) {
          if (item.name && /^[a-f0-9]{64}$/i.test(item.sha256 || "")) {
            expected.set(item.name, item.sha256.toLowerCase());
          }
        }
      } catch { /* 清单损坏不影响主流程，继续用 .sha256 */ }
    }
  }

  for (const asset of payload) {
    await downloadOne(asset, expected.get(asset.name), release.id);
  }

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

  console.log(`\n完成：新下载 ${downloaded}，续传 ${resumed}，跳过 ${skipped}，共 ${assets.length} 个文件`);
  console.log(`保存位置：${outDir}`);
  if (cfg.verify) console.log(`SHA256 校验：通过 ${verified}，无校验值（跳过）${unchecked}，失败 ${failures.length}`);
  for (const f of failures) console.error(`  校验失败  ${f}`);
  if (failures.length) process.exitCode = 1;
}

main().catch((e) => {
  console.error("下载失败：", e.message);
  process.exitCode = 1;
});
