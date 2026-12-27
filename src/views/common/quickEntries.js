/**
 * Nas.Android nas_cfg_entry 的快捷入口定义。
 * 首页网格放 12 项具体入口（原生 11 项 + 音乐补位），「更多」作为区块级操作放在首页头部右上角；
 * 全部应用页额外展示通话记录/相册/2048。
 * 首页与全部应用页共用同一张路由表，避免原生 AppListActivity 分发缺项的问题。
 */
import { PAGE_KEYS } from "@/pageKeys";

export const QUICK_ENTRIES = [
  { code: "text", icon: "description", titleKey: "common.type.text", descKey: "quick.text.desc", page: PAGE_KEYS.docText },
  { code: "image", icon: "file_image", titleKey: "common.type.image", descKey: "quick.image.desc", page: PAGE_KEYS.docImage },
  { code: "audio", icon: "audio_file", titleKey: "common.type.audio", descKey: "quick.audio.desc", page: PAGE_KEYS.docAudio },
  { code: "video", icon: "video_file", titleKey: "common.type.video", descKey: "quick.video.desc", page: PAGE_KEYS.docVideo },
  { code: "office", icon: "file_table", titleKey: "common.type.office", descKey: "quick.office.desc", page: PAGE_KEYS.docOffice },
  { code: "archive", icon: "folder_zip", titleKey: "quick.type.archive", descKey: "quick.archive.desc", page: PAGE_KEYS.docArchive },
  { code: "contacts", icon: "contacts", titleKey: "menu.app.contacts", descKey: "quick.contacts.desc", page: PAGE_KEYS.contacts },
  { code: "sms", icon: "sms", titleKey: "menu.app.sms", descKey: "quick.sms.desc", page: PAGE_KEYS.sms },
  { code: "notes", icon: "note", titleKey: "menu.app.notes", descKey: "quick.notes.desc", page: PAGE_KEYS.notes },
  { code: "gtd", icon: "sticker_check", titleKey: "quick.app.gtd", descKey: "quick.gtd.desc", page: PAGE_KEYS.gtd },
  { code: "totp", icon: "key", titleKey: "menu.app.totp", descKey: "quick.totp.desc", page: PAGE_KEYS.totp },
  // 音乐：歌单本地优先存储，同步走 music_sync；首页网格补位到 4×3 满格
  { code: "music", icon: "library_music", titleKey: "menu.app.music", descKey: "quick.music.desc", page: PAGE_KEYS.music },
  { code: "more", icon: "more_horiz", titleKey: "common.action.more", descKey: "quick.more.desc", page: PAGE_KEYS.appList },
];

/** 首页网格展示的具体入口（「更多」已提升到头部右上角，不占网格位） */
export const HOME_QUICK_ENTRIES = QUICK_ENTRIES.filter((entry) => entry.code !== "more");

/** 首页头部右上角的「更多」入口，指向全部应用页 */
export const MORE_ENTRY = QUICK_ENTRIES.find((entry) => entry.code === "more");

export const ALL_APP_ENTRIES = [
  ...QUICK_ENTRIES.filter((entry) => entry.code !== "more"),
  // 照片库：仅从「更多 / 全部应用」快捷入口进入，不占桌面侧边菜单
  { code: "photoLibrary", icon: "image", titleKey: "photo.library.title", page: PAGE_KEYS.photoLibrary },
  // { code: "calllog", icon: "call_log", titleKey: "menu.app.calllog", page: PAGE_KEYS.calllog },
  { code: "game2048", icon: "game_2048", titleKey: "menu.app.game2048", page: PAGE_KEYS.game2048 },
  // 分享管理：仅作为全部应用入口，不占首页 4×3 网格
  { code: "shares", icon: "share", titleKey: "share.myShares", page: PAGE_KEYS.shares },
];
