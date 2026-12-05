import { defineAsyncComponent } from "vue";
import { PAGE_KEYS } from "@/pageKeys";

// 页面组件按需加载：注册项只持有 loader，首次打开某页时才拉取对应 chunk，
// 避免启动时解析全部页面（查看器、文档库、各类 app 都不在首屏路径上）。
const page = (loader) => defineAsyncComponent(loader);

const RemoteView = page(() => import("@/views/mobile/remote/RemoteView.vue"));
const SyncView = page(() => import("@/views/desktop/local/SyncView.vue"));
const LogsView = page(() => import("@/views/desktop/local/LogsView.vue"));
const AudioPlayerView = page(() => import("@/views/desktop/viewer/AudioPlayerView.vue"));
const ImageViewerView = page(() => import("@/views/desktop/viewer/ImageViewerView.vue"));
const TextViewerView = page(() => import("@/views/desktop/viewer/TextViewerView.vue"));
const VideoPlayerView = page(() => import("@/views/desktop/viewer/VideoPlayerView.vue"));
const DocTextView = page(() => import("@/views/desktop/doc/text/DocTextView.vue"));
const DocImageView = page(() => import("@/views/desktop/doc/image/DocImageView.vue"));
const DocAudioView = page(() => import("@/views/desktop/doc/audio/DocAudioView.vue"));
const DocVideoView = page(() => import("@/views/desktop/doc/video/DocVideoView.vue"));
const DocOfficeView = page(() => import("@/views/desktop/doc/office/DocOfficeView.vue"));
const DocArchiveView = page(() => import("@/views/desktop/doc/archive/DocArchiveView.vue"));
const AppGtdView = page(() => import("@/views/desktop/app/gtd/AppGtdView.vue"));
const AppNotesView = page(() => import("@/views/desktop/app/notes/AppNotesView.vue"));
const ProfilesView = page(() => import("@/views/mobile/profiles/ProfilesView.vue"));
const SearchView = page(() => import("@/views/desktop/search/SearchView.vue"));
const AppListView = page(() => import("@/views/mobile/app/AppListView.vue"));
const AppContactsView = page(() => import("@/views/desktop/app/contacts/AppContactsView.vue"));
const AppSmsView = page(() => import("@/views/desktop/app/sms/AppSmsView.vue"));
const AppTotpView = page(() => import("@/views/desktop/app/otp/AppTotpView.vue"));
const AppCallLogView = page(() => import("@/views/mobile/app/calllog/AppCallLogView.vue"));
const AppMusicHeaderView = page(() => import("@/views/mobile/app/music/AppMusicHeaderView.vue"));
const AppMusicDetailView = page(() => import("@/views/mobile/app/music/AppMusicDetailView.vue"));
const AppPhotoAlbumsView = page(() => import("@/views/mobile/app/photo/AppPhotoAlbumsView.vue"));
const AppPhotoImagesView = page(() => import("@/views/mobile/app/photo/AppPhotoImagesView.vue"));
const App2048View = page(() => import("@/views/mobile/app/game2048/App2048View.vue"));

// 不进桌面侧边菜单的页面：移动端专属页 + 桌面端从菜单移除但仍需导航的入口。
// findMenu 会把这里的条目与桌面侧边菜单合并，保证任意 key 都能解析到组件/标题。
export const pageRegistry = [
  // 绑定页：未绑定时由启动流程直接进入（App.vue 按 session.phase 渲染）
  { key: PAGE_KEYS.bind, titleKey: "bind.title", closable: false },
  // 桌面端工具入口：已从侧边菜单移除，仅通过首页快捷入口可达
  { key: PAGE_KEYS.notes, titleKey: "menu.notes", component: AppNotesView },
  { key: PAGE_KEYS.gtd, titleKey: "menu.gtd", component: AppGtdView },
  // 同步任务并入目录管理；同步文件页仅从目录名称进入，并接收当前目录参数
  { key: PAGE_KEYS.sync, titleKey: "menu.syncFiles", component: SyncView },
  // 日志页仅从目录管理的详情按钮进入，并接收目录筛选参数
  { key: PAGE_KEYS.logs, titleKey: "menu.logs", component: LogsView },
  // 首页搜索栏压栈打开的独立搜索页，不进底部导航
  { key: PAGE_KEYS.search, titleKey: "search.title", component: SearchView },
  { key: PAGE_KEYS.remote, titleKey: "mobile.nav.remote", component: RemoteView },
  { key: PAGE_KEYS.mine, titleKey: "mine.title", component: ProfilesView },
  // 搜索结果/最近更新点开的四类独立查看器：桌面端默认用桌面查看器，移动端由 mobileNav 覆盖
  { key: PAGE_KEYS.imageViewer, titleKey: "menu.filePreview", component: ImageViewerView },
  { key: PAGE_KEYS.textViewer, titleKey: "menu.filePreview", component: TextViewerView },
  { key: PAGE_KEYS.audioPlayer, titleKey: "menu.filePreview", component: AudioPlayerView },
  { key: PAGE_KEYS.videoPlayer, titleKey: "menu.filePreview", component: VideoPlayerView },
  // 文档库六类：桌面端默认 view；移动端由 mobileNav 的 MOBILE_COMPONENTS 覆盖为移动端组件
  { key: PAGE_KEYS.docText, titleKey: "doc.textTitle", component: DocTextView },
  { key: PAGE_KEYS.docImage, titleKey: "doc.imageTitle", component: DocImageView },
  { key: PAGE_KEYS.docAudio, titleKey: "doc.audioTitle", component: DocAudioView },
  { key: PAGE_KEYS.docVideo, titleKey: "doc.videoTitle", component: DocVideoView },
  { key: PAGE_KEYS.docOffice, titleKey: "doc.officeTitle", component: DocOfficeView },
  { key: PAGE_KEYS.docArchive, titleKey: "doc.archiveTitle", component: DocArchiveView },
  // views/app 包迁移：全部应用入口及原生 app 子包对应的移动端页面
  { key: PAGE_KEYS.appList, titleKey: "app.list", component: AppListView },
  { key: PAGE_KEYS.contacts, titleKey: "quick.contacts", component: AppContactsView },
  { key: PAGE_KEYS.sms, titleKey: "quick.sms", component: AppSmsView },
  { key: PAGE_KEYS.totp, titleKey: "quick.totp", component: AppTotpView },
  { key: PAGE_KEYS.calllog, titleKey: "app.calllog", component: AppCallLogView },
  { key: PAGE_KEYS.music, titleKey: "quick.music", component: AppMusicHeaderView },
  { key: PAGE_KEYS.musicDetail, titleKey: "app.music.songs", component: AppMusicDetailView },
  { key: PAGE_KEYS.photo, titleKey: "app.photo", component: AppPhotoAlbumsView },
  { key: PAGE_KEYS.photoImages, titleKey: "app.photo.images", component: AppPhotoImagesView },
  { key: PAGE_KEYS.game2048, titleKey: "app.game2048", component: App2048View },
];
