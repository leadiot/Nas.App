import HomeView from "@/views/HomeView.vue";
import LocalView from "@/views/LocalView.vue";
import DeviceSpaceView from "@/views/DeviceSpaceView.vue";
import PublicSpaceView from "@/views/PublicSpaceView.vue";
import PrivateView from "@/views/PrivateView.vue";
import RecycleView from "@/views/RecycleView.vue";
import FoldersView from "@/views/FoldersView.vue";
import SyncView from "@/views/SyncView.vue";
import LogsView from "@/views/LogsView.vue";
import NotesView from "@/views/NotesView.vue";
import TextpadView from "@/views/TextpadView.vue";
import GtdView from "@/views/GtdView.vue";
import ImageView from "@/views/ImageView.vue";
import AudioView from "@/views/AudioView.vue";
import VideoView from "@/views/VideoView.vue";
import BrowserView from "@/views/BrowserView.vue";
import SettingsView from "@/views/SettingsView.vue";
import AboutView from "@/views/AboutView.vue";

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
      { key: "devices", titleKey: "menu.devices", component: DeviceSpaceView },
      { key: "public", titleKey: "menu.public", component: PublicSpaceView },
      { key: "private", titleKey: "menu.private", component: PrivateView },
      { key: "recycle", titleKey: "menu.recycle", component: RecycleView },
    ],
  },
  {
    titleKey: "menu.group.tools",
    items: [
      { key: "notes", titleKey: "menu.notes", component: NotesView },
      { key: "textpad", titleKey: "menu.textpad", component: TextpadView },
      { key: "gtd", titleKey: "menu.gtd", component: GtdView },
      { key: "image", titleKey: "menu.image", component: ImageView },
      { key: "audio", titleKey: "menu.audio", component: AudioView },
      { key: "video", titleKey: "menu.video", component: VideoView },
      { key: "browser", titleKey: "menu.browser", component: BrowserView },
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

export function findMenu(key) {
  return menuGroups.flatMap((group) => group.items).find((item) => item.key === key);
}
