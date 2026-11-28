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
import AudioViewer from "@/views/mobile/viewer/AudioViewer.vue";
import VideoPlayer from "@/views/mobile/viewer/VideoPlayer.vue";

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
  { key: "remote", titleKey: "mobile.nav.remote", component: RemoteMobileView },
  { key: "mine", titleKey: "mine.title", component: ProfilesView },
  // 同步文件点开后的四类独立查看器，仅作为二级页压栈，不进底部导航
  { key: "imageViewer", titleKey: "menu.filePreview", component: ImageViewer },
  { key: "textViewer", titleKey: "menu.filePreview", component: TextViewer },
  { key: "audioViewer", titleKey: "menu.filePreview", component: AudioViewer },
  { key: "videoPlayer", titleKey: "menu.filePreview", component: VideoPlayer },
];

export function findMenu(key) {
  return [...menuGroups.flatMap((group) => group.items), ...mobileMenuItems].find(
    (item) => item.key === key,
  );
}
