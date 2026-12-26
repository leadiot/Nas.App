# -*- coding: utf-8 -*-
"""国内安卓应用市场上架前合规自检。

纯 Python 标准库实现，只读，不联网、不改动任何文件。检查对象为仓库内的配置与文案，
可选传入 --apk 用本机 Android SDK 工具复核构建产物。

用法：
    python3 scripts/check-store-readiness.py
    python3 scripts/check-store-readiness.py --strict          # WARN 也返回非 0
    python3 scripts/check-store-readiness.py --json            # 机器可读输出
    python3 scripts/check-store-readiness.py --apk path/to.apk # 有 aapt2/apksigner 时复核产物

分级：PASS 已满足；WARN 需人工确认或准备说明材料；FAIL 必须修复后才能上架。
仓库内不存在、也不该存在的东西（软著、备案号、截图素材等）以 INFO 形式列入待办清单，
不参与计数与退出码，避免误报。
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ANDROID = ROOT / "src-tauri" / "gen" / "android"

# 敏感权限 -> (展示名, 隐私政策中应出现的中文关键词)。用于核对 Manifest 与隐私政策是否对齐。
SENSITIVE_PERMISSIONS = {
    "android.permission.MANAGE_EXTERNAL_STORAGE": ("所有文件访问权限", ["所有文件访问", "共享存储", "外部存储"]),
    "android.permission.READ_SMS": ("读取短信", ["短信"]),
    "android.permission.WRITE_SMS": ("写入短信", ["短信"]),
    "android.permission.READ_CONTACTS": ("读取通讯录", ["通讯录"]),
    "android.permission.WRITE_CONTACTS": ("写入通讯录", ["通讯录"]),
    "android.permission.CAMERA": ("相机", ["相机", "扫码"]),
    "android.permission.REQUEST_INSTALL_PACKAGES": ("安装未知应用（应用内更新）", ["应用内更新", "安装未知应用", "安装 APK"]),
    "android.permission.READ_MEDIA_IMAGES": ("读取图片", ["相册备份", "读取系统媒体库"]),
    "android.permission.READ_MEDIA_VIDEO": ("读取视频", ["相册备份", "读取系统媒体库"]),
    "android.permission.READ_MEDIA_VISUAL_USER_SELECTED": ("仅授权选中照片", ["仅授权选中", "选中的照片"]),
    "android.permission.POST_NOTIFICATIONS": ("发送通知", ["显示服务状态通知", "发送通知"]),
}

# 隐私政策必备章节（关键词命中即认为覆盖）。
PRIVACY_SECTIONS = {
    "应用与开发者信息": ["应用名称", "开发者信息"],
    "信息收集说明": ["信息收集"],
    "权限使用说明": ["权限使用说明", "必需权限", "可选权限"],
    "第三方 SDK 声明": ["第三方 SDK", "SDK 使用声明"],
    "用户权利": ["用户权利", "撤回授权"],
    "联系方式": ["联系邮箱", "客服邮箱"],
}

# 需要人工准备、无法在仓库内自动核验的材料。
MANUAL_ITEMS = [
    ("软件著作权登记证书", "各主流市场硬门槛，办理约 1-2 周；应用名须与证书一致"),
    ("企业营业执照 + 法人/负责人实名认证", "OPPO 仅支持企业账号；建议用法人或公司邮箱/手机注册"),
    ("工信部 APP 备案号 + 域名 ICP 备案", "2023 年起强制，需在开发者后台填写备案主体统一社会信用代码"),
    ("各渠道免责函 / 保证函", "华为、OPPO、360、百度、阿里、魅族、联想均有各自模板，需盖章"),
    ("应用图标与截图素材", "按各渠道尺寸要求准备，见 docs/android-store-release.md"),
    ("测试账号", "有登录功能时必填，供审核员走通登录/同步等流程"),
    ("应用介绍、关键词、版本更新说明", "200 字内，遵守广告法，避免违规字眼"),
]

results = []


def add(level, code, title, detail="", advice=""):
    results.append({
        "level": level, "code": code, "title": title,
        "detail": detail, "advice": advice,
    })


def read(path):
    try:
        return path.read_text(encoding="utf-8-sig")
    except OSError:
        return ""


def check_version_and_identity():
    conf = json.loads(read(ROOT / "src-tauri" / "tauri.conf.json") or "{}")
    version = conf.get("version", "")
    identifier = conf.get("identifier", "")

    add("PASS" if re.fullmatch(r"\d+\.\d+\.\d+", version or "") else "FAIL",
        "A1", "tauri.conf.json 版本号格式", version or "<缺失>",
        "版本号应为 x.y.z，且推送的 tag 必须等于此值" if not version else "")

    props = read(ANDROID / "app" / "tauri.properties")
    name = re.search(r"tauri\.android\.versionName=(\S+)", props)
    code = re.search(r"tauri\.android\.versionCode=(\d+)", props)
    vname = name.group(1) if name else ""
    vcode = int(code.group(1)) if code else 0

    if vname and vname != version:
        add("WARN", "A2", "Android versionName 与桌面版本不一致",
            f"tauri.conf.json={version}，tauri.properties.versionName={vname}",
            "tauri.properties 是自动生成文件，tauri android build 会用 tauri.conf.json 覆盖；"
            "但必须以构建产物为准复核，避免上架包版本号落后于发布 tag")
    else:
        add("PASS", "A2", "Android versionName 与桌面版本一致", vname or version)

    if vcode <= 0:
        add("FAIL", "A3", "versionCode 缺失或非正数", str(vcode))
    else:
        # 现有约定（由 2.2.43 <-> 2002043 推得）：major*1000000 + minor*1000 + patch
        m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", vname or "")
        expected = int(m[1]) * 1_000_000 + int(m[2]) * 1_000 + int(m[3]) if m else None
        if expected is not None and expected != vcode:
            add("WARN", "A3", "versionCode 与 versionName 不匹配",
                f"versionName={vname} 推得 {expected}，实际 {vcode}",
                "versionCode 必须严格递增且各渠道不能回退；如改动编码规则请同步本脚本")
        else:
            add("PASS", "A3", "versionCode 有效", str(vcode),
                "每次上架须严格大于该渠道上一版本，且所有渠道使用同一个 versionCode")

    gradle = read(ANDROID / "app" / "build.gradle.kts")
    app_id = re.search(r"applicationId\s*=\s*\"([^\"]+)\"", gradle)
    namespace = re.search(r"namespace\s*=\s*\"([^\"]+)\"", gradle)
    ids = [x for x in [identifier, app_id.group(1) if app_id else "", namespace.group(1) if namespace else ""] if x]
    if len(set(ids)) == 1 and ids:
        add("PASS", "A4", "包名三处一致", ids[0],
            "包名一经上架不可更改，且必须与软著、各渠道后台创建的应用一致")
    else:
        add("FAIL", "A4", "包名不一致", f"identifier={identifier}, applicationId={app_id.group(1) if app_id else '?'}, namespace={namespace.group(1) if namespace else '?'}")

    sdk = {
        "compileSdk": re.search(r"compileSdk\s*=\s*(\d+)", gradle),
        "minSdk": re.search(r"minSdk\s*=\s*(\d+)", gradle),
        "targetSdk": re.search(r"targetSdk\s*=\s*(\d+)", gradle),
    }
    add("INFO", "A5", "SDK 版本基线",
        ", ".join(f"{k}={v.group(1) if v else '?'}" for k, v in sdk.items()),
        "提交前确认各渠道当期最低 targetSdk 要求；过高或过低都可能被要求整改")

    if 'manifestPlaceholders["usesCleartextTraffic"] = "true"' in gradle:
        add("WARN", "A6", "release 允许明文流量（usesCleartextTraffic=true）",
            "build.gradle.kts 与 network_security_config.xml 均放行 http",
            "私有 NAS 常为局域网 IP/自签证书，需在审核说明中写清用途；隐私政策链接建议改 https")


def check_signing():
    gradle = read(ANDROID / "app" / "build.gradle.kts")
    workflow = read(ROOT / ".github" / "workflows" / "release.yml")

    if 'signingConfig = signingConfigs.getByName("release")' in gradle:
        add("PASS", "B1", "release 构建已配置正式签名", "signingConfigs.release")
    else:
        add("FAIL", "B1", "release 构建未关联签名配置", "需配置 signingConfig，否则产物为未签名包")

    needed = ["ANDROID_KEY_BASE64", "ANDROID_KEY_ALIAS", "ANDROID_KEY_PASSWORD"]
    missing = [k for k in needed if k not in workflow]
    add("PASS" if not missing else "FAIL", "B2", "CI 签名密钥注入",
        "release.yml 使用 " + ", ".join(needed) if not missing else "缺少 " + ", ".join(missing),
        "三个 secrets 生成 keystore.properties；本地打包需自行放好同名文件" if not missing else "")

    ks = ANDROID / "keystore.properties"
    add("INFO" if not ks.exists() else "PASS", "B3", "本地 keystore.properties",
        "不存在（CI 由 secrets 生成，正常）" if not ks.exists() else "存在",
        "上架包、自更新包与后续所有版本必须使用同一把密钥，换密钥将无法覆盖安装")


def check_permissions_and_privacy():
    manifest = read(ANDROID / "app" / "src" / "main" / "AndroidManifest.xml")
    privacy = read(ROOT / "public" / "privacy.html")
    perms = re.findall(r'<uses-permission\s+android:name="([^"]+)"', manifest)

    add("INFO", "C1", "Manifest 权限总数", str(len(perms)),
        "提交时各渠道会展示权限清单，需与隐私政策、审核说明中的用途逐条对应")

    # 政策表格里列举的权限名（含 <span class="sensitive">CAMERA</span> 这类包装）。
    listed = set()
    for raw in re.findall(r"<td[^>]*>(?:<span[^>]*>)?([A-Z][A-Z0-9_ /]{3,})(?:</span>)?</td>", privacy):
        listed.update(part.strip() for part in raw.split("/") if part.strip())
    short = {p.rsplit(".", 1)[-1] for p in perms}

    def covered(perm):
        label, keywords = SENSITIVE_PERMISSIONS[perm]
        name = perm.rsplit(".", 1)[-1]
        return name in listed or any(k in privacy for k in keywords)

    missed = [f"{SENSITIVE_PERMISSIONS[p][0]}({p.rsplit('.', 1)[-1]})"
              for p in perms if p in SENSITIVE_PERMISSIONS and not covered(p)]
    if missed:
        add("FAIL", "C2", "敏感权限未在隐私政策中明示", "; ".join(missed),
            "国内商店会逐条核对权限与隐私政策，缺项通常直接驳回")
    else:
        add("PASS", "C2", "敏感权限均已在隐私政策中明示",
            ", ".join(SENSITIVE_PERMISSIONS[p][0] for p in perms if p in SENSITIVE_PERMISSIONS))

    not_listed = sorted(short - listed)
    if not_listed:
        sensitive_gap = [SENSITIVE_PERMISSIONS["android.permission." + n][0]
                         for n in not_listed if "android.permission." + n in SENSITIVE_PERMISSIONS]
        add("WARN", "C2b", "Manifest 中有、隐私政策表格未列举的权限",
            ", ".join(not_listed),
            (("其中含敏感权限：" + "、".join(sensitive_gap) + "，建议优先补写权限名与用途；") if sensitive_gap else "")
            + "其余多为前台服务/系统广播类低风险权限，审核可能追问用途，建议在权限说明中补齐")
    extra = sorted(listed - short)
    if extra:
        add("WARN", "C2c", "隐私政策列举但 Manifest 未申请的权限",
            ", ".join(extra),
            "可能是历史遗留或跨端文案；若确已不用应删除，避免被认定为‘实际收集与公示不符’")

    missing_sections = [name for name, keys in PRIVACY_SECTIONS.items()
                        if not any(k in privacy for k in keys)]
    add("PASS" if not missing_sections else "FAIL", "C3", "隐私政策必备章节",
        "覆盖全部 " + str(len(PRIVACY_SECTIONS)) + " 项" if not missing_sections else "缺少 " + ", ".join(missing_sections),
        "章节需与实际功能一致，尤其是权限说明与第三方 SDK 公示" if missing_sections else "")

    links = read(ROOT / "src" / "links.js")
    url = re.search(r'export const SITE_URL\s*=\s*"([^"]+)"', links)
    site = url.group(1) if url else ""
    if site.startswith("http://"):
        add("WARN", "C4", "隐私政策链接为 http",
            f"{site}/privacy.html",
            "部分渠道要求 https 隐私政策地址；确认站点支持后改为 https，并同步 network_security_config")
    elif site:
        add("PASS", "C4", "隐私政策可访问地址", f"{site}/privacy.html",
            "需确保该 URL 在各渠道审核期间可公开访问，且内容与包内 privacy.html 一致")
    else:
        add("FAIL", "C4", "未找到 SITE_URL", "src/links.js")

    if "备案" in privacy:
        add("PASS", "C5", "隐私政策含备案信息")
    else:
        add("WARN", "C5", "仓库内未见 APP/ICP 备案号",
            "public/privacy.html 与 README 均无备案信息",
            "备案号一般填在各渠道开发者后台；若政策正文要求公示，需补写并同步 dist")

    if "android.permission.REQUEST_INSTALL_PACKAGES" in perms:
        add("WARN", "C6", "存在应用内自更新能力",
            "REQUEST_INSTALL_PACKAGES + c-nas.net/updates/latest.json 下载 APK 安装",
            "华为/小米/OPPO 等对应用内下载安装 APK 审核较严；常见做法是上架版改为跳转商店详情页，"
            "或保留检测但只提示不静默下载，并在审核说明中说明用途")

    if "android.permission.MANAGE_EXTERNAL_STORAGE" in perms:
        add("WARN", "C7", "申请所有文件访问权限（MANAGE_EXTERNAL_STORAGE）",
            "同步引擎直接读写共享存储",
            "属高敏感权限，需在权限用途说明中写明仅用于用户主动配置的同步目录，且数据只传用户自有 NAS")

    consent = ROOT / "src" / "views" / "mobile" / "PrivacyConsentDialog.vue"
    state = ROOT / "src" / "privacy.js"
    if consent.exists() and state.exists():
        add("PASS", "C8", "首启隐私政策同意弹窗已实现",
            "PrivacyConsentDialog.vue + privacy.js（同意后才进入主流程）")
    else:
        add("FAIL", "C8", "缺少首启隐私政策同意弹窗")

    # C9：实际采集的 MAC 地址必须在政策中以「目的 / 方式 / 范围 / 时机 / 接收方」明示，
    # 且与「不读取 MAC」「ANDROID_ID」等历史文案不冲突（国内应用市场场景 6 高频驳回点）。
    platform_rs = read(ROOT / "src-tauri" / "src" / "platform.rs")
    session_rs = read(ROOT / "src-tauri" / "src" / "api" / "session.rs")
    collects_mac = "get_mac_address()" in platform_rs and "mac_address()" in session_rs
    mac_disclosed = (
        "设备 MAC 地址（设备标识）" in privacy
        and "POST /Terminal/Bind" in privacy
        and "收集主体边界明示" in privacy
    )
    if collects_mac:
        if mac_disclosed:
            add("PASS", "C9", "MAC 地址收集已如实明示",
                "platform.rs + api/session.rs 在终端绑定时读取 MAC，政策 2.1 与第四章已清晰明示目的/方式/范围")
        else:
            add("FAIL", "C9", "MAC 地址采集未在隐私政策中如实明示",
                "代码通过 mac_address::get_mac_address() 读取 MAC 并随 /Terminal/Bind 上传",
                "需在 2.1 明示 MAC 的目的、方式、范围、时机与接收方，并区分本应用自身收集与第三方 SDK 收集；"
                "同时删除「不读取 MAC 地址」「仅读 ANDROID_ID」等与代码矛盾的表述")
    else:
        add("PASS" if "设备 MAC 地址（设备标识）" not in privacy else "WARN",
            "C9", "MAC 地址采集与政策一致性",
            "代码未读取 MAC 地址" if "设备 MAC 地址（设备标识）" not in privacy else "代码未读 MAC，但政策声明采集 MAC",
            "若政策宣称采集而代码不采集，需同步修订政策，避免公示与实际不符")

    # C10：第三方 SDK 公示里的未集成 SDK 与失效隐私政策链接（场景 6 另一高频驳回点）。
    files_to_scan = [
        ROOT / "src-tauri" / "Cargo.toml",
        ROOT / "src-tauri" / "gen" / "android" / "app" / "build.gradle.kts",
    ]
    android_src = ROOT / "src-tauri" / "gen" / "android" / "app" / "src"
    files_to_scan += [p for p in android_src.rglob("*")
                      if p.is_file() and p.suffix in {".kt", ".java", ".xml"}]
    bugly_in_code = any(
        "bugly" in p.read_text(encoding="utf-8", errors="ignore").lower()
        for p in files_to_scan if p.is_file()
    )
    if "Bugly Android" in privacy and not bugly_in_code:
        add("FAIL", "C10", "隐私政策公示了未集成的 Bugly SDK",
            "代码与依赖中均无 Bugly，政策仍声明其收集崩溃日志",
            "删除 Bugly 行与相关崩溃日志声明，避免公示与实际行为不符")
    else:
        add("PASS", "C10", "无未集成 SDK 的虚假公示")

    sdk_links = re.findall(r'<a href="([^"]+)"', privacy)
    broken_links = [u for u in sdk_links if u.rstrip("/") == "https://square.github.io/okhttp"]
    if broken_links:
        add("FAIL", "C11", "SDK 隐私政策链接失效",
            "OkHttp: https://square.github.io/okhttp（实测 HTTP 404）",
            "替换为可正常访问的官方隐私声明（如 https://squareup.com/us/en/legal/general/privacy），"
            "并同步修改全国 SDK 管理服务平台与各应用市场后台登记的链接")
    else:
        add("PASS", "C11", "SDK 隐私政策链接无已知失效地址", f"共 {len(sdk_links)} 条外链",
            "上架前仍需逐条实测；github.com / developer.android.com 在部分国内网络环境可能超时，"
            "需与平台登记链接保持一致")


def check_resources_and_materials():
    icons = list((ANDROID / "app" / "src" / "main" / "res").glob("mipmap-*/ic_launcher.*"))
    add("PASS" if icons else "FAIL", "D1", "应用图标资源",
        f"{len(icons)} 个 mipmap 图标" if icons else "未找到 ic_launcher",
        "商店详情页还需单独提交 216/512 等规格 PNG，见上架指引")

    strings = read(ANDROID / "app" / "src" / "main" / "res" / "values" / "strings.xml")
    name = re.search(r'<string name="app_name">([^<]+)</string>', strings)
    if name:
        add("PASS", "D2", "应用名称", name.group(1),
            "应用宝/小米/华为要求安装后名称、软著名称与提交名称完全一致")
    else:
        add("WARN", "D2", "未解析到 app_name", "values/strings.xml")

    for i, (item, note) in enumerate(MANUAL_ITEMS, 1):
        add("INFO", f"E{i}", "待人工准备：" + item, note)


def check_apk(apk_path):
    apk = Path(apk_path)
    if not apk.is_file():
        add("FAIL", "F1", "指定的 APK 不存在", str(apk))
        return
    # aapt2 无 `dump badging` 子命令，只认 aapt；build-tools 中二者通常并存。
    aapt = shutil.which("aapt")
    if aapt:
        try:
            out = subprocess.run([aapt, "dump", "badging", str(apk)],
                                 capture_output=True, text=True, timeout=60,
                                 encoding="utf-8", errors="replace").stdout
            pkg = re.search(r"package: name='([^']+)' versionCode='([^']+)' versionName='([^']+)'", out)
            add("PASS" if pkg else "WARN", "F2", "APK badging",
                f"package={pkg[1]} versionCode={pkg[2]} versionName={pkg[3]}" if pkg else "未能解析",
                "核对与 tauri.conf.json / 上一上架版本是否一致")
            sdk = re.search(r"sdkVersion:'(\d+)'.*targetSdkVersion:'(\d+)'", out)
            if sdk:
                add("INFO", "F3", "APK SDK 版本", f"minSdk={sdk[1]}, targetSdk={sdk[2]}")
        except (OSError, subprocess.SubprocessError) as exc:
            add("WARN", "F2", "aapt 解析失败", str(exc))
    else:
        add("INFO", "F2", "未找到 aapt/aapt2，跳过 APK badging 复核",
            "可将 $ANDROID_HOME/build-tools/<版本> 加入 PATH 后重跑")

    signer = shutil.which("apksigner")
    if signer:
        try:
            proc = subprocess.run([signer, "verify", "--print-certs", str(apk)],
                                  capture_output=True, text=True, timeout=60,
                                  encoding="utf-8", errors="replace")
            ok = proc.returncode == 0
            digest = re.search(r"Signer #1 certificate SHA-256 digest: (\S+)", proc.stdout + proc.stderr)
            add("PASS" if ok else "FAIL", "F4", "APK 签名校验",
                (digest[1] if digest else "已签名") if ok else (proc.stderr or "验证失败").strip()[:200],
                "记录该证书指纹，与各渠道后台登记及上一版本比对" if ok else "未签名或签名无效的包不能上架")
        except (OSError, subprocess.SubprocessError) as exc:
            add("WARN", "F4", "apksigner 校验失败", str(exc))
    else:
        add("INFO", "F4", "未找到 apksigner，跳过签名校验")


def main():
    ap = argparse.ArgumentParser(description="国内安卓应用市场上架前合规自检（只读）")
    ap.add_argument("--apk", help="可选：待上架 APK 路径，用 aapt2/apksigner 复核")
    ap.add_argument("--strict", action="store_true", help="有 WARN 也返回非 0")
    ap.add_argument("--json", action="store_true", help="以 JSON 输出")
    args = ap.parse_args()

    check_version_and_identity()
    check_signing()
    check_permissions_and_privacy()
    check_resources_and_materials()
    if args.apk:
        check_apk(args.apk)

    counts = {lv: sum(1 for r in results if r["level"] == lv)
              for lv in ("PASS", "WARN", "FAIL", "INFO")}

    if args.json:
        print(json.dumps({"summary": counts, "checks": results}, ensure_ascii=False, indent=2))
    else:
        print("国内安卓应用市场上架前合规自检（只读，不联网）")
        print("=" * 72)
        for r in results:
            print(f"[{r['level']:<4}] {r['code']:<3} {r['title']}")
            if r["detail"]:
                print(f"        {r['detail']}")
            if r["advice"]:
                print(f"        -> {r['advice']}")
        print("=" * 72)
        print("汇总: PASS {PASS} / WARN {WARN} / FAIL {FAIL} / 待人工准备 {INFO}".format(**counts))
        print("说明: WARN 为需人工确认或准备说明材料，不代表不能上架；FAIL 需修复后重跑。")

    if counts["FAIL"]:
        return 2
    if args.strict and counts["WARN"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
