import { computed, defineAsyncComponent } from "vue";
import { PAGE_KEYS } from "@/pageKeys";
import { runtimeConfig } from "@/runtime";

// 页面组件按需加载：菜单只持有 loader，首次打开某页时才拉取对应 chunk，
// 避免启动时解析全部页面（查看器、文档库、各类 app 都不在首屏路径上）。
const page = (loader) => defineAsyncComponent(loader);

const HomeView = page(() => import("@/views/desktop/home/HomeView.vue"));
const DeviceDesktopView = page(() => import("@/views/desktop/remote/DeviceView.vue"));
const PublicDesktopView = page(() => import("@/views/desktop/remote/PublicView.vue"));
const SecretDesktopView = page(() => import("@/views/desktop/remote/SecretView.vue"));
const TrashDesktopView = page(() => import("@/views/desktop/remote/TrashView.vue"));
const FoldersView = page(() => import("@/views/desktop/local/FoldersView.vue"));
const SyncView = page(() => import("@/views/desktop/local/SyncView.vue"));
const LogsView = page(() => import("@/views/desktop/local/LogsView.vue"));
const ImageViewerView = page(() => import("@/views/desktop/viewer/ImageViewerView.vue"));
const TextViewerView = page(() => import("@/views/desktop/viewer/TextViewerView.vue"));
const VideoPlayerView = page(() => import("@/views/desktop/viewer/VideoPlayerView.vue"));
const DocTextView = page(() => import("@/views/desktop/doc/text/DocTextView.vue"));
const DocImageView = page(() => import("@/views/desktop/doc/image/DocImageView.vue"));
const DocAudioView = page(() => import("@/views/desktop/doc/audio/DocAudioView.vue"));
const DocVideoView = page(() => import("@/views/desktop/doc/video/DocVideoView.vue"));
const DocOfficeView = page(() => import("@/views/desktop/doc/office/DocOfficeView.vue"));
const DocArchiveView = page(() => import("@/views/desktop/doc/archive/DocArchiveView.vue"));
const SettingsView = page(() => import("@/views/desktop/settings/SettingsView.vue"));
const AboutView = page(() => import("@/views/desktop/about/AboutView.vue"));
const ScGalleryView = page(() => import("@/views/common/scExamples/ScGalleryView.vue"));
const SharesView = page(() => import("@/views/common/SharesView.vue"));
const SearchView = page(() => import("@/views/desktop/search/SearchView.vue"));
const AppGtdView = page(() => import("@/views/desktop/app/gtd/AppGtdView.vue"));
const AppNotesView = page(() => import("@/views/desktop/app/notes/AppNotesView.vue"));
const AppListView = page(() => import("@/views/desktop/app/AppListView.vue"));
const AppContactsView = page(() => import("@/views/desktop/app/contacts/AppContactsView.vue"));
const AppSmsView = page(() => import("@/views/desktop/app/sms/AppSmsView.vue"));
const AppTotpView = page(() => import("@/views/desktop/app/otp/AppTotpView.vue"));
const MusicHeaderView = page(() => import("@/views/desktop/app/music/MusicHeaderView.vue"));
const MusicDetailView = page(() => import("@/views/desktop/app/music/MusicDetailView.vue"));
// 「全部应用」分发到的原生 app 子页目前只有移动端实现，桌面端沿用移动端页面打开
// const AppCallLogView = page(() => import("@/views/mobile/app/calllog/AppCallLogView.vue"));
// const AppPhotoAlbumsView = page(() => import("@/views/mobile/app/photo/AppPhotoAlbumsView.vue"));
// const AppPhotoImagesView = page(() => import("@/views/mobile/app/photo/AppPhotoImagesView.vue"));
// const App2048View = page(() => import("@/views/mobile/app/game2048/App2048View.vue"));

const BASE_MENU_GROUPS = [
  {
    titleKey: "",
    items: [{ key: PAGE_KEYS.home, titleKey: "menu.nav.home", component: HomeView, closable: false }],
  },
  {
    titleKey: "common.action.sync",
    items: [
      { key: PAGE_KEYS.folders, titleKey: "menu.space.folders", component: FoldersView },
    ],
  },
  {
    titleKey: "common.space.remote",
    items: [
      { key: PAGE_KEYS.devices, titleKey: "menu.space.devices", component: DeviceDesktopView },
      { key: PAGE_KEYS.public, titleKey: "common.space.public", component: PublicDesktopView },
      { key: PAGE_KEYS.secret, titleKey: "common.space.secret", component: SecretDesktopView },
      { key: PAGE_KEYS.trash, titleKey: "menu.space.trash", component: TrashDesktopView },
    ],
  },
  {
    titleKey: "common.option.system",
    items: [
      { key: PAGE_KEYS.settings, titleKey: "menu.system.settings", component: SettingsView },
      { key: PAGE_KEYS.about, titleKey: "menu.system.about", component: AboutView },
    ],
  },
];

// 开发分组由应用模式配置控制；调试模式是独立开关，不影响这里。
const DEV_MENU_GROUP = {
  titleKey: "menu.group.dev",
  items: [
    { key: PAGE_KEYS.scGallery, titleKey: "menu.system.scGallery", component: ScGalleryView },
  ],
};

export const menuGroups = computed(() =>
  runtimeConfig.value.showDevMenu ? [...BASE_MENU_GROUPS, DEV_MENU_GROUP] : BASE_MENU_GROUPS,
);

export const defaultMenu = BASE_MENU_GROUPS[0].items[0];

// 桌面端可达但不在侧边菜单里的页面：首页快捷入口、目录管理打开的同步/日志、
// 全局搜索、搜索结果打开的查看器与文档库，以及「全部应用」及其分发目标。
// 移动端页面在 mobileNav.js 单独注册，这里只放桌面端确实会导航到的条目。
const desktopPages = [
  { key: PAGE_KEYS.notes, titleKey: "menu.app.notes", component: AppNotesView },
  { key: PAGE_KEYS.gtd, titleKey: "menu.app.gtd", component: AppGtdView },
  // 同步文件页仅从目录名称进入，并接收当前目录参数
  { key: PAGE_KEYS.sync, titleKey: "menu.space.syncFiles", component: SyncView },
  // 日志页仅从目录管理的详情按钮进入，并接收目录筛选参数
  { key: PAGE_KEYS.logs, titleKey: "menu.system.logs", component: LogsView },
  // 顶栏/首页搜索栏打开的独立搜索页
  { key: PAGE_KEYS.search, titleKey: "common.action.search", component: SearchView },
  // 搜索结果/最近更新点开的四类独立查看器
  { key: PAGE_KEYS.imageViewer, titleKey: "menu.system.filePreview", component: ImageViewerView },
  { key: PAGE_KEYS.textViewer, titleKey: "menu.system.filePreview", component: TextViewerView },
  { key: PAGE_KEYS.videoPlayer, titleKey: "menu.system.filePreview", component: VideoPlayerView },
  // 文档库六类：桌面端从首页快捷入口打开
  { key: PAGE_KEYS.docText, titleKey: "doc.text.title", component: DocTextView },
  { key: PAGE_KEYS.docImage, titleKey: "doc.image.title", component: DocImageView },
  { key: PAGE_KEYS.docAudio, titleKey: "doc.audio.title", component: DocAudioView },
  { key: PAGE_KEYS.docVideo, titleKey: "doc.video.title", component: DocVideoView },
  { key: PAGE_KEYS.docOffice, titleKey: "doc.office.title", component: DocOfficeView },
  { key: PAGE_KEYS.docArchive, titleKey: "doc.archive.title", component: DocArchiveView },
  // 全部应用：桌面端自有列表页，分发目标与移动端共用快捷入口路由表
  { key: PAGE_KEYS.appList, titleKey: "menu.app.list", component: AppListView },
  // 分享管理：从「全部应用」列表进入，不占侧边菜单
  { key: PAGE_KEYS.shares, titleKey: "share.myShares", component: SharesView },
  { key: PAGE_KEYS.contacts, titleKey: "menu.app.contacts", component: AppContactsView },
  { key: PAGE_KEYS.sms, titleKey: "menu.app.sms", component: AppSmsView },
  { key: PAGE_KEYS.totp, titleKey: "menu.app.totp", component: AppTotpView },
  // 音乐歌单：桌面端自有列表/曲目页，曲目页通过 appDetail 接收当前歌单
  { key: PAGE_KEYS.music, titleKey: "menu.app.music", component: MusicHeaderView },
  { key: PAGE_KEYS.musicDetail, titleKey: "app.music.songs", component: MusicDetailView },
  // { key: PAGE_KEYS.calllog, titleKey: "menu.app.calllog", component: AppCallLogView },
  // { key: PAGE_KEYS.photo, titleKey: "menu.app.photo", component: AppPhotoAlbumsView },
  // { key: PAGE_KEYS.photoImages, titleKey: "app.photo.images", component: AppPhotoImagesView },
  // { key: PAGE_KEYS.game2048, titleKey: "menu.app.game2048", component: App2048View },
];

export function findDesktopPage(key) {
  return [...menuGroups.value.flatMap((group) => group.items), ...desktopPages].find(
    (item) => item.key === key,
  );
}
