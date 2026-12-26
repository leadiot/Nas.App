# 国内安卓应用市场上架指引

> 适用：Nas.App（应用名「松果」，包名 `com.scm.nas`）Android 端。
> 本文只覆盖**国内安卓应用商店**；桌面端更新链路见 `AGENTS.md`，Android 自更新见 `release/README.md`。

**结论前置**：国内应用商店没有统一的发布 API，注册开发者账号、实名认证、提交软著与备案、响应审核意见都必须由人完成，无法全自动。本项目能自动化的是**出签名包**与**上架前合规自检**，对应 `release.yml` 和 `scripts/check-store-readiness.py`。

## 1. 渠道入口

| 类别 | 市场 | 开发者平台 | 特点 |
|---|---|---|---|
| 厂商系 | 华为应用市场 | https://developer.huawei.com/consumer/cn/ | AppGallery Connect；需免责函，资料要求最严之一 |
| 厂商系 | 小米应用商店 | https://dev.mi.com/console/appservice/ | 企业实名走小米支付绑卡；名称须与软著一致 |
| 厂商系 | OPPO 软件商店 | https://open.oppomobile.com/ | **仅企业账号**；需软著、免责函，还需上传同签名空包做开发者身份验证（须电脑浏览器） |
| 厂商系 | vivo 应用商店 | https://dev.vivo.com.cn/ | 需软著，资质不要作假 |
| 厂商系 | 荣耀应用市场 | https://developer.honor.com/home | 上架文档 https://developer.honor.com/cn/doc/guides/100884；后台填 APP 备案主体统一社会信用代码 |
| 第三方 | 腾讯应用宝 | https://open.tencent.com/ | 旧 `open.qq.com` 已迁；开发者 QQ 一经注册不可变更；软著或 ICP 备案截图 + 其他市场后台截图 |
| 第三方 | 360 手机助手 | http://dev.360.cn/ | 需 360 保证函；上架前要求加固 |
| 第三方 | 百度手机助手 | http://app.baidu.com/ | 含 91 助手 / 安卓市场，一次提交三平台同步；需百度保证函 |
| 第三方 | 阿里应用分发 | http://open.uc.cn/ | 整合豌豆荚 / PP 助手 / UC / 九游；支付宝扫码实名 |
| 长尾 | 魅族 | http://open.flyme.cn/ | 需免责函 |
| 长尾 | 三星中国区 | http://support-cn.samsung.com/App/DeveloperChina/Home/Index | 选「中国开发者」类型 |
| 长尾 | 联想乐商店 | http://open.lenovo.com/ | 需免责函 |

优先投厂商系 5 家 + 应用宝，覆盖绝大多数国内安卓用户；其余按推广需求补。

## 2. 上架前置材料（人工办理）

| 材料 | 说明 |
|---|---|
| 软件著作权登记证书 | 几乎所有主流市场硬门槛，办理约 1–2 周，**最先启动**；证书上的应用名须与提交名称一致 |
| 企业营业执照 + 法人/负责人实名 | 建议用法人或公司邮箱/手机号注册（应用宝用 QQ 号），避免员工离职后账号失控；认证约 2–3 个工作日 |
| 工信部 APP 备案 + 域名 ICP 备案 | 2023 年起强制；开发者后台需填备案主体统一社会信用代码，域名备案主体最好与开发者一致 |
| 各渠道免责函 / 保证函 | 华为、OPPO、360、百度、阿里、魅族、联想各有模板，需公司盖章；软著主体与开发者主体不一致时还要关系证明 |
| 应用图标、截图 | 规格见第 5 节 |
| 隐私政策 URL | 本项目为 `http://www.c-nas.net/privacy.html`（`src/links.js`），包内正文在 `public/privacy.html` |
| 测试账号 | 有登录/绑定功能时必填，供审核员走通流程 |
| 应用介绍、关键词、版本说明 | 200 字内，遵守广告法 |

## 3. 出包流程（已自动化）

1. `src-tauri/tauri.conf.json` 的 `version` 改为 `x.y.z`，推送同名 `vX.Y.Z` tag（两者必须相等，否则 workflow 第一步失败）。
2. `.github/workflows/release.yml` 的 `android` job 在 `ubuntu-latest` 上执行：
   - `npm run tauri -- android build --ci --apk --aab` → universal APK + AAB
   - `npm run tauri -- android build --ci --apk --split-per-abi --target aarch64` → arm64 专用 APK
   - 三个 `ANDROID_KEY_*` secrets 生成 `keystore.properties`，产物落在 `release/android/` 并挂到 GitHub Release 与 AtomGit/Gitee 镜像。
3. 产物命名：`Nas.App_<版本>_android-<abi>.apk` 与 `Nas.App_<版本>_android-universal.aab`。

**提交时只传 APK**，AAB 是 Google Play 用的，国内商店基本不收。建议优先用 **universal APK**（其余 ABI 由它兜底），或按渠道提交 arm64 专用包以减小体积。

注意：

- `src-tauri/gen/android/app/tauri.properties` 是 Tauri 自动生成文件，`tauri android build` 会用 `tauri.conf.json` 覆盖它；仓库里的副本可能落后，**必须以构建产物为准**复核 `versionName` / `versionCode`。
- 现有 `versionCode` 编码规则由 `2.2.43 ↔ 2002043` 推得：`major*1000000 + minor*1000 + patch`。每次上架必须严格大于该渠道上一版本，且所有渠道使用同一个值。
- 上架包与后续自更新包必须是**同一把签名密钥**（`ANDROID_KEY_BASE64` 等），换密钥会导致无法覆盖安装。记录证书 SHA-256 指纹，与各渠道后台登记值比对。

## 4. 上架前合规自检

```bash
python3 scripts/check-store-readiness.py                  # 只读自检
python3 scripts/check-store-readiness.py --strict        # WARN 也返回非 0
python3 scripts/check-store-readiness.py --json          # 机器可读，便于接 CI
python3 scripts/check-store-readiness.py --apk release/android/Nas.App_2.2.46_android-universal.apk
```

`--apk` 会用 `aapt dump badging` 与 `apksigner verify --print-certs` 复核产物；需把 `$ANDROID_HOME/build-tools/<版本>` 加入 `PATH`，工具不存在时自动跳过。

检查分组：A 版本与包名、B 签名、C 权限与隐私政策、D 资源、E 待人工准备清单、F APK 产物复核。分级含义：`PASS` 已满足、`WARN` 需人工确认或准备说明材料、`FAIL` 必须修复、`INFO` 仅提示（含仓库外材料清单）。退出码：有 `FAIL` 返回 2，`--strict` 下有 `WARN` 返回 1，否则 0。

### 当前自检结果（2026-12-27，版本 2.2.48）

`PASS 13 / WARN 6 / FAIL 0 / 待人工准备 10`。已确认无误的：包名三处一致（`com.scm.nas`）、release 签名配置与 CI 密钥注入齐全、隐私政策 6 个必备章节齐全、首启同意弹窗已实现、MAC 采集与政策明示一致、无未集成 SDK 虚假公示、SDK 链接无已知 404、图标资源存在、应用名「松果」可解析。

**权限与隐私政策已对齐（原 FAIL 已修复）**

`public/privacy.html` 第三章权限表格现与 `AndroidManifest.xml` 的 20 个权限逐条对应（3.1 必需 11 项、3.2 可选 9 项）；本地 `dist/privacy.html` 已同步（`dist/` 为构建产物、不入库，构建时自动从 `public/` 复制）：

- 补上原先缺失的 `REQUEST_INSTALL_PACKAGES`、`READ_MEDIA_IMAGES`、`READ_MEDIA_VIDEO`、`READ_MEDIA_VISUAL_USER_SELECTED`，以及 `FOREGROUND_SERVICE_MEDIA_PLAYBACK`、`RECEIVE_BOOT_COMPLETED`、`WRITE_CONTACTS`、`WRITE_SMS`
- 用途说明写明「仅用于用户主动配置的同步/相册备份目录、数据只传到用户自有 NAS、应用内更新需用户在系统界面确认」
- 清掉 6 个 Manifest 未申请的历史遗留权限（`ACCESS_WIFI_STATE`、`CHANGE_WIFI_STATE`、`READ_CALL_LOG`、蓝牙系列），避免「公示与实际不符」

**线上正文仍需同步**：`src/links.js` 指向 `www.c-nas.net/privacy.html`，部署站点上的文件需人工更新为同一版本（必须与 `public/privacy.html` 逐字一致，审核员打开的是线上 URL，行为检测跑的是包内 URL）。

### 场景 6 专项整改（违规收集个人信息 / SDK 链接错误）

审核意见：明示 SDK 规则但未清晰明示 MAC 地址、软件安装列表的目的方式范围；OkHttp 隐私政策链接 `https://square.github.io/okhttp` 无法跳转或错误。

**根因与已改代码**（`public/privacy.html`、`scripts/check-store-readiness.py`，新增 C9/C10/C11 自检）：

1. `src-tauri/src/platform.rs::mac_address()` 通过 `mac_address` crate 读取第一块网卡 MAC，随 `api/session.rs::bind()` 的 `POST /Terminal/Bind` 上传；而旧政策却声明「ANDROID_ID」「不读取 MAC 地址」，**与实际行为完全相反**。现已在 2.1 如实明示 MAC 的目的（终端绑定与设备识别）、方式/范围（点击「开始绑定」时读取一次，仅本应用进程内缓存，仅传至用户自有 NAS，不上传第三方）、时机与接收方；2.2/2.3 与第四章同步消除矛盾表述，并删去并未采集的 ANDROID_ID、通话记录、Bugly 崩溃日志声明。
2. 明确收集主体边界：MAC 是本应用自身在绑定场景读取，第三方 SDK 均不收集 MAC、不枚举软件安装列表；`UpdaterPlugin.kt` 仅调用 `getPackageInfo(activity.packageName, ...)` 读本应用自身签名用于更新包校验，不获取已安装应用列表。
3. OkHttp / Okio 的链接由会重定向的 `https://squareup.com/legal/privacy` 改为实测 HTTP 200 的最终地址 `https://squareup.com/us/en/legal/general/privacy`；举证链接 `https://square.github.io/okhttp` 实测 HTTP 404。

**必须人工完成的联动项**（否则复测仍会判同一问题）：

- 把新版 `public/privacy.html` 部署到 `http://www.c-nas.net/privacy.html`，并同步 `dist/privacy.html`（构建自动复制）。
- 在**全国 SDK 管理服务平台**及各渠道后台的第三方 SDK 清单中，把 OkHttp（以及 Okio）登记的隐私政策链接同步改为上述可访问地址；平台登记与 App 内公示不一致同样会被判「链接错误」。
- 政策中其余 `github.com` / `developer.android.com` 链接在国内网络下常超时，若复测报链接不可达，需一并替换为可访问的官方地址或向审核方说明；同时核对平台登记链接。
- 若检测机构坚持报「软件安装列表」，需向其索取调用栈/所属 SDK 包名，并确认送审 APK 确由本仓库当前代码构建（旧包若含 Bugly 等 SDK 会读取应用列表，与本仓库源码不符）。
- 若希望从根上消除 MAC 采集风险，需先与服务端确认 `/Terminal/Bind` 的 `mac` 字段能否弃用或改用服务端生成的终端标识，再移除 `platform.rs` 的 `mac_address()` 调用并同步修改政策。

**需确认或准备说明材料（WARN，均为策略性事项，非代码缺陷）**

| 项 | 说明 |
|---|---|
| `A2` | `tauri.properties.versionName=2.2.43` 落后于 `2.2.46`，构建时会覆盖，以产物为准复核 |
| `A6` | release 放行明文流量（`usesCleartextTraffic=true`），因私有 NAS 常为局域网 IP/自签证书；需在审核说明中写清用途 |
| `C4` | 隐私政策链接为 `http://`，部分渠道要求 https；确认站点支持后改 `src/links.js` 并同步 `network_security_config.xml` |
| `C5` | 仓库内无 APP/ICP 备案号，通常填在开发者后台；若正文要求公示需补写 |
| `C6` | 存在应用内自更新（`c-nas.net/updates/latest.json` 下载 APK 安装），**华为/小米/OPPO 等对此审核较严**：常见做法是上架版改为跳转商店详情页，或只检测提示、不静默下载 |
| `C7` | 申请 `MANAGE_EXTERNAL_STORAGE`，已在权限用途说明中写清仅用于用户主动配置的同步目录；提交时仍需随审核说明附上用途描述 |

`A5` 提示 `compileSdk/targetSdk=37`、`minSdk=24`，提交前确认各渠道当期最低 `targetSdk` 要求。

## 5. 各渠道素材规格

以下为公开资料整理，**以各开发者后台当期要求为准**。

| 渠道 | 图标 | 截图 |
|---|---|---|
| 华为 | 216×216 | 最少 3 张，JPG/JPEG/PNG，建议 800×450（16:9），单张 ≤2M |
| OPPO | 512×512，<1M | 3–5 张，JPG/PNG，1080×1920，单张 ≤1M；去掉状态栏通知图标，不得用其他品牌手机作边框 |
| 小米 | 512×512 | 按后台要求 |
| 应用宝 | 16×16（≤20K）/ 512×512（≤200K），**直角**图标 | 不小于 320×480，推荐 480×800，单张 ≤1M |
| 三星 | 512×512，<1024KB | 最小 320、最大 3840，2:1 比例，4–8 张 |

通用：准备 16/216/256/512 全套 PNG 图标；截图不得出现 iOS 元素，4–5 张；应用介绍 200 字内，关键词用于 ASO。

## 6. 常见驳回原因

1. 软著、安装后应用名、提交名称三者不一致（应用宝/小米/华为尤其严格）。
2. 敏感权限未在隐私政策或权限用途说明中明示；公示的权限与实际申请不符。
3. 隐私政策链接打不开、与包内正文不一致，或首启/登录/设置三处缺少展示入口。
4. 应用内下载安装 APK（自更新），见 `C6`。
5. 缺测试账号、免责函/保证函、APP 备案信息。
6. 特殊行业（新闻、金融、直播等）需额外资质或授权。
7. 应用宝、360 要求加固后再上传；加固后务必用云真机复测（曾出现渠道号乱码、兼容性异常）。
8. 首次提交的应用不要随便删除，否则再提交会触发「应用认领」流程。

## 7. 建议顺序

并行启动软著与 APP 备案（周期最长）→ 注册并认证各渠道开发者账号（2–3 工作日）→ 跑 `check-store-readiness.py` 并整改 `FAIL` → 推 tag 出签名包 → 用 `--apk` 复核产物 → 先投应用宝/360/百度（第三方对 App 类型限制较小），再投厂商系 → 按审核反馈补材料，一般 1–5 个工作日出结果。

每个渠道单独上传，注意打渠道 ID 便于统计；审核期间关注开发者后台与邮箱/短信。
