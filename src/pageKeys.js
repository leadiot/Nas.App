/**
 * 页面 key 的单一来源。
 *
 * 菜单、移动导航、布局显示规则都从这里取值，避免同一路径在多个文件里
 * 各写一遍后因重组目录而漏改。此模块只放常量，不依赖任何页面或组件。
 */
export const PAGE_KEYS = Object.freeze({
  home: "home",
  folders: "folders",
  sync: "sync",
  logs: "logs",
  devices: "devices",
  public: "public",
  secret: "secret",
  trash: "trash",
  notes: "notes",
  gtd: "gtd",
  textpad: "textpad",
  textviewer: "textviewer",
  image: "image",
  audio: "audio",
  video: "video",
  settings: "settings",
  about: "about",
  // sc 组件示例聚合页（开发与 UI 参考，桌面菜单 + 移动端「我的」均可进入）
  scGallery: "scGallery",
  bind: "bind",
  search: "search",
  remote: "remote",
  mine: "mine",

  // 同步文件点开后的四类独立查看器（二级页，不进底部导航）
  imageViewer: "imageViewer",
  textViewer: "textViewer",
  audioPlayer: "audioPlayer",
  videoPlayer: "videoPlayer",

  // 文档库六类页面
  docText: "docText",
  docImage: "docImage",
  docAudio: "docAudio",
  docVideo: "docVideo",
  docOffice: "docOffice",
  docArchive: "docArchive",

  // views/app 包对应的移动端页面
  appList: "appList",
  contacts: "contacts",
  sms: "sms",
  totp: "totp",
  calllog: "calllog",
  music: "music",
  musicDetail: "musicDetail",
  photo: "photo",
  photoImages: "photoImages",
  game2048: "game2048",
});

/** 媒体类型 → 查看器页面 key。 */
export const VIEWER_PAGE_KEYS = Object.freeze({
  image: PAGE_KEYS.imageViewer,
  text: PAGE_KEYS.textViewer,
  audio: PAGE_KEYS.audioPlayer,
  video: PAGE_KEYS.videoPlayer,
});

/** 导航层用于识别沉浸式查看器二级页。 */
export const VIEWER_KEYS = Object.freeze(new Set(Object.values(VIEWER_PAGE_KEYS)));

/** 从首页快捷入口压栈的六类文档页。 */
export const DOC_PAGE_KEYS = Object.freeze([
  PAGE_KEYS.docText,
  PAGE_KEYS.docImage,
  PAGE_KEYS.docAudio,
  PAGE_KEYS.docVideo,
  PAGE_KEYS.docOffice,
  PAGE_KEYS.docArchive,
]);

/** views/app 包对应的页面。 */
export const APP_PAGE_KEYS = Object.freeze([
  PAGE_KEYS.appList,
  PAGE_KEYS.contacts,
  PAGE_KEYS.sms,
  PAGE_KEYS.totp,
  PAGE_KEYS.calllog,
  PAGE_KEYS.music,
  PAGE_KEYS.musicDetail,
  PAGE_KEYS.photo,
  PAGE_KEYS.photoImages,
  PAGE_KEYS.game2048,
]);

/** 移动端需要满宽贴边的页面（含沉浸式查看器）。 */
export const FLUSH_PAGE_KEYS = Object.freeze(
  new Set([
    PAGE_KEYS.home,
    PAGE_KEYS.search,
    ...DOC_PAGE_KEYS,
    PAGE_KEYS.folders,
    PAGE_KEYS.sync,
    PAGE_KEYS.logs,
    PAGE_KEYS.remote,
    PAGE_KEYS.devices,
    PAGE_KEYS.public,
    PAGE_KEYS.secret,
    PAGE_KEYS.trash,
    ...APP_PAGE_KEYS,
    PAGE_KEYS.notes,
    PAGE_KEYS.gtd,
    PAGE_KEYS.mine,
    ...VIEWER_KEYS,
  ]),
);
