import HomeView from "@/views/desktop/home/HomeView.vue";
import RemoteMobileView from "@/views/mobile/remote/RemoteMobileView.vue";
import DeviceDesktopView from "@/views/desktop/remote/DeviceDesktopView.vue";
import PublicDesktopView from "@/views/desktop/remote/PublicDesktopView.vue";
import SecretDesktopView from "@/views/desktop/remote/SecretDesktopView.vue";
import TrashDesktopView from "@/views/desktop/remote/TrashDesktopView.vue";
import FoldersView from "@/views/desktop/local/FoldersView.vue";
import SyncView from "@/views/desktop/local/SyncView.vue";
import LogsView from "@/views/desktop/local/LogsView.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import ImagePlayerView from "@/views/desktop/viewer/ImagePlayerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import BrowserView from "@/views/BrowserView.vue";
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

export const menuGroups = [
  {
    titleKey: "",
    items: [{ key: "home", titleKey: "menu.home", component: HomeView, closable: false }],
  },
  {
    titleKey: "menu.group.sync",
    items: [
      { key: "folders", titleKey: "menu.folders", component: FoldersView },
      { key: "sync", titleKey: "menu.sync", component: SyncView },
      { key: "logs", titleKey: "menu.logs", component: LogsView },
    ],
  },
  {
    titleKey: "menu.group.remote",
    items: [
      // { key: "local", titleKey: "menu.local", component: LocalView },
      { key: "devices", titleKey: "menu.devices", component: DeviceDesktopView },
      { key: "public", titleKey: "menu.public", component: PublicDesktopView },
      { key: "secret", titleKey: "menu.secret", component: SecretDesktopView },
      { key: "trash", titleKey: "menu.trash", component: TrashDesktopView },
    ],
  },
  {
    titleKey: "menu.group.tools",
    items: [
      { key: "notes", titleKey: "menu.notes", component: NotesView },
      { key: "gtd", titleKey: "menu.gtd", component: GtdView },
      // { key: "textpad", titleKey: "menu.textpad", component: TextpadView },
      // { key: "textviewer", titleKey: "menu.textviewer", component: TextViewerView },
      // { key: "image", titleKey: "menu.image", component: ImagePlayerView },
      // { key: "audio", titleKey: "menu.audio", component: AudioPlayerView },
      // { key: "video", titleKey: "menu.video", component: VideoPlayerView },
      // { key: "browser", titleKey: "menu.browser", component: BrowserView },
    ],
  },
  {
    titleKey: "menu.group.system",
    items: [
      { key: "settings", titleKey: "menu.settings", component: SettingsView },
      { key: "about", titleKey: "menu.about", component: AboutView },
    ],
  },
];

export const defaultMenu = menuGroups[0].items[0];

// 移动端专属页面（远端文件入口、我的），不进桌面侧边菜单
export const mobileMenuItems = [
  // 绑定页：未绑定时可从「我的」进入；原生 BindActivity 是启动页
  { key: "bind", titleKey: "bind.title", closable: false },
  // 首页搜索栏压栈打开的独立搜索页，不进底部导航
  { key: "search", titleKey: "search.title", component: SearchView },
  { key: "remote", titleKey: "mobile.nav.remote", component: RemoteMobileView },
  { key: "mine", titleKey: "mine.title", component: ProfilesView },
  // 同步文件点开后的四类独立查看器，仅作为二级页压栈，不进底部导航
  { key: "imageViewer", titleKey: "menu.filePreview", component: ImageViewer },
  { key: "textViewer", titleKey: "menu.filePreview", component: TextViewer },
  { key: "audioPlayer", titleKey: "menu.filePreview", component: AudioPlayer },
  { key: "videoPlayer", titleKey: "menu.filePreview", component: VideoPlayer },
  // 文档库六类：对应 Nas.Android views/doc 下的六个 Activity，仅移动端使用
  { key: "docText", titleKey: "doc.text", component: DocText },
  { key: "docImage", titleKey: "doc.image", component: DocImage },
  { key: "docAudio", titleKey: "doc.audio", component: DocAudio },
  { key: "docVideo", titleKey: "doc.video", component: DocVideo },
  { key: "docOffice", titleKey: "doc.office", component: DocOffice },
  { key: "docArchive", titleKey: "doc.archive", component: DocArchive },
  // views/app 包迁移：全部应用入口及原生 app 子包对应的移动端页面
  { key: "appList", titleKey: "app.list", component: AppListView },
  { key: "contacts", titleKey: "quick.contacts", component: AppContactsView },
  { key: "sms", titleKey: "quick.sms", component: AppSmsView },
  { key: "totp", titleKey: "quick.totp", component: AppTotpView },
  { key: "calllog", titleKey: "app.calllog", component: AppCallLogView },
  { key: "music", titleKey: "quick.music", component: AppMusicHeaderView },
  { key: "musicDetail", titleKey: "app.music.songs", component: AppMusicDetailView },
  { key: "photo", titleKey: "app.photo", component: AppPhotoAlbumsView },
  { key: "photoImages", titleKey: "app.photo.images", component: AppPhotoImagesView },
  { key: "game2048", titleKey: "app.game2048", component: App2048View },
];

export function findMenu(key) {
  return [...menuGroups.flatMap((group) => group.items), ...mobileMenuItems].find(
    (item) => item.key === key,
  );
}
