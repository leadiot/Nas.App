/**
 * Nas.Android nas_cfg_entry 的快捷入口定义。
 * 首页保留原生 12 项 +「更多」，全部应用页额外展示通话记录/相册/2048。
 * 首页与全部应用页共用同一张路由表，避免原生 AppListActivity 分发缺项的问题。
 */
export const QUICK_ENTRIES = [
  { code: "text", icon: "file", titleKey: "quick.text", page: "docText" },
  { code: "image", icon: "image", titleKey: "quick.image", page: "docImage" },
  { code: "audio", icon: "music", titleKey: "quick.audio", page: "docAudio" },
  { code: "video", icon: "play", titleKey: "quick.video", page: "docVideo" },
  { code: "office", icon: "file", titleKey: "quick.office", page: "docOffice" },
  { code: "archive", icon: "folder", titleKey: "quick.archive", page: "docArchive" },
  { code: "notes", icon: "file", titleKey: "quick.notes", page: "notes" },
  { code: "contacts", icon: "avatar", titleKey: "quick.contacts", page: "contacts" },
  { code: "sms", icon: "chat", titleKey: "quick.sms", page: "sms" },
  { code: "gtd", icon: "check", titleKey: "quick.gtd", page: "gtd" },
  { code: "totp", icon: "lock", titleKey: "quick.totp", page: "totp" },
  { code: "music", icon: "music", titleKey: "quick.music", page: "music" },
  { code: "more", icon: "more", titleKey: "quick.more", page: "appList" },
];

export const ALL_APP_ENTRIES = [
  ...QUICK_ENTRIES.filter((entry) => entry.code !== "more"),
  { code: "photo", icon: "image", titleKey: "app.photo", page: "photo" },
  { code: "calllog", icon: "phone", titleKey: "app.calllog", page: "calllog" },
  { code: "game2048", icon: "game", titleKey: "app.game2048", page: "game2048" },
];
