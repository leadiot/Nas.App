# release 辅助脚本

## download-release-atomgit.mjs — 从 AtomGit 下载最新版本 Release

按 tag 建目录保存 AtomGit Release 产物，支持 HTTP Range 断点续传与 SHA256 校验。与 `download-release-github.mjs`（GitHub 源）互为镜像工具，产物默认落在 `release/downloads/<tag>/`。

前置：AtomGit 附件下载接口强制要求访问令牌，设置环境变量 `ATOMGIT_TOKEN`（旧名 `GITCODE_TOKEN` 兼容）。只读的 `--list` / `--dry-run` 不需要 token。需要 Node.js 18+，仅用内置模块，无需 `npm install`。

```bash
# 最新版全部产物 → release/downloads/<tag>/
ATOMGIT_TOKEN=xxx node release/download-release-atomgit.mjs

# 指定版本 / 只下 Windows 产物 / 只下安装包与签名
ATOMGIT_TOKEN=xxx node release/download-release-atomgit.mjs --tag v2.0.26 --platform windows
ATOMGIT_TOKEN=xxx node release/download-release-atomgit.mjs --include setup.exe .sig

# 只读预览
node release/download-release-atomgit.mjs --list --limit 5
node release/download-release-atomgit.mjs --dry-run
```

PowerShell：

```powershell
$env:ATOMGIT_TOKEN = "xxx"
node release/download-release-atomgit.mjs
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--repo <owner/name>` | `ATOMGIT_OWNER/ATOMGIT_REPO`，否则 `leadiot/Nas.App` | AtomGit 仓库 |
| `--tag <tag>` | 最新正式版 | 指定版本；也可以按 tag 下载历史 Release |
| `--platform <name>` | `all` | `all` / `windows` / `linux` / `android` |
| `--out <dir>` | `release/downloads` | 输出根目录，实际保存到 `<out>/<tag>/` |
| `--include/--exclude <片段...>` | 无 | 按文件名片段筛选，可多个 |
| `--retries <n>` | `3` | 单文件重试次数 |
| `--no-verify` | 关 | 跳过 SHA256 校验 |
| `--overwrite` | 关 | 已存在也重新下载（默认续传/跳过） |
| `--dry-run` / `--list` | 关 | 只读预览，不写文件 |

### 断点续传与校验

- 每个文件先写 `<文件名>.part`，传输中断保留已下载字节；重跑时带 `Range: bytes=N-` 续传。服务器不支持 Range（返回 200）或返回偏移不匹配时自动从头重下。
- 目标文件已存在、或 `.part` 已完整（大小与 API 一致且 SHA256 匹配）时直接跳过 / 改名收尾，不再请求网络；`--overwrite` 强制重下。
- 校验值取同版本 Release 里的 `.sha256` 与 `*.manifest.json`；没有校验值的文件在汇总中记为「无校验值（跳过）」。
- 下载失败按 `--retries` 退避重试（1s / 2s …），全部候选下载地址（API 直链、按文件名、按附件 ID）依次尝试。

输出示例：

```text
Release  v2.0.26  (v2.0.26)
平台筛选 all   输出目录 release/downloads/v2.0.26   待处理 27 个文件，共 179.8 MB
  下载 Nas.App_2.0.26_windows-x86_64-setup.exe [======------] 55% 2.2MB/4.0MB ...
  传输中断（1/3），保留已下载部分：Nas.App_2.0.26_windows-x86_64-setup.exe
  下载 Nas.App_2.0.26_windows-x86_64-setup.exe [==========--] 88% 3.5MB/4.0MB ...

完成：新下载 25，续传 2，跳过 0，共 27 个文件
保存位置：release/downloads/v2.0.26
SHA256 校验：通过 25，无校验值（跳过）2，失败 0
```

---

## mirror-gitee.mjs — 把 GitHub Release 批量镜像到 Gitee

GitHub 与 Gitee 的 Release 是两套独立系统：`git push gitee --tags` 只同步代码和 tag，**不会**在 Gitee 生成 Release 页面。本脚本读取 GitHub Release 及其产物，通过 Gitee Open API 创建对应 Release 并上传附件，用于国内用户手动下载加速。

> 自动更新走 `www.c-nas.net/updates/` 的 `latest.json`，与本脚本无关；镜像到 Gitee 不会让客户端从 Gitee 收到更新。

### 前置准备

1. **同步代码与 tag**（脚本不负责这一步）：

   ```bash
   git push gitee master
   git push gitee --tags
   ```

2. **申请 Gitee 私人令牌**：gitee.com → 设置 → 私人令牌，勾选 `projects` 权限。通过环境变量 `GITEE_TOKEN` 提供，**不要写进仓库**。

3. **（可选）GitHub Token**：公开仓库匿名读取即可，但有限流；私有仓库必须设置 `GITHUB_TOKEN`。两者都不需要特殊 scope，公开仓库用 `GITHUB_TOKEN` 只是为了抬高 API 速率限制。

需要 Node.js 18+（项目用 Node 22），脚本仅用内置模块，无需 `npm install`。

### 用法

```bash
# 先预览：只读，不建 Release、不上传，看清会传什么、哪些超限
GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs --dry-run

# 实际迁移最近 2 个版本
GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs --limit 2

# 只迁指定 tag
GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs --tag v2.0.14

# 私有仓库 / 遇到 GitHub 限流
GITHUB_TOKEN=yyy GITEE_TOKEN=xxx node scripts/mirror-gitee.mjs --limit 2
```

Windows PowerShell 设置环境变量后执行：

```powershell
$env:GITEE_TOKEN = "xxx"
node scripts/mirror-gitee.mjs --dry-run
```

### 参数

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--limit <N>` | `3` | 迁移最近 N 个 Release；按 GitHub 返回顺序 |
| `--tag <tag>` | 无 | 只迁指定 tag（如 `v2.0.14`），优先级高于 `--limit` |
| `--dry-run` | 关 | 只读预览，不创建 Release、不上传附件 |
| `--max-mb <N>` | `95` | 单附件大小上限（MB），留 5MB 余量避开 Gitee 100MB 硬限制 |
| `--branch <name>` | `master` | 创建 Gitee Release 时的 `target_commitish`，必填参数 |
| `--gh <owner/repo>` | `leadiot/Nas.App` | GitHub 仓库 |
| `--gitee <owner/repo>` | `leadiot/nas.app` | Gitee 仓库 |

### 产物范围

只上传白名单内的文件，与 `release.yml` 挂到 GitHub Release 的 glob 对齐：`.exe`、`.sig`、`.deb`、`.AppImage`、`.zip`、`.sha256`、`.manifest.json`、`.apk`、`.aab`、`latest.json`、`readme.txt`（Tauri 2 的 Linux 更新包就是 `.AppImage` 本体 + `.AppImage.sig`，不再有 tar.gz）。Gitee 会自动为每个 Release 追加 `zip` / `tar.gz` 两个源码包，也占仓库附件配额。

### 超限文件怎么处理

Gitee 限制：**单附件 ≤100MB**（GVP 200MB），**仓库附件总容量 ≤1GB**（推荐项目 5GB，GVP 20GB）。

超限文件脚本**不会尝试上传**，而是在末尾按产物类型列出文件名、大小和处理建议：

- `universal.apk` / `.aab`：含 4 份原生库，建议只传分 ABI 包（arm64-v8a / armeabi-v7a 等），universal 留外链。
- `.AppImage`：自包含运行时（同时是更新包本体），建议 7z 分卷（每卷 <95MB）+ 合并脚本，或只传 `.sig` 与外链。
- `.exe`：建议改用 `-portable.zip`，或分卷压缩。

因此不建议一次性迁移全部历史版本——单版本产物累计就可能上百 MB，几个版本会撑爆仓库配额。用 `--limit` 控制批量范围。

### 幂等性

脚本按 `tag_name` 查找已有的 Gitee Release（存在则复用，不重复创建），并按附件名跳过已上传的文件。中断后重跑同一命令只补未传的部分。重复执行安全。

### 输出示例

```text
[v2.0.14] v2.0.14
  已创建 Gitee Release
  已上传            Nas.App_2.0.14_windows-x86_64-setup.exe  30.0MB
  超限未传          Nas.App_2.0.14_android-universal.apk  180.0MB
  已上传            Nas.App_2.0.14_android-arm64-v8a.apk  45.0MB
  跳过（已存在）    latest.json
  忽略（不在白名单）  weird.7z

=== 汇总 ===
版本 1 个；上传附件 5 个，共 75.0MB
超限 2 个（未上传）：
  v2.0.14  Nas.App_2.0.14_android-universal.apk  180.0MB
    → universal 包含 4 份原生库，建议只传分 ABI 包，universal 留外链
```

### 故障排查

| 报错 | 原因与处理 |
| --- | --- |
| `404`（GitHub 侧） | 仓库不存在或为私有仓库，设置 `GITHUB_TOKEN` 后重试；也可用 `--gh` 指定正确仓库 |
| `403 rate limit`（GitHub 侧） | 匿名 API 限流，设置 `GITHUB_TOKEN` |
| `403`（Gitee 侧） | `GITEE_TOKEN` 没有 `projects` 权限或已过期；重新生成令牌 |
| `target_commitish is missing` | 仅在直接调 API 时会出现；脚本已填 `--branch`，正常不用管 |
| Gitee Release 页仍为空 | 确认已先 `git push gitee --tags`；且 tag 对应的 Release 必须由 API 创建 |

---

其它脚本：`pack.ps1`（一键打包，见根 README「打包与发布」）、`gen-latest-json.mjs`（生成自动更新用的 `latest.json`，CI 调用）、`build-android-debug.ps1`（Android 调试包）。
