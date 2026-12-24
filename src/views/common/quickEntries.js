/**
 * Nas.Android nas_cfg_entry 的快捷入口定义。
 * 首页保留原生 12 项 +「更多」，全部应用页额外展示通话记录/相册/2048。
 * 首页与全部应用页共用同一张路由表，避免原生 AppListActivity 分发缺项的问题。
 */
import { PAGE_KEYS } from "@/pageKeys";

export const QUICK_ENTRIES = [
  { code: "text", icon: "doc-text", titleKey: "common.type.text", descKey: "quick.text.desc", page: PAGE_KEYS.docText },
  { code: "image", icon: "doc-image", titleKey: "common.type.image", descKey: "quick.image.desc", page: PAGE_KEYS.docImage },
  { code: "audio", icon: "doc-audio", titleKey: "common.type.audio", descKey: "quick.audio.desc", page: PAGE_KEYS.docAudio },
  { code: "video", icon: "doc-video", titleKey: "common.type.video", descKey: "quick.video.desc", page: PAGE_KEYS.docVideo },
  { code: "office", icon: "doc-office", titleKey: "common.type.office", descKey: "quick.office.desc", page: PAGE_KEYS.docOffice },
  { code: "archive", icon: "doc-archive", titleKey: "quick.type.archive", descKey: "quick.archive.desc", page: PAGE_KEYS.docArchive },
  { code: "contacts", icon: "app-contacts", titleKey: "menu.app.contacts", descKey: "quick.contacts.desc", page: PAGE_KEYS.contacts },
  { code: "sms", icon: "app-sms", titleKey: "menu.app.sms", descKey: "quick.sms.desc", page: PAGE_KEYS.sms },
  { code: "notes", icon: "app-notes", titleKey: "menu.app.notes", descKey: "quick.notes.desc", page: PAGE_KEYS.notes },
  { code: "gtd", icon: "app-gtd", titleKey: "quick.app.gtd", descKey: "quick.gtd.desc", page: PAGE_KEYS.gtd },
  { code: "totp", icon: "app-totp", titleKey: "menu.app.totp", descKey: "quick.totp.desc", page: PAGE_KEYS.totp },
  { code: "more", icon: "more", titleKey: "common.action.more", descKey: "quick.more.desc", page: PAGE_KEYS.appList },
];

export const ALL_APP_ENTRIES = [
  ...QUICK_ENTRIES.filter((entry) => entry.code !== "more"),
  // 音乐：歌单本地优先存储，同步走 music_sync
  { code: "music", icon: "app-music", titleKey: "menu.app.music", page: PAGE_KEYS.music },
  // 相册/通话记录：功能有待完善
  // { code: "photo", icon: "image", titleKey: "menu.app.photo", page: PAGE_KEYS.photo },
  // { code: "calllog", icon: "app-calllog", titleKey: "menu.app.calllog", page: PAGE_KEYS.calllog },
  { code: "game2048", icon: "game", titleKey: "menu.app.game2048", page: PAGE_KEYS.game2048 },
];
