// 把 GitHub Release 及其产物批量镜像到 Gitee Release。
// 用法：GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs [--limit 3] [--tag v2.0.12] [--dry-run]
//                                       [--retain 3]
//
// 前提：代码与 tag 已单独 push 到 Gitee（git push gitee master && git push gitee --tags）；
// 本脚本只负责创建 Release 页面与上传附件——push tag 不会自动生成 Gitee Release。
//
// GITEE_TOKEN：gitee.com → 设置 → 私人令牌，需 projects 权限；不写入仓库。
// GITHUB_TOKEN：可选，仅用于抬高 GitHub API 速率限制（公开仓库也可匿名读取）。
//
// --retain N：可选，删除旧版本的用户上传附件，只保留最近 N 个版本（避免 Gitee 1GB 附件配额被占满）。
//   默认 0 = 不清理（删除不可逆，需显式启用）；建议先 --dry-run --retain N 预览删除清单。
//   本次同步的版本一定保留；Gitee 自动生成的源码包（/archive/refs/tags/）不会被删除。
//
// Gitee 限制：单附件 ≤ 100MB（GVP 200MB），仓库附件总量 ≤ 1GB（推荐 5GB）。
// 超限附件不会被上传，脚本会在末尾给出逐个文件的处理建议。
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import crypto from "node:crypto";
import https from "node:https";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = path.resolve(import.meta.dirname, "..");

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i === -1 ? fallback : process.argv[i + 1];
}
function has(name) {
  return process.argv.includes(`--${name}`);
}

const cfg = {
  gh: arg("gh", "leadiot/Nas.App"),
  gt: arg("gitee", "leadiot/nas.app"),
  branch: arg("branch", "master"),
  limit: Number(arg("limit", "3")),
  retain: Number(arg("retain", "0")),
  tag: arg("tag", ""),
  maxBytes: Number(arg("max-mb", "95")) * 1024 * 1024,
  dryRun: has("dry-run"),
  token: process.env.GITEE_TOKEN || "",
  ghToken: process.env.GITHUB_TOKEN || "",
};

// 与 release.yml 里 softprops/action-gh-release 的 files glob 对齐。
// Gitee 会自动为 Release 追加 source zip/tar.gz，那两个不在 GitHub assets 里，无需处理。
const ALLOW = [
  /\.exe$/i, /\.sig$/i, /\.deb$/i, /\.AppImage$/i, /\.AppImage\.tar\.gz$/i,
  /\.zip$/i, /\.sha256$/i, /\.manifest\.json$/i, /\.apk$/i, /\.aab$/i,
  /^latest\.json$/i, /^readme\.txt$/i,
];

const mb = (bytes) => (bytes / 1024 / 1024).toFixed(1) + "MB";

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
      console.log(`  ${name} [${pct.toFixed(0)}%] ${mb(bytes)}/${mb(total)}`);
    }
  }
  function done() {
    if (tty) process.stdout.write(`\r${" ".repeat(width)}\r`);
  }
  return { tick, done };
}

// 下载 GitHub 产物到内存（带进度），返回 Buffer。
async function fetchAsset(asset) {
  const res = await fetch(asset.browser_download_url, { headers: ghHeaders() });
  if (!res.ok || !res.body) throw new Error(`下载失败 ${asset.name}: ${res.status}`);
  const prog = createProgress(`下载 ${asset.name}`, asset.size);
  const chunks = [];
  let received = 0;
  for await (const chunk of Readable.fromWeb(res.body)) {
    chunks.push(chunk);
    received += chunk.length;
    prog.tick(received);
  }
  prog.done();
  return Buffer.concat(chunks);
}

// 流式 multipart 上传到 Gitee。原生 fetch 不报告上传进度，改用 https.request 逐段写入并统计已发字节。
function uploadAsset(releaseId, asset, buf) {
  return new Promise((resolve, reject) => {
    const boundary = `----NasAppBoundary${crypto.randomBytes(12).toString("hex")}`;
    const head = Buffer.from(
      `--${boundary}\r\nContent-Disposition: form-data; name="access_token"\r\n\r\n${cfg.token}\r\n` +
      `--${boundary}\r\nContent-Disposition: form-data; name="file"; filename="${asset.name}"\r\n` +
      `Content-Type: application/octet-stream\r\n\r\n`,
    );
    const tail = Buffer.from(`\r\n--${boundary}--\r\n`);
    const total = head.length + buf.length + tail.length;
    const prog = createProgress(`上传 ${asset.name}`, buf.length);
    const url = new URL(gitee(`/releases/${releaseId}/attach_files`));
    const req = https.request(url, {
      method: "POST",
      headers: {
        "Content-Type": `multipart/form-data; boundary=${boundary}`,
        "Content-Length": total,
      },
    }, (res) => {
      let body = "";
      res.setEncoding("utf8");
      res.on("data", (c) => { body += c; });
      res.on("end", () => {
        prog.done();
        if (res.statusCode >= 200 && res.statusCode < 300) resolve(body ? JSON.parse(body) : null);
        else {
          const hint = res.statusCode === 401 || res.statusCode === 403
            ? "（GITEE_TOKEN 无 projects 权限或已过期）" : "";
          reject(new Error(`上传失败 ${res.statusCode} ${body.slice(0, 200)}${hint}`));
        }
      });
    });
    req.on("error", (e) => { prog.done(); reject(e); });
    let sent = 0;
    function writePart(part, isFile) {
      return new Promise((ok) => {
        if (req.write(part)) return ok();
        req.once("drain", ok);
      }).then(() => {
        sent += part.length;
        if (isFile) prog.tick(Math.min(sent - head.length, buf.length));
      });
    }
    (async () => {
      try {
        await writePart(head, false);
        // 分块写入文件体，保证大文件也能平滑刷新进度。
        const chunkSize = 256 * 1024;
        for (let i = 0; i < buf.length; i += chunkSize) {
          await writePart(buf.subarray(i, i + chunkSize), true);
        }
        await writePart(tail, false);
        req.end();
      } catch (e) {
        prog.done();
        reject(e);
      }
    })();
  });
}

// Gitee 自动为 Release 追加两个源码包，它们的下载链接走 /archive/refs/tags/；
// 用户上传的附件走 /releases/download/。清理时只删后者，绝不动源码包。
function isUserUploaded(a) {
  const urls = ["download_url", "browser_download_url", "url", "html_url"]
    .map((k) => a[k] || "")
    .join(" ");
  return urls.includes("/releases/download/");
}

// 版本号降序：v2.0.19 > v2.0.3 > v2.0.19-beta.1 归到 v2.0.19 同档；无法解析的排最后。
function versionKey(tag) {
  const m = /^v?(\d+)\.(\d+)\.(\d+)/.exec(tag || "");
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}
function byVersionDesc(a, b) {
  const ka = versionKey(a);
  const kb = versionKey(b);
  if (ka && kb) {
    for (let i = 0; i < 3; i++) if (ka[i] !== kb[i]) return kb[i] - ka[i];
    return 0;
  }
  if (ka) return -1;
  if (kb) return 1;
  return String(b).localeCompare(String(a));
}

// 超限文件的处理建议按产物类型给，避免只丢一句"太大传不了"。
function advice(name) {
  if (/universal\.apk$|\.aab$/i.test(name)) {
    return "universal 包含 4 份原生库，建议只传分 ABI 包（arm64-v8a / armeabi-v7a），universal 留外链";
  }
  if (/\.AppImage(\.tar\.gz)?$/i.test(name)) {
    return "AppImage 自包含运行时，建议 7z 分卷（每卷 <95MB）+ 合并脚本，或只传 .sig 与外链";
  }
  if (/\.exe$/i.test(name)) {
    return "建议分卷压缩，或改用 -portable.zip 体积更小的包";
  }
  return "建议分卷压缩后上传，或改用外链";
}

async function api(url, opt = {}) {
  const res = await fetch(url, opt);
  const text = await res.text();
  if (!res.ok) {
    let hint = "";
    if (res.status === 403 && /rate limit/i.test(text)) {
      hint = "（GitHub 匿名 API 限流，设置 GITHUB_TOKEN 后重试）";
    } else if (res.status === 404 && /api\.github\.com/.test(url)) {
      hint = "（仓库不存在或为私有仓库；私有仓库需设置 GITHUB_TOKEN）";
    } else if (res.status === 403 && /gitee\.com/.test(url)) {
      hint = "（GITEE_TOKEN 无 projects 权限或令牌已过期）";
    }
    throw new Error(`${res.status} ${text.slice(0, 300)}${hint}`);
  }
  return text ? JSON.parse(text) : null;
}

function ghHeaders() {
  const h = { Accept: "application/vnd.github+json", "User-Agent": "nas-app-gitee-mirror" };
  if (cfg.ghToken) h.Authorization = `Bearer ${cfg.ghToken}`;
  return h;
}

const gitee = (p) => `https://gitee.com/api/v5/repos/${cfg.gt}${p}`;
// 公开仓库可匿名只读；传空 access_token= 反而会被 Gitee 判为 401，所以无 token 时不拼该参数。
const tokenQ = () => (cfg.token ? `access_token=${encodeURIComponent(cfg.token)}` : "");
const query = (p) => {
  const q = tokenQ();
  return `${p}${q ? `${p.includes("?") ? "&" : "?"}${q}` : ""}`;
};

async function main() {
  if (!cfg.dryRun && !cfg.token) throw new Error("缺少 GITEE_TOKEN（加 --dry-run 可只预览不上传）");

  // 1. GitHub 侧 release 列表
  const releases = await api(
    `https://api.github.com/repos/${cfg.gh}/releases?per_page=100`,
    { headers: ghHeaders() },
  );
  const picked = cfg.tag ? releases.filter((r) => r.tag_name === cfg.tag) : releases.slice(0, cfg.limit);
  if (!picked.length) {
    console.log("没有匹配的 GitHub Release（检查 --tag / --limit）");
    return;
  }

  // 2. Gitee 侧已有 release，按 tag 幂等复用。
  //    dry-run 默认不查 Gitee（无需 token）；但指定 --retain 时要列出清理预览，必须读真实列表。
  const needGiteeRead = !cfg.dryRun || cfg.retain > 0;
  const existing = needGiteeRead ? await api(gitee(query("/releases?per_page=100"))) : [];
  const byTag = new Map(existing.map((r) => [r.tag_name, r]));

  const report = [];
  let uploaded = 0;
  let uploadedBytes = 0;

  for (const rel of picked) {
    console.log(`\n[${rel.tag_name}] ${rel.name || ""}`);
    let gRel = byTag.get(rel.tag_name);

    if (!cfg.dryRun && !gRel) {
      gRel = await api(gitee("/releases"), {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          access_token: cfg.token,
          tag_name: rel.tag_name,
          name: rel.name || rel.tag_name,
          body: rel.body || "",
          target_commitish: cfg.branch, // Gitee 必填，否则报 target_commitish is missing
          prerelease: false,
        }),
      });
      byTag.set(rel.tag_name, gRel);
      console.log("  已创建 Gitee Release");
    }

    const attached = cfg.dryRun || !gRel
      ? []
      : await api(gitee(query(`/releases/${gRel.id}/attach_files`)));
    const have = new Set(attached.map((a) => a.name));

    for (const asset of rel.assets) {
      if (!ALLOW.some((re) => re.test(asset.name))) {
        console.log(`  忽略（不在白名单）  ${asset.name}`);
        continue;
      }
      if (have.has(asset.name)) {
        console.log(`  跳过（已存在）    ${asset.name}`);
        continue;
      }
      if (asset.size > cfg.maxBytes) {
        report.push({ tag: rel.tag_name, name: asset.name, size: asset.size });
        console.log(`  超限未传          ${asset.name}  ${mb(asset.size)}`);
        continue;
      }
      if (cfg.dryRun) {
        console.log(`  预览上传          ${asset.name}  ${mb(asset.size)}`);
        continue;
      }

      const buf = await fetchAsset(asset);
      await uploadAsset(gRel.id, asset, buf);
      uploaded += 1;
      uploadedBytes += asset.size;
      console.log(`  已上传            ${asset.name}  ${mb(asset.size)}`);
    }
  }

  // 3. 清理旧版本附件：Gitee 仓库附件总量有 1GB 配额，只保留最近 retain 个版本的用户上传附件。
  //    源码包（Gitee 自动生成）不删；本次同步的版本一定保留，避免刚传完就被清掉。
  let cleaned = 0;
  let cleanedBytes = 0;
  if (cfg.retain > 0 && !Number.isNaN(cfg.retain)) {
    const sorted = existing.slice().sort((a, b) => byVersionDesc(a.tag_name, b.tag_name));
    const keep = new Set(sorted.slice(0, cfg.retain).map((r) => r.tag_name));
    for (const rel of picked) keep.add(rel.tag_name);

    console.log(`\n[清理] 保留附件的版本：${[...keep].join(", ")}`);
    for (const gRel of sorted) {
      if (keep.has(gRel.tag_name)) continue;
      const attached = await api(gitee(query(`/releases/${gRel.id}/attach_files`)));
      // 双重保险：既要是用户上传的附件（非源码包），名字又必须命中产物白名单，避免误删无关文件。
      const stale = attached.filter(
        (a) => isUserUploaded(a) && ALLOW.some((re) => re.test(a.name || "")),
      );
      if (!stale.length) continue;
      for (const a of stale) {
        cleaned++;
        cleanedBytes += a.size || 0;
        if (cfg.dryRun) {
          console.log(`  预览删除      ${gRel.tag_name} / ${a.name}  ${mb(a.size || 0)}`);
          continue;
        }
        await api(gitee(`/releases/${gRel.id}/attach_files/${a.id}?${tokenQ()}`), { method: "DELETE" });
        console.log(`  已删除        ${gRel.tag_name} / ${a.name}  ${mb(a.size || 0)}`);
      }
    }
    if (cleaned === 0) console.log("  （没有需要清理的旧附件）");
  }

  console.log("\n=== 汇总 ===");
  console.log(`版本 ${picked.length} 个；上传附件 ${uploaded} 个，共 ${mb(uploadedBytes)}`);
  if (cfg.retain > 0) {
    console.log(`旧附件清理：${cleaned} 个，释放 ${mb(cleanedBytes)}${cfg.dryRun ? "（预览，未实际删除）" : ""}`);
  }
  if (report.length) {
    console.log(`超限 ${report.length} 个（未上传）：`);
    for (const r of report) {
      console.log(`  ${r.tag}  ${r.name}  ${mb(r.size)}`);
      console.log(`    → ${advice(r.name)}`);
    }
  }
  console.log("提示：Gitee 单附件 ≤100MB、仓库附件总量 ≤1GB（推荐项目 5GB）；Release 页还会自动附带 2 个源码包。");
  console.log("提示：自动更新走 www.c-nas.net/updates/ 的 latest.json，本脚本只影响 Release 手动下载。");
}

main().catch((e) => {
  console.error("迁移失败：", e.message);
  process.exitCode = 1;
});
