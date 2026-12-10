// 把 GitHub Release 及其产物批量镜像到 Gitee Release。
// 用法：GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs [--limit 3] [--tag v2.0.12] [--dry-run]
//
// 前提：代码与 tag 已单独 push 到 Gitee（git push gitee master && git push gitee --tags）；
// 本脚本只负责创建 Release 页面与上传附件——push tag 不会自动生成 Gitee Release。
//
// GITEE_TOKEN：gitee.com → 设置 → 私人令牌，需 projects 权限；不写入仓库。
// GITHUB_TOKEN：可选，仅用于抬高 GitHub API 速率限制（公开仓库也可匿名读取）。
//
// Gitee 限制：单附件 ≤ 100MB（GVP 200MB），仓库附件总量 ≤ 1GB（推荐 5GB）。
// 超限附件不会被上传，脚本会在末尾给出逐个文件的处理建议。
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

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
const tokenQ = () => `access_token=${encodeURIComponent(cfg.token)}`;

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

  // 2. Gitee 侧已有 release，按 tag 幂等复用
  const existing = cfg.dryRun ? [] : await api(gitee(`/releases?${tokenQ()}&per_page=100`));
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
      : await api(gitee(`/releases/${gRel.id}/attach_files?${tokenQ()}`));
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

      const res = await fetch(asset.browser_download_url, { headers: ghHeaders() });
      if (!res.ok) throw new Error(`下载失败 ${asset.name}: ${res.status}`);
      const buf = Buffer.from(await res.arrayBuffer());
      const form = new FormData();
      form.set("access_token", cfg.token);
      form.set("file", new Blob([buf]), asset.name);
      await api(gitee(`/releases/${gRel.id}/attach_files`), { method: "POST", body: form });
      uploaded += 1;
      uploadedBytes += asset.size;
      console.log(`  已上传            ${asset.name}  ${mb(asset.size)}`);
    }
  }

  console.log("\n=== 汇总 ===");
  console.log(`版本 ${picked.length} 个；上传附件 ${uploaded} 个，共 ${mb(uploadedBytes)}`);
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
