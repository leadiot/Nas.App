/**
 * 应用目录（内置 provider）：定义应用身份、元数据、默认入口与适用平台。
 *
 * code 契约：内置 builtin:<slug>；未来应用市场在发布时生成全局唯一码，
 * 客户端按不透明字符串处理。应用来源由 source 字段表达，不从 code 推断。
 * 首页候选池 = defaultVisible 的系统默认项 + 用户在管理面板显式添加的项；
 * platforms 声明可用端/系统，省略表示全平台，由目录层统一过滤。
 */
import { PAGE_KEYS } from "@/pageKeys";

const BUILTIN = [
  {
    code: "builtin:text",
    icon: "description",
    titleKey: "common.type.text",
    descKey: "quick.text.desc",
    page: PAGE_KEYS.docText,
    defaultVisible: true,
  },
  {
    code: "builtin:image",
    icon: "file_image",
    titleKey: "common.type.image",
    descKey: "quick.image.desc",
    page: PAGE_KEYS.docImage,
    defaultVisible: true,
  },
  {
    code: "builtin:audio",
    icon: "audio_file",
    titleKey: "common.type.audio",
    descKey: "quick.audio.desc",
    page: PAGE_KEYS.docAudio,
    defaultVisible: true,
  },
  {
    code: "builtin:video",
    icon: "video_file",
    titleKey: "common.type.video",
    descKey: "quick.video.desc",
    page: PAGE_KEYS.docVideo,
    defaultVisible: true,
  },
  {
    code: "builtin:office",
    icon: "file_table",
    titleKey: "common.type.office",
    descKey: "quick.office.desc",
    page: PAGE_KEYS.docOffice,
    defaultVisible: true,
  },
  {
    code: "builtin:archive",
    icon: "folder_zip",
    titleKey: "quick.type.archive",
    descKey: "quick.archive.desc",
    page: PAGE_KEYS.docArchive,
    defaultVisible: true,
  },
  {
    code: "builtin:contacts",
    icon: "contacts",
    titleKey: "menu.app.contacts",
    descKey: "quick.contacts.desc",
    page: PAGE_KEYS.contacts,
    defaultVisible: true,
  },
  {
    code: "builtin:sms",
    icon: "sms",
    titleKey: "menu.app.sms",
    descKey: "quick.sms.desc",
    page: PAGE_KEYS.sms,
    defaultVisible: true,
  },
  {
    code: "builtin:notes",
    icon: "note",
    titleKey: "menu.app.notes",
    descKey: "quick.notes.desc",
    page: PAGE_KEYS.notes,
    defaultVisible: true,
  },
  {
    code: "builtin:gtd",
    icon: "sticker_check",
    titleKey: "quick.app.gtd",
    descKey: "quick.gtd.desc",
    page: PAGE_KEYS.gtd,
    defaultVisible: true,
  },
  {
    code: "builtin:totp",
    icon: "key",
    titleKey: "menu.app.totp",
    descKey: "quick.totp.desc",
    page: PAGE_KEYS.totp,
    defaultVisible: true,
  },
  {
    code: "builtin:music",
    icon: "library_music",
    titleKey: "menu.app.music",
    descKey: "quick.music.desc",
    page: PAGE_KEYS.music,
    defaultVisible: true,
  },
  // 以下仅作为「全部应用」入口，需用户手动添加到首页
  {
    code: "builtin:photoLibrary",
    icon: "image",
    titleKey: "photo.library.title",
    page: PAGE_KEYS.photoLibrary,
    defaultVisible: false,
  },
  {
    code: "builtin:game2048",
    icon: "game_2048",
    titleKey: "menu.app.game2048",
    page: PAGE_KEYS.game2048,
    defaultVisible: false,
    platforms: ["mobile"],
  },
  {
    code: "builtin:shares",
    icon: "share",
    titleKey: "share.myShares",
    page: PAGE_KEYS.shares,
    defaultVisible: false,
  },
];

/** 内置应用目录：附带唯一来源、序号，便于稳定排序与后续合并市场 provider。 */
export const BUILTIN_APPS = BUILTIN.map((entry, index) => ({
  ...entry,
  source: "builtin",
  defaultVisible: entry.defaultVisible !== false,
  platforms: entry.platforms || null,
  index,
}));

/** 首页区块级动作（非应用，不占 code、不落偏好表、不埋点）。 */
export const MORE_ENTRY = {
  icon: "more_horiz",
  titleKey: "common.action.more",
  descKey: "quick.more.desc",
  page: PAGE_KEYS.appList,
};

/** 页面 key → 应用 code，供统一启动埋点反查。 */
export const QUICK_CODE_BY_PAGE = Object.fromEntries(
  BUILTIN_APPS.filter((entry) => entry.page).map((entry) => [entry.page, entry.code]),
);

/** 是否命中目标端/系统：未声明 platforms 表示全平台可用；preview 命中全部。 */
export function matchPlatform(platforms, current) {
  if (!platforms || !platforms.length || current === "preview") return true;
  const tier = String(current || "").split(":")[0];
  return platforms.includes("*") || platforms.includes(current) || platforms.includes(tier);
}

/** 按当前运行平台过滤出可用应用目录。 */
export function availableApps(current) {
  return BUILTIN_APPS.filter((entry) => matchPlatform(entry.platforms, current));
}
