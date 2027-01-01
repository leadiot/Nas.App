// 通用与跨模块文案：common / menu / settings / bind / home / about / 更新 / 搜索 / 服务器等
export default {
  // about.base
  "about.base.description": "松果（Nas.Net） - 您的全平台私有数据中枢！",
  "about.base.intro": "松果（Nas.Net）是一款跨平台的私有云存储软件，致力于为个人、家庭及小团队提供简单、方便、安全的私有云存储服务，其可以直接运行于已有的多种设备上，让您的老旧设备再次焕发新的机会，助您解决多终端时代的数据同步与安全备份难题！\n\n在数字时代，数据是最宝贵的资产。松果（Nas.Net）为您提供了一套基于私有硬件的终极解决方案。它能够轻松部署在您闲置的电脑、NAS或任何可用的设备上，将您已有的硬件转化为一个强大、安全、完全由您掌控的数据同步中心。无论您是个人用户希望统一管理手机、平板、电脑中的文件，还是小型团队需要内部协同，它都能胜任。软件支持 Windows、macOS、Android、iOS、HarmonyOS 等主流平台，让您的数据在不同设备间无缝流动，实时同步与备份。所有数据均通过本地网络传输与存储，杜绝了公有云服务的隐私泄露风险和长期订阅成本。安全、私有、高效，是它的核心承诺，让您的数据回归本位，由您完全掌控。",

  // about.info
  "about.info.contact": "联系我们",
  "about.info.dataDir": "数据目录",
  "about.info.introTitle": "应用简介",
  "about.info.platform": "运行平台",
  "about.info.qqGroup": "QQ群：423358584",
  "about.info.releaseDate": "发行日期",
  "about.info.tauri": "Tauri 版本",
  "about.info.title": "应用信息",
  "about.info.version": "发行版本",

  // about.issue
  "about.issue.copied": "报告内容已复制",
  "about.issue.copy": "复制报告",
  "about.issue.details": "详细描述",
  "about.issue.detailsPlaceholder": "请描述复现步骤、期望结果和实际结果……",
  "about.issue.detailsRequired": "请先填写详细描述",
  "about.issue.entry": "提交 Issue",
  "about.issue.hint": "填写标题与详细描述后，客户端会生成附带环境信息的报告，并在 AtomGit 打开新建 Issue 页面。",
  "about.issue.list": "查看已有 Issue",
  "about.issue.loginHint": "提交页需要登录 AtomGit；若预填内容未生效，可复制报告后粘贴。",
  "about.issue.open": "打开提交页",
  "about.issue.opened": "已打开提交页，请在浏览器中完成提交",
  "about.issue.preview": "报告预览",
  "about.issue.report": "> 类型：{type}\n\n## 问题描述\n\n{details}\n\n## 环境信息\n\n- 应用版本：{version}\n- 发行日期：{date}\n- 运行平台：{platform}\n- Tauri 版本：{tauri}\n\n> 以上环境信息由客户端自动附带。",
  "about.issue.subtitle": "反馈问题与建议",
  "about.issue.title": "标题",
  "about.issue.titlePlaceholder": "简要描述问题或建议",
  "about.issue.titleRequired": "请先填写标题",
  "about.issue.type": "问题类型",
  "about.issue.typeBug": "问题反馈",
  "about.issue.typeFeature": "功能建议",

  // about.link
  "about.link.repo": "项目地址",
  "about.link.repoAtomGit": "AtomGit 仓库",
  "about.link.repoGitee": "Gitee 仓库",
  "about.link.repoGithub": "GitHub 仓库",
  "about.link.site": "网站首页",
  "about.link.title": "相关链接",

  // api.client
  "api.client.previewOnly": "当前为浏览器预览模式，请在桌面客户端中运行（npm run tauri dev）",
  "api.client.startupTimeout": "校验登录状态超时，请检查网络后重试",

  // bind.agreement
  "bind.agreement.agree": "我已阅读并同意",
  "bind.agreement.and": "和",
  "bind.agreement.demo": "使用演示账户",
  "bind.agreement.privacy": "《隐私条款》",
  "bind.agreement.privacyTitle": "隐私条款",
  "bind.agreement.termsTitle": "服务协议",

  // bind.base
  "bind.base.subtitle": "输入服务地址与管理员提供的设备码完成绑定",
  "bind.base.title": "连接你的 NAS",

  // bind.error
  "bind.error.agree": "请先阅读并同意服务协议和隐私条款",
  "bind.error.codes": "终端代码应为 12 位",
  "bind.error.host": "请输入服务地址",
  "bind.error.pass": "终端口令应为 16 位",

  // bind.form
  "bind.form.codesPlaceholder": "请输入 12 位终端代码",
  "bind.form.host": "服务地址",
  "bind.form.hostPlaceholder": "例如：192.168.1.10:9999；公网 HTTPS 请显式写 https://",
  "bind.form.pass": "终端口令",
  "bind.form.passPlaceholder": "请输入 16 位终端口令",
  "bind.form.submit": "绑定并登录",
  "bind.form.submitting": "绑定中...",

  // bind.scan
  "bind.scan.bad": "二维码内容无效",
  "bind.scan.busy": "识别中...",
  "bind.scan.hint": "将绑定二维码对准扫描框",
  "bind.scan.none": "未识别到二维码",
  "bind.scan.pick": "选择图片",
  "bind.scan.scan": "扫码绑定",
  "bind.scan.title": "扫码绑定",
  "bind.scan.unsupported": "当前环境不支持相机访问",

  // boot.app
  "boot.app.loading": "正在初始化...",

  // closeConfirm.dialog
  "closeConfirm.dialog.description": "要隐藏到托盘继续运行，还是退出程序？",
  "closeConfirm.dialog.quit": "退出",
  "closeConfirm.dialog.remember": "记住我的选择，以后不再询问",
  "closeConfirm.dialog.title": "关闭窗口",

  // common.action
  "common.action.add": "添加",
  "common.action.addFromFile": "从文件添加",
  "common.action.back": "返回",
  "common.action.cancel": "取消",
  "common.action.clear": "清除",
  "common.action.close": "关闭",
  "common.action.confirm": "确定",
  "common.action.copy": "复制",
  "common.action.create": "创建",
  "common.action.delete": "删除",
  "common.action.done": "完成",
  "common.action.details": "详情",
  "common.action.download": "下载",
  "common.action.edit": "编辑",
  "common.action.exit": "退出应用",
  "common.action.exitSelect": "退出选择",
  "common.action.export": "导出",
  "common.action.exportFile": "导出到文件",
  "common.action.fullscreen": "全屏",
  "common.action.gotIt": "知道了",
  "common.hint.swipeActions": "左滑列表项可查看更多操作",
  "common.action.help": "使用帮助",
  "common.action.hideToTray": "隐藏到托盘",
  "common.action.import": "导入",
  "common.action.importFile": "从文件导入",
  "common.action.invertSelection": "反选",
  "common.action.loadMore": "加载更多",
  "common.action.logs": "日志",
  "common.action.more": "更多",
  "common.action.next": "下一张",
  "common.action.open": "打开",
  "common.action.pause": "暂停",
  "common.action.play": "播放",
  "common.action.prev": "上一张",
  "common.action.refresh": "刷新",
  "common.action.rename": "更名",
  "common.action.retry": "重试",
  "common.action.save": "保存",
  "common.action.search": "搜索",
  "common.action.select": "选择",
  "common.action.selectAll": "全选",
  "common.action.share": "分享",
  "common.action.sync": "同步",
  "common.action.up": "上级",
  "common.action.upload": "上传",
  "files.upload.title": "上传文件",
  "files.upload.summary": "共 {count} 个文件，合计 {size}",
  "files.upload.start": "开始上传",
  "files.upload.cancel": "取消上传",
  "files.upload.overwrite": "同名文件覆盖",
  "files.upload.dropOrPick": "拖拽文件到此处，或点击选择文件",
  "files.upload.remove": "移除",
  "files.upload.noValid": "没有可上传的文件",
  "files.upload.statusPending": "等待上传",
  "files.upload.statusHashing": "校验中",
  "files.upload.statusUploading": "上传中",
  "files.upload.statusDone": "已完成",
  "files.upload.statusError": "上传失败",
  "files.upload.statusSkipped": "已跳过",
  "files.upload.statusCanceled": "已取消",
  "files.upload.skippedNote": "已跳过 {count} 个同名文件，可开启同名覆盖后重传",

  // common.field
  "common.field.actions": "操作",
  "common.field.created": "创建时间",
  "common.field.modified": "修改时间",
  "common.field.name": "名称",
  "common.field.path": "路径",
  "common.field.priority": "优先级",
  "common.field.size": "大小",
  "common.field.source": "来源",
  "common.field.status": "状态",
  "common.field.terminalCodes": "终端代码",
  "common.field.total": "共 {count} 项",
  "common.field.type": "类型",

  // common.format
  "common.format.italic": "斜体",
  "common.format.strikethrough": "删除线",

  // common.link
  "common.link.terms": "《服务协议》",

  // common.message
  "common.message.deleteConfirm": "确定删除「{name}」吗？",
  "common.message.deleteConfirmIrreversible": "确定删除「{name}」吗？该操作不可撤销。",
  "common.message.exit": "确定要退出松果（Nas.Net）吗？",
  "common.message.syncResult": "同步完成：上传 {upload} 条，下载 {download} 条，失败 {failed} 条",

  // common.option
  "common.option.all": "全部",
  "common.option.general": "常规",
  "common.option.no": "否",
  "common.option.other": "其他",
  "common.option.system": "系统",
  "common.option.wordWrap": "自动换行",

  // common.placeholder
  "common.placeholder.search": "搜索关键词",

  // common.resource
  "common.resource.file": "文件",
  "common.resource.folder": "文件夹",

  // common.space
  "common.space.public": "公共",
  "common.space.remote": "远端",
  "common.space.root": "根目录",
  "common.space.secret": "私密",

  // common.state
  "common.state.copied": "已复制",
  "common.state.disabled": "已禁用",
  "common.state.done": "已完成",
  "common.state.empty": "暂无数据",
  "common.state.enabled": "已启用",
  "common.state.loading": "加载中...",
  "common.state.noMore": "没有更多数据了",
  "common.state.paused": "已暂停",
  "common.state.saved": "已保存",
  "common.state.saving": "保存中...",
  "common.state.scanPreparing": "正在启动相机...",
  "common.state.selected": "已选 {count} 项",
  "common.state.syncDone": "同步完成",
  "common.state.syncing": "同步中…",
  "common.state.unknown": "未知",

  // common.type
  "common.type.archive": "归档",
  "common.type.audio": "音频",
  "common.type.backup": "备份",
  "common.type.code": "代码",
  "common.type.image": "图片",
  "common.type.logs": "日志",
  "common.type.office": "办公",
  "common.type.temp": "临时文件",
  "common.type.text": "文本",
  "common.type.video": "视频",

  // doc.archive
  "doc.archive.description": "浏览和搜索 NAS 上的压缩文件，集中管理常见归档文件。",
  "doc.archive.title": "归档文档",

  // doc.audio
  "doc.audio.description": "浏览和搜索 NAS 上的音频，双击播放。",
  "doc.audio.title": "音频文档",

  // doc.base
  "doc.base.openFailed": "打开文件失败",
  "doc.base.unsupported": "不支持的文档类型！",

  // doc.image
  "doc.image.description": "浏览和搜索 NAS 上的图片，双击打开预览。",
  "doc.image.title": "图片文档",

  // doc.office
  "doc.office.description": "浏览和搜索 NAS 上的办公文档，集中管理常见办公文件。",
  "doc.office.title": "办公文档",

  // doc.text
  "doc.text.description": "浏览和搜索 NAS 上的文本文档，双击打开查看。",
  "doc.text.title": "文本文档",

  // doc.video
  "doc.video.description": "浏览和搜索 NAS 上的视频，双击播放。",
  "doc.video.title": "视频文档",

  // home.base
  "home.base.description": "文件、同步与工具的统一入口，快速续接你的工作。",
  "home.base.ping": "连通性检测",
  "home.base.pingResult": "后端响应：{value}",
  "home.base.readyText": "左侧导航对应原客户端的文件、同步、系统等功能，页面内容将逐步补齐。",
  "home.base.readyTitle": "骨架已就绪",

  // home.card
  "home.card.app": "应用",
  "home.card.database": "本地数据库",
  "home.card.localStorage": "本地存储",
  "home.card.stack": "Rust 后端 + Vue 前端",

  // home.hero
  "home.hero.eyebrow": "YOUR SPACE",
  "home.hero.subtitle": "从这里快速到达你的文件、同步任务与常用工具。",
  "home.hero.title": "文件、同步，尽在掌握",

  // home.recent
  "home.recent.empty": "还没有记录，打开文件后会显示在这里。",
  "home.recent.hint": "最近访问与同步更新的文件",
  "home.recent.loading": "加载中…",

  // home.search
  "home.search.hint": "搜索文件、照片、联系人…",
  "home.search.quickUnsupported": "该功能暂不支持",

  // home.section
  "home.section.quick": "快捷入口",
  "home.section.quickHint": "常用功能，一键直达",
  "home.section.recent": "最近文件",
  "home.section.ticker": "信息轮播",

  // home.tab
  "home.tab.saved": "最近更新",
  "home.tab.viewed": "最近看过",

  // home.ticker
  "home.ticker.go": "第 {index} 张",

  // layout.base
  "layout.base.logout": "退出登录",
  "layout.base.selectFeature": "请从左侧选择一个功能",

  // layout.state
  "layout.state.db": "本地数据库：{path}",
  "layout.state.initializing": "初始化中...",
  "layout.state.offline": "未连接 Tauri 运行时",
  "layout.state.offlineMode": "离线模式",
  "layout.state.offlineModeHint": "当前未通过联网验证，展示本地缓存数据，恢复联网后自动重新验证。",
  "layout.state.ready": "系统准备就绪！",
  "layout.state.service": "服务：{host}",
  "layout.state.tauriNotConnected": "Tauri 未连接",

  // menu.app
  "menu.app.audio": "音频播放",
  "menu.app.calllog": "通话记录",
  "menu.app.contacts": "联系人",
  "menu.app.game2048": "2048",
  "menu.app.gtd": "待办",
  "menu.app.image": "图片查看",
  "menu.app.list": "全部应用",
  "menu.app.music": "音乐",
  "menu.app.notes": "便签",
  "menu.app.photo": "相册",
  "menu.app.sms": "短信",
  "menu.app.textpad": "文本编辑器",
  "menu.app.textviewer": "文本查看",
  "menu.app.totp": "令牌",
  "menu.app.video": "视频播放",

  // menu.group
  "menu.group.dev": "开发",
  "menu.group.tools": "工具",

  // menu.nav
  "menu.nav.home": "首页",
  "menu.nav.local": "本地目录",
  "menu.nav.mine": "我的",
  "menu.nav.remote": "远端文件",

  // menu.space
  "menu.space.devices": "设备",
  "menu.space.folders": "本地目录",
  "menu.space.local": "本地目录",
  "menu.space.remoteFiles": "远端文件",
  "menu.space.syncFiles": "同步文件",
  "menu.space.trash": "回收站",

  // menu.system
  "menu.system.about": "关于",
  "menu.system.filePreview": "文件预览",
  "menu.system.logs": "同步日志",
  "menu.system.scGallery": "组件示例",
  "menu.system.settings": "配置",
  "menu.system.syncTasks": "同步任务",

  // mine.base
  "mine.base.title": "账户",
  "mine.base.version": "版本",

  // mine.debug
  "mine.debug.off": "调试模式已关闭",
  "mine.debug.on": "调试模式已开启，日志级别切换为 DEBUG",

  // mine.group
  "mine.group.terminal": "终端",

  // mine.link
  "mine.link.privacy": "隐私政策",
  "mine.link.terms": "用户服务协议",

  // mine.terminal
  "mine.terminal.name": "终端名称",

  // mine.update
  "mine.update.check": "检测更新",
  "mine.update.installStarted": "已调起系统安装器，请按提示完成安装。",
  "mine.update.missingPackage": "更新包不存在，请重新下载。",
  "mine.update.permission": "请先允许本应用安装未知应用，然后在系统设置中返回。",
  "mine.update.signatureMismatch": "当前安装的版本与更新包签名不一致（通常是调试版），无法直接覆盖安装。请先卸载当前版本，再安装官网正式包。",

  // privacy.consent
  "privacy.consent.agree": "同意并继续",
  "privacy.consent.disagree": "不同意并退出",
  "privacy.consent.privacyLabel": "《隐私政策》",
  "privacy.consent.text": "感谢您使用松果（Nas.Net）！\n\n我们非常重视您的个人信息保护。在使用本应用前，请您仔细阅读并了解《服务协议》和《隐私政策》的全部内容：\n\n【信息收集说明】\n• 设备标识：设备型号、设备名称、终端标识码（用于终端绑定与身份识别）\n• 网络信息：网络状态、IP 地址（用于同步策略调整与故障排查）\n• 文件数据：您选择同步的本地文件（用于文件同步备份）\n• 崩溃日志：设备型号、系统版本、IP 地址、崩溃堆栈（仅用于故障排查）\n\n【敏感个人信息】\n联系人、短信、通话记录属于敏感个人信息，仅在您主动使用备份功能时经明确授权后读取，且仅传输至您自己绑定的 NAS 设备，不会上传至任何第三方服务器。\n\n【第三方 SDK】\n本应用集成的网络传输、图片加载等第三方 SDK，各 SDK 收集的个人信息类型及目的已在隐私政策中完整明示。\n\n您可以点击《服务协议》和《隐私政策》查看完整内容。",
  "privacy.consent.title": "用户隐私保护提示",

  // quick.app
  "quick.app.gtd": "待办",

  // quick.archive
  "quick.archive.desc": "浏览归档文件",

  // quick.audio
  "quick.audio.desc": "播放音频文件",

  // quick.contacts
  "quick.contacts.desc": "管理联系人",

  // quick.gtd
  "quick.gtd.desc": "管理待办任务",

  // quick.image
  "quick.image.desc": "浏览图片文件",

  // quick.more
  "quick.more.desc": "全部应用与工具",

  // quick.music
  "quick.music.desc": "收听音乐歌单",

  // quick.notes
  "quick.notes.desc": "随手记录灵感",

  // quick.office
  "quick.office.desc": "查看办公文档",

  // quick.sms
  "quick.sms.desc": "管理短信",

  // quick.text
  "quick.text.desc": "查看文本文件",

  // quick.totp
  "quick.totp.desc": "管理动态令牌",

  // quick.type
  "quick.type.archive": "归档",

  // quick.video
  "quick.video.desc": "播放视频文件",
  // quick.sort / quick.manager
  "quick.sort.title": "快捷入口排序",
  "quick.sort.default": "默认顺序",
  "quick.sort.frequency": "使用频次",
  "quick.sort.recent": "最近使用",
  "quick.sort.custom": "自定义顺序",
  "quick.manager.title": "管理快捷入口",
  "quick.manager.open": "自定义快捷入口…",
  "quick.manager.hint": "勾选首页显示项；置顶与上下移调整自定义顺序，保存后按自定义顺序展示",
  "quick.manager.visible": "首页显示",
  "quick.manager.pin": "置顶",
  "quick.manager.uses": "{count} 次使用",
  "quick.manager.resetUsage": "重置统计",
  "quick.manager.resetDefaults": "恢复默认",
  "quick.manager.limit": "已选 {count} / {max} 个，首页最多显示 {max} 个",
  "quick.manager.modeHint": "当前按使用频次 / 最近使用决定首页应用，显隐勾选暂不生效；置顶仍优先",
  "quick.manager.confirmUsage": "确定清空所有应用的使用次数与最近使用时间？首页布局与排序会保留。",
  "quick.manager.confirmDefaults": "确定恢复默认首页布局与排序？使用统计会保留。",

  // scan.camera
  "scan.camera.busy": "正在识别...",
  "scan.camera.hint": "将二维码对准扫描框",
  "scan.camera.unsupported": "当前环境不支持扫码",

  // scdemo.base
  "scdemo.base.copy": "复制代码",
  "scdemo.base.demo": "实时演示",
  "scdemo.base.usage": "使用代码",

  // scdemo.group
  "scdemo.group.base": "基础组件",
  "scdemo.group.platform": "平台专属",
  "scdemo.group.shell": "页面壳",

  // scdemo.props
  "scdemo.props.default": "默认值",
  "scdemo.props.desc": "说明",
  "scdemo.props.name": "参数",
  "scdemo.props.props": "Props 参数",

  // search.base
  "search.base.history": "搜索历史",
  "search.base.tip": "输入关键字搜索本地与远端文件",

  // search.result
  "search.result.empty": "没有找到相关文件",
  "search.result.inCategory": "仅在「{name}」中搜索",
  "search.result.local": "本地",

  // server.address
  "server.address.changeHost": "服务器地址",
  "server.address.changeHostAction": "修改服务器地址",
  "server.address.current": "当前地址",
  "server.address.localIp": "本机 IP",
  "server.address.localIpEmpty": "未获取到本机 IPv4 地址",
  "server.address.localIpSkipped": "未扫描",
  "server.address.placeholder": "例如：192.168.1.10:9999；公网 HTTPS 请显式写 https://",
  "server.address.port": "扫描端口",
  "server.address.switchSuccess": "服务器地址已更新",
  "server.address.switchVerifyFailed": "地址已更新，但未能验证服务器，若凭证失效请重新绑定",

  // server.scan
  "server.scan.action": "扫描",
  "server.scan.empty": "未发现服务端，请确认设备在同一局域网且端口正确。",
  "server.scan.hint": "扫描同一局域网内的 Nas.Net 服务端，点选结果即可填入地址。",
  "server.scan.lan": "扫描局域网",
  "server.scan.scanning": "扫描中...",
  "server.scan.title": "扫描局域网服务",

  // settings.appearance
  "settings.appearance.accentColor": "界面主题",
  "settings.appearance.accentColorChinaBlue": "中国蓝",
  "settings.appearance.accentColorChinaPurple": "中国紫",
  "settings.appearance.accentColorChinaRed": "中国红",
  "settings.appearance.accentColorEmerald": "翡翠绿",
  "settings.appearance.accentColorHint": "界面主题配色，后续会提供更多主题。",
  "settings.appearance.accentColorSkyBlue": "天空蓝",
  "settings.appearance.highlightColor": "强调色",
  "settings.appearance.highlightColorHint": "与主题色形成对比的醒目色，用于区分目录与上传等分类；过近的选项会自动禁用。",
  "settings.appearance.highlightColorConflict": "与主题色过于接近，无法醒目区分",
  "settings.appearance.highlightOrange": "琥珀橙",
  "settings.appearance.highlightRose": "玫红",
  "settings.appearance.highlightTeal": "青绿",
  "settings.appearance.highlightViolet": "亮紫",
  "settings.appearance.hint": "选择浅色、深色，或跟随系统外观。",
  "settings.appearance.mode": "颜色模式",
  "settings.appearance.themeDark": "深色",
  "settings.appearance.themeLight": "浅色",

  // settings.backup
  "settings.backup.autoClean": "自动清理备份文件",
  "settings.backup.autoCleanHint": "定期删除过期的数据库迁移备份与同步覆盖前备份。",
  "settings.backup.retainDays": "备份保留天数",
  "settings.backup.retainDaysHint": "超过该天数的备份文件会被自动删除。",

  // settings.base
  "settings.base.description": "客户端运行参数，保存后写入应用配置目录。",
  "settings.base.saveButton": "保存配置",
  "settings.base.saved": "配置已保存",

  // settings.general
  "settings.general.autostart": "开机自动启动",
  "settings.general.autostartHint": "登录系统后自动启动客户端。",

  // settings.language
  "settings.language.followSystem": "跟随系统",
  "settings.language.hint": "切换后立即生效，仅影响界面显示。",
  "settings.language.language": "界面语言",

  // settings.sync
  "settings.sync.chunkSize": "分片大小（MB）",
  "settings.sync.chunkSizeHint": "单个上传分片的大小，分片越大失败重试成本越高。",
  "settings.sync.concurrency": "同步并发数",
  "settings.sync.concurrencyHint": "同时进行的传输任务数量。",
  "settings.sync.wifiOnly": "仅 WiFi 同步",
  "settings.sync.wifiOnlyHint": "开启后仅在 WiFi 或不计费网络下同步，移动数据下自动暂停，恢复后自动继续。",

  // settings.trash
  "settings.trash.autoClean": "自动清理回收站文件",
  "settings.trash.autoCleanHint": "定期删除超过保留期的逻辑删除副本，释放本地空间。",
  "settings.trash.retainDays": "回收站保留天数",
  "settings.trash.retainDaysHint": "从删除发生时刻起算，超过该天数的回收副本会被自动删除。",

  // settings.update
  "settings.update.availableTitle": "检测更新",
  "settings.update.backgroundMode": "后台下载",
  "settings.update.check": "检查更新",
  "settings.update.checking": "检查中...",
  "settings.update.downloadBackground": "后台下载",
  "settings.update.downloadNow": "下载并安装",
  "settings.update.downloadedPrompt": "v{version} 已下载完成，是否现在安装？",
  "settings.update.downloadedTitle": "安装应用",
  "settings.update.downloading": "下载中 {percent}%",
  "settings.update.downloadingPrompt": "正在下载 v{version}，请稍候…",
  "settings.update.downloadingTitle": "正在下载更新",
  "settings.update.errorTitle": "更新失败",
  "settings.update.hint": "更新源与签名公钥由发布配置提供；发布版可在此手动检查并安装更新。",
  "settings.update.installLater": "稍后安装",
  "settings.update.installNow": "立即安装",
  "settings.update.installRestartHint": "安装时应用会退出，替换完成后自动重启。",
  "settings.update.installingPrompt": "正在安装，应用即将退出并重启，请勿强制关闭…",
  "settings.update.installingTitle": "正在安装更新",
  "settings.update.latest": "当前已是最新版本。",
  "settings.update.manualDownload": "手动下载",
  "settings.update.newVersion": "发现新版本：{version}",
  "settings.update.notConfigured": "当前构建未配置更新源，无法检查更新。",
  "settings.update.openDialog": "更新详情",
  "settings.update.portableHint": "当前为免安装版，更新会在下载完成后替换程序并重启，你的数据不会丢失。",
  "settings.update.previewOnly": "自动更新仅在桌面客户端中可用。",
  "settings.update.releaseNotesEmpty": "本次未附更新说明，可前往官网查看。",
  "settings.update.releaseNotesTitle": "更新事项",
  "settings.update.restarting": "安装完成，应用即将重启。",
  "settings.update.section": "自动更新",
  "settings.update.skipVersion": "跳过此版本",
  "settings.update.versionButtonHint": "点击检查更新",

  // settings.viewer
  "settings.viewer.imageSwipe": "图片切换方式",
  "settings.viewer.imageSwipeHorizontal": "左右滑动",
  "settings.viewer.imageSwipeVertical": "上下滑动",

  // settings.window
  "settings.window.closeAction": "关闭窗口时",
  "settings.window.closeActionAsk": "每次询问",
  "settings.window.closeActionHint": "选择点窗口关闭按钮时的行为。",
  "settings.window.closeActionQuit": "退出程序",
  "settings.window.remember": "记住窗口位置与大小",
  "settings.window.rememberHint": "启动时恢复上次的窗口位置与大小。",

  // api.state.*：服务端只返回状态键，前端按当前语种渲染
  "api.state.unauthorized": "登录状态已失效，请重新登录",
  "api.state.forbidden": "无权访问此资源",
  "api.state.common.invalid_param": "请求参数无效",
  "api.state.common.duplicate": "记录已存在",
  "api.state.common.not_found": "记录不存在",
  "api.state.common.business_error": "操作失败，请稍后重试",
  "api.state.common.network_error": "网络异常，请检查网络连接后重试",
  "api.state.common.network_timeout": "网络请求超时，请检查网络后重试",
  "api.state.common.request_error": "请求异常，请稍后重试",
  "api.state.common.invalid_name": "名称长度需在 1~64 字之间",
  "api.state.response.data_missing": "服务端未返回有效数据，请稍后重试",
  "api.state.secret.locked": "私密空间未解锁，请重新输入口令",
  "api.state.secret.passcode_required": "请输入口令",
  "api.state.secret.old_passcode_required": "请输入原口令",
  "api.state.secret.passcode_invalid": "口令不正确或格式不符合要求",
  "api.state.secret.too_many_fails": "错误次数过多，请稍后再试",
  "api.state.secret.not_set": "尚未设置私密口令",
  "api.state.secret.already_secret": "所选内容已位于私密空间",
  "api.state.secret.dir_not_found": "私密目录不存在或无权访问",
  "api.state.common.upload.too_large": "文件超出 20 MB 大小限制，大文件请通过同步功能上传",
  "api.state.common.upload.no_space": "服务端剩余空间不足，无法上传该文件",
  "api.state.common.upload.invalid_hash": "文件摘要校验失败",
  "api.state.common.upload.invalid_chunk": "分片数据无效或不完整",
  "api.state.common.upload.not_ready": "上传内容尚未就绪，请重新上传",
  "api.state.common.upload.modified": "文件在上传期间被修改，请重试",
  "api.state.common.upload.failed": "分片上传失败，请重试",
  "api.state.common.upload.canceled": "上传已取消",
  "api.state.common.file_missing": "文件不存在或无法读取",
  "api.state.common.upload.unsupported_space": "不支持的上传空间",
  "api.state.file.move_nested": "不能将目录移动到自身或其子目录中",
  "api.state.file.sync_root": "该目录为同步目录根或其上级，不能移动或改名",
  "api.state.file.dir_conflict": "目标目录已存在同名目录，无法覆盖",
  "api.state.file.src_missing": "源文档或目录不存在",
  "api.state.file.move_failed": "移动失败，请重试",
  "api.state.devices.root_readonly": "设备根目录与设备节点目录为只读，不能上传、新建、删除、改名或移动",
  "api.state.devices.dir_readonly": "设备同步根目录不可删除、改名或移动，其内部可正常上传、新建和移入",
  "api.state.space.dir_readonly": "同步根目录不可删除、改名或移动，其内部可正常上传、新建和移入",
  "api.state.space.root_readonly": "空间根目录为只读，不能上传、新建、删除、改名或移动",
  "api.state.trash.unsupported": "回收站不支持此操作",
  "api.state.photo.album.duplicate": "已存在相同名称的相册",
  "api.state.photo.album.invalid": "相册不存在或已失效",
  "api.state.photo.detail.duplicate": "该照片已存在于此相册中",
  "api.state.photo.detail.invalid": "无效的相册或照片",
  "api.state.photo.face_group.duplicate": "已存在相同名称的人像分组",
  "api.state.photo.face_group.invalid": "人像分组不存在或已失效",
  "api.state.photo.tag.duplicate": "已存在相同名称的标签",
  "api.state.photo.tag.invalid": "标签不存在或已失效",
  "api.state.user.not_found": "用户不存在",
  "api.state.file.not_found": "文件不存在",
  "api.state.common.upload.empty": "上传内容不能为空",
  "api.state.common.upload.invalid_name": "无效的文件名称",
  "api.state.common.upload.type_unsupported": "不支持的文件类型",
  "api.state.common.upload.path_unsupported": "不支持的文件路径",
  "api.state.share.target_required": "请选择要分享的文件",
  "api.state.share.max_count_invalid": "可访问次数不合法",
  "api.state.share.expire_invalid": "有效期限不合法",
  "api.state.share.remark_too_long": "分享说明不能超过 200 字",
  "api.state.share.forbidden": "只能分享自己的文件",
  "api.state.share.revoke_required": "请选择要撤销的分享",
  "api.state.folder.invalid": "目录编号无效",
  "api.state.folder.info_invalid": "目录信息异常",
  "api.state.folder.name_duplicate": "已存在相同名称的目录",
  "api.state.folder.path_duplicate": "已存在相同路径的目录",
  "api.state.folder.rule_too_large": "规则文本不能超过 256 KB",
  "api.state.folder.rule_too_many": "规则条数不能超过 10000 行",
  "api.state.terminal.auth_invalid": "终端授权异常",
  "api.state.terminal.invalid": "终端信息异常",
  "api.state.db.host_required": "数据库主机地址不能为空",
  "api.state.db.port_invalid": "无效的数据库主机端口",
  "api.state.db.user_required": "数据库登录用户不能为空",
  "api.state.db.name_required": "数据库名称不能为空",
  "api.state.db.type_unsupported": "不支持的数据库类型",
  "api.state.music.duplicate": "已存在相同名称的音乐",
  "api.state.music.invalid": "音乐不存在或已失效",
  "api.state.music.list_duplicate": "已存在相同名称的音乐列表",
  "api.state.music.list_invalid": "音乐列表不存在或已失效",
  "api.state.trash.restore_required": "请选择要恢复的记录",
  "api.state.upgrade.path_empty": "下载路径为空",
  "api.state.upgrade.version_not_found": "指定的版本不存在",
  "api.state.upgrade.downloading": "升级文件下载中，请稍后",
  "api.state.upgrade.download_failed": "升级文件下载失败，请重新下载",
  "api.state.upgrade.file_missing": "升级文件不存在，请重新下载",
  "api.state.upgrade.program_missing": "升级程序不存在，无法执行升级",
  "api.state.sync.unsupported_opt": "不支持的操作",
  "api.state.sync.unknown_file_type": "未知的文件类型",
  "api.state.sync.upload_src_empty": "上传文档来源路径为空",
  "api.state.sync.upload_doc_missing": "上传文档不存在",
  "api.state.sync.upload_move_failed": "上传文档移动失败",
  "api.state.sync.src_dir_missing": "来源目录不存在",
  "api.state.sync.src_doc_missing": "来源文档不存在",
  "api.state.sync.upload_hash_empty": "上传文档摘要为空",
  "api.state.sync.hash_doc_missing": "摘要文档不存在",
  "api.state.sync.upload_copy_failed": "上传文档复制失败",
};
