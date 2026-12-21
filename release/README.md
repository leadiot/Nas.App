# release 辅助脚本

## download-release-atomgit.mjs — 从 AtomGit 下载最新版本 Release

按 tag 建目录保存 AtomGit Release 产物，支持 HTTP Range 断点续传与 SHA256 校验。与 `download-release-github.mjs`（GitHub 源）互为镜像工具，产物默认落在 `release/downloads/<tag>/`。

公开仓库的 Release 元数据与附件**均可匿名下载**（附件直链与 API 接口都支持 Range 断点续传），不需要 token。只有私有仓库或匿名 API 被限流时才需设置 `ATOMGIT_TOKEN`（旧名 `GITCODE_TOKEN` 兼容）。需要 Node.js 18+，仅用内置模块，无需 `npm install`。

> 匿名请求按 IP 归到 AtomGit 共享账号（限流提示里的 `p_repoRobot`），配额耗尽会返回 `429 The number of times the user invokes this API is too large`。脚本对 429 会按 `Retry-After`（没有则退避 1s / 2s / 4s）重试 3 次，仍失败时给出明确提示：设置个人 `ATOMGIT_TOKEN`（需 `read_api` / `read_repository`）走独立配额，或改用 GitHub / Gitee 镜像源下载同一批产物。

```bash
# 最新版全部产物 → release/downloads/<tag>/（匿名即可）
node release/download-release-atomgit.mjs

# 指定版本 / 只下 Windows 产物 / 只下安装包与签名
node release/download-release-atomgit.mjs --tag v2.0.26 --platform windows
node release/download-release-atomgit.mjs --include setup.exe .sig

# 只读预览
node release/download-release-atomgit.mjs --list --limit 5
node release/download-release-atomgit.mjs --dry-run

# 私有仓库：加 token（只发给 api.atomgit.com，不会带到下载直链）
ATOMGIT_TOKEN=xxx node release/download-release-atomgit.mjs --repo owner/private-repo
```

PowerShell 私有仓库场景：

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
| `--include-source` | 关 | 连 AtomGit 自动生成的源码归档（`type=source`）一起下载，默认跳过 |
| `--no-verify` | 关 | 跳过 SHA256 校验 |
| `--overwrite` | 关 | 已存在也重新下载（默认续传/跳过） |
| `--dry-run` / `--list` | 关 | 只读预览，不写文件 |

### 断点续传与校验

- 每个文件先写 `<文件名>.part`，传输中断保留已下载字节；重跑时带 `Range: bytes=N-` 续传。服务器不支持 Range（返回 200）或返回偏移不匹配时自动从头重下。
- 目标文件已存在、或 `.part` 已完整（大小与 API 一致且 SHA256 匹配）时直接跳过 / 改名收尾，不再请求网络；`--overwrite` 强制重下。
- 校验值优先取同版本 Release 里的 `.sha256` 与 `*.manifest.json`，其次用 AtomGit API 对每个附件返回的 `digest: sha256:...`（可覆盖 `latest.json` 这类没有伴生 `.sha256` 的文件）；两者都没有的才记为「无校验值（跳过）」。
- 自动生成的源码归档（`v2.0.26.zip` 等）不带 size / digest，默认不下载，需要时用 `--include-source`。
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

## download-release-gitee.mjs — 从 Gitee 下载最新版本 Release

与上面的 AtomGit 版用法一致，只是数据源换成 Gitee：按 tag 保存到 `<out>/<tag>/`，默认 `release/downloads/<tag>/`。参数（`--tag` / `--platform` / `--out` / `--include` / `--exclude` / `--retries` / `--overwrite` / `--no-verify` / `--dry-run` / `--list` / `--limit`）完全相同，这里只列差异。

仓库默认 `leadiot/nas.app`，可用 `--repo owner/name` 或 `GITEE_OWNER` / `GITEE_REPO` 覆盖。`GITEE_TOKEN` 可选：公开仓库匿名可读可下；只有私有仓库或 API 限流时才需要（token 只发给 `gitee.com`，不会进下载直链）。

```bash
# 匿名下载最新版全部产物
node release/download-release-gitee.mjs

# 指定版本 / 只下 Windows 产物
node release/download-release-gitee.mjs --tag v2.0.26 --platform windows

# 私有仓库
GITEE_TOKEN=xxx node release/download-release-gitee.mjs --repo owner/private-repo
```

与 AtomGit 版的差异：

- Gitee 的 `release.assets` 不带文件大小，脚本改从 `/releases/{id}/attach_files` 读取完整附件清单（同时天然排除 Gitee 自动追加的源码归档）。
- Gitee API 不返回附件的 `sha256 digest`，校验只能靠 Release 里的 `.sha256` / `*.manifest.json`；`latest.json` 这类没有伴生校验文件的会记为「无校验值（跳过）」。
- **Gitee 的下载直链不支持 Range**：实测带 `Range` 头仍返回 200 全量，没有 `Accept-Ranges`。脚本保留 `.part` + Range 的续传逻辑并在服务端忽略 Range 时自动从头重下，因此在 Gitee 上中断后是重新下载整个文件，已完成的文件仍会跳过。需要真正的字节级续传请用 AtomGit 版。

---

## mirror-gitee.mjs — 把 GitHub Release 批量镜像到 Gitee

GitHub 与 Gitee 的 Release 是两套独立系统：`git push gitee --tags` 只同步代码和 tag，**不会**在 Gitee 生成 Release 页面。本脚本读取 GitHub Release 及其产物，通过 Gitee Open API 创建对应 Release 并上传附件，用于国内用户手动下载加速。

> 客户端固定从 `www.c-nas.net/updates/latest.json` 读清单，与本脚本无关。但清单里的更新包 URL 已按 CI 的镜像目标生成：同步到 AtomGit 时指向 AtomGit 附件直链（新版本默认），纯 Gitee 配置才回退到 c-nas.net；详见 `scripts/gen-latest-json.mjs` 与 `release.yml`。镜像本身仍需按下方步骤手动执行。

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

`latest.json` 的 `platforms` 段给安装版 Tauri updater 用（带 `.sig` 签名）；`portable` 段给免安装版自研更新用（只有 `url + sha256`，校验靠 SHA256），`android` 段给移动端用。三个段共用同一份版本号与更新说明。`-portable.zip` 内已含 `upgrade/upgrade.exe` 替换器，下载脚本按白名单同步该 zip 即可让 portable 用户获得应用内更新；更新时下载的 zip 与解压暂存也放在该 `upgrade/` 目录，重启后自动清理，只保留替换器（勿手动删除）。安装版与便携版由主程序同目录的 `install.info` 标识文件区分（`tauri.release.conf.json` 的 `bundle.resources` 在打包时把 `nsis/install.info` 静态打进 NSIS 安装包，卸载由安装器清理）；`-portable.zip` 不含该文件，手动分发时不要往解压目录里放同名文件，否则会被判成安装版而走 Tauri updater。
