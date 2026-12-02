import HomeView from "@/views/desktop/home/HomeView.vue";
import RemoteView from "@/views/mobile/remote/RemoteView.vue";
import DeviceDesktopView from "@/views/desktop/remote/DeviceView.vue";
import PublicDesktopView from "@/views/desktop/remote/PublicView.vue";
import SecretDesktopView from "@/views/desktop/remote/SecretView.vue";
import TrashDesktopView from "@/views/desktop/remote/TrashView.vue";
import FoldersView from "@/views/desktop/local/FoldersView.vue";
import SyncView from "@/views/desktop/local/SyncView.vue";
import LogsView from "@/views/desktop/local/LogsView.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import ImagePlayerView from "@/views/desktop/viewer/ImagePlayerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import SettingsView from "@/views/desktop/settings/SettingsView.vue";
import AboutView from "@/views/desktop/about/AboutView.vue";
import GtdView from "@/views/addons/GtdView.vue";
import NotesView from "@/views/addons/NotesView.vue";
import TextpadView from "@/views/addons/TextpadView.vue";
import ProfilesView from "@/views/mobile/profiles/ProfilesView.vue";
import ImageViewer from "@/views/mobile/viewer/ImageViewer.vue";
import TextViewer from "@/views/mobile/viewer/TextViewer.vue";
import AudioPlayer from "@/views/mobile/viewer/AudioPlayer.vue";
import VideoPlayer from "@/views/mobile/viewer/VideoPlayer.vue";
import DocText from "@/views/mobile/doc/text/DocText.vue";
import DocImage from "@/views/mobile/doc/image/DocImage.vue";
import DocAudio from "@/views/mobile/doc/audio/DocAudio.vue";
import DocVideo from "@/views/mobile/doc/video/DocVideo.vue";
import DocOffice from "@/views/mobile/doc/office/DocOffice.vue";
import DocArchive from "@/views/mobile/doc/archive/DocArchive.vue";
import SearchView from "@/views/mobile/search/SearchView.vue";
import AppListView from "@/views/mobile/app/AppListView.vue";
import AppNotesView from "@/views/mobile/app/notes/AppNotesView.vue";
import AppGtdView from "@/views/mobile/app/gtd/AppGtdView.vue";
import AppContactsView from "@/views/mobile/app/contacts/AppContactsView.vue";
import AppSmsView from "@/views/mobile/app/sms/AppSmsView.vue";
import AppTotpView from "@/views/mobile/app/otp/AppTotpView.vue";
import AppCallLogView from "@/views/mobile/app/calllog/AppCallLogView.vue";
import AppMusicHeaderView from "@/views/mobile/app/music/AppMusicHeaderView.vue";
import AppMusicDetailView from "@/views/mobile/app/music/AppMusicDetailView.vue";
import AppPhotoAlbumsView from "@/views/mobile/app/photo/AppPhotoAlbumsView.vue";
import AppPhotoImagesView from "@/views/mobile/app/photo/AppPhotoImagesView.vue";
import App2048View from "@/views/mobile/app/game2048/App2048View.vue";
import { PAGE_KEYS } from "@/pageKeys";

export const menuGroups = [
  {
    titleKey: "",
    items: [{ key: PAGE_KEYS.home, titleKey: "menu.home", component: HomeView, closable: false }],
  },
  {
    titleKey: "menu.group.sync",
    items: [
      { key: PAGE_KEYS.folders, titleKey: "menu.folders", component: FoldersView },
      { key: PAGE_KEYS.sync, titleKey: "menu.sync", component: SyncView },
      { key: PAGE_KEYS.logs, titleKey: "menu.logs", component: LogsView },
    ],
  },
  {
    titleKey: "menu.group.remote",
    items: [
      { key: PAGE_KEYS.devices, titleKey: "menu.devices", component: DeviceDesktopView },
      { key: PAGE_KEYS.public, titleKey: "menu.public", component: PublicDesktopView },
      { key: PAGE_KEYS.secret, titleKey: "menu.secret", component: SecretDesktopView },
      { key: PAGE_KEYS.trash, titleKey: "menu.trash", component: TrashDesktopView },
    ],
  },
  {
    titleKey: "menu.group.tools",
    items: [
      { key: PAGE_KEYS.notes, titleKey: "menu.notes", component: NotesView },
      { key: PAGE_KEYS.gtd, titleKey: "menu.gtd", component: GtdView },
      // { key: PAGE_KEYS.textpad, titleKey: "menu.textpad", component: TextpadView },
      // { key: PAGE_KEYS.textviewer, titleKey: "menu.textviewer", component: TextViewerView },
      // { key: PAGE_KEYS.image, titleKey: "menu.image", component: ImagePlayerView },
      // { key: PAGE_KEYS.audio, titleKey: "menu.audio", component: AudioPlayerView },
      // { key: PAGE_KEYS.video, titleKey: "menu.video", component: VideoPlayerView },
    ],
  },
  {
    titleKey: "menu.group.system",
    items: [
      { key: PAGE_KEYS.settings, titleKey: "menu.settings", component: SettingsView },
      { key: PAGE_KEYS.about, titleKey: "menu.about", component: AboutView },
    ],
  },
];

export const defaultMenu = menuGroups[0].items[0];

// 移动端专属页面（远端文件入口、我的），不进桌面侧边菜单
export const mobileMenuItems = [
  // 绑定页：未绑定时由启动流程直接进入（App.vue 按 session.phase 渲染）
  { key: PAGE_KEYS.bind, titleKey: "bind.title", closable: false },
  // 首页搜索栏压栈打开的独立搜索页，不进底部导航
  { key: PAGE_KEYS.search, titleKey: "search.title", component: SearchView },
  { key: PAGE_KEYS.remote, titleKey: "mobile.nav.remote", component: RemoteView },
  { key: PAGE_KEYS.mine, titleKey: "mine.title", component: ProfilesView },
  // 同步文件点开后的四类独立查看器，仅作为二级页压栈，不进底部导航
  { key: PAGE_KEYS.imageViewer, titleKey: "menu.filePreview", component: ImageViewer },
  { key: PAGE_KEYS.textViewer, titleKey: "menu.filePreview", component: TextViewer },
  { key: PAGE_KEYS.audioPlayer, titleKey: "menu.filePreview", component: AudioPlayer },
  { key: PAGE_KEYS.videoPlayer, titleKey: "menu.filePreview", component: VideoPlayer },
  // 文档库六类：对应 Nas.Android views/doc 下的六个 Activity，仅移动端使用
  { key: PAGE_KEYS.docText, titleKey: "doc.text", component: DocText },
  { key: PAGE_KEYS.docImage, titleKey: "doc.image", component: DocImage },
  { key: PAGE_KEYS.docAudio, titleKey: "doc.audio", component: DocAudio },
  { key: PAGE_KEYS.docVideo, titleKey: "doc.video", component: DocVideo },
  { key: PAGE_KEYS.docOffice, titleKey: "doc.office", component: DocOffice },
  { key: PAGE_KEYS.docArchive, titleKey: "doc.archive", component: DocArchive },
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

export function findMenu(key) {
  return [...menuGroups.flatMap((group) => group.items), ...mobileMenuItems].find(
    (item) => item.key === key,
  );
}
