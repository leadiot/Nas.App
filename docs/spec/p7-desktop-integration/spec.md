# P7 桌面集成规格说明

## 目标

为 `Nas.Desktop` 增加桌面级集成能力：系统托盘、单实例运行、开机自启、自动更新与安装包签名流程。

## 范围与状态

| 能力 | 状态 | 说明 |
| --- | --- | --- |
| 系统托盘 | 实现 | 托盘菜单「显示主界面」「退出」，左键点击恢复窗口 |
| 单实例 | 实现 | 再次启动时聚焦已有窗口 |
| 开机自启 | 实现 | 配置页开关，调用 `tauri-plugin-autostart` |
| 自动更新 | 实现 | `tauri-plugin-updater` + `tauri-plugin-process`，配置页手动检查，启动静默检查 |
| 安装包与签名 | 待发布配置 | 发布配置开启 updater 产物与 NSIS 打包，签名密钥与 Windows 证书由发布环境提供 |

## 实现方案

### 托盘

- `tauri` 启用 `tray-icon` 特性。
- 在 `lib.rs` 的 `setup` 中创建托盘图标（复用应用默认图标）与菜单。
- 「显示主界面」和左键点击：`show` + `unminimize` + `set_focus`。
- 「退出」：调用 `app.exit(0)`。
- 不改变窗口关闭行为，保持默认退出，避免与旧版操作习惯冲突。

### 单实例

- 使用 `tauri-plugin-single-instance`，必须作为第一个注册的插件。
- 第二实例启动时聚焦主窗口。

### 开机自启

- 使用 `tauri-plugin-autostart`，Windows 通过注册表实现。
- 新增命令 `autostart_get`、`autostart_set`，前端配置页增加「开机自动启动」开关。
- 默认不开启，由用户显式勾选。

### 自动更新

- 后端注册 `tauri-plugin-updater` 与 `tauri-plugin-process`，能力文件加入 `updater:default`、`process:allow-restart`。
- 更新源与签名公钥位于 `plugins.updater` 配置：默认配置留空，发布时由 `src-tauri/tauri.release.conf.json` 覆盖。
- 前端 `src/update.js` 封装检查、下载安装与重启；未配置更新源时直接跳过，不发起请求。
- 配置页提供「检查更新」，展示新版本号、下载进度与错误信息。
- 启动后在已配置更新源时静默检查，发现新版本经用户确认后再安装并重启。
- 签名校验由 updater 插件完成；`pubkey` 为空或与签名不匹配时安装失败并提示错误。
- 新增命令 `update_config`，返回当前构建是否配置了更新源，供前端提示。

### 安装包与签名

- 发布构建加载发布配置：`npm run build:release`（等价于 `tauri build --config src-tauri/tauri.release.conf.json`）。
- 更新源：`http://www.c-nas.net/updates/latest.json`，同时配置在主配置与发布配置中。
- 签名公钥已写入 `plugins.updater.pubkey`；重新生成密钥后必须同步更新。
- 更新源当前为 HTTP，发布配置开启了 `dangerousInsecureTransportProtocol` 以允许发布版访问；服务端支持 HTTPS 后应切换为 `https://` 并移除该开关。
- 私钥保存在仓库外，例如 `%APPDATA%\com.scm.nas.desktop\nas-desktop.key`，不得提交到版本库。当前密钥未设置密码，需限制文件访问。
- 构建环境需提供：
  - `TAURI_SIGNING_PRIVATE_KEY`：minisign 私钥路径或内容。
  - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：私钥密码（无密码密钥可省略）。
- 发布配置开启 `bundle.createUpdaterArtifacts`，Windows 目标为 NSIS，产物包含安装包、`.nsis.zip` 与 `.sig`。
- 将安装包、`.nsis.zip`、`.sig` 上传到更新端点目录，并按需维护 `latest.json`：

```json
{
  "version": "0.1.0",
  "notes": "更新说明",
  "pub_date": "2026-11-22T00:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "（.sig 文件内容）",
      "url": "http://www.c-nas.net/updates/Nas.Net_0.1.0_x64-setup.nsis.zip"
    }
  }
}
```

- Windows Authenticode 签名（可选，需证书）：在发布配置的 `bundle.windows` 中增加 `certificateThumbprint`（本机证书指纹）或 `signCommand`（调用 signtool），并配置 `timestampUrl`。没有证书时跳过此项，不影响 updater 签名。
- 私钥、证书与密码只放在发布环境，不写入仓库。

## 验收

- `cargo build`、`cargo test --lib`、`npm run build` 通过。
- 应用启动后托盘图标存在，菜单可显示/退出。
- 重复启动不产生第二个实例，已有窗口被聚焦。
- 配置页可读取并切换开机自启状态。
- 中文界面，无 emoji；未修改 `Nas.Wpf` / `Nas.Net`。
