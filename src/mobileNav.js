import { computed, defineAsyncComponent, reactive } from "vue";
import { APP_PAGE_KEYS, DOC_PAGE_KEYS, PAGE_KEYS, VIEWER_KEYS } from "@/pageKeys";
import { resetPageTitleOverride, setPageTitleOverride } from "@/composables/pageMeta";

// 页面组件按需加载，与 desktopNav.js 一致：移动端二级页（查看器、文档库、app）
// 首次打开时才拉取对应 chunk，首屏只解析底部四个入口页。
const page = (loader) => defineAsyncComponent(loader);

const MobileBindView = page(() => import("@/views/mobile/login/BindView.vue"));
const DeviceView = page(() => import("@/views/mobile/remote/DeviceView.vue"));
const PublicView = page(() => import("@/views/mobile/remote/PublicView.vue"));
const SecretView = page(() => import("@/views/mobile/remote/SecretView.vue"));
const TrashView = page(() => import("@/views/mobile/remote/TrashView.vue"));
const SyncView = page(() => import("@/views/mobile/local/SyncView.vue"));
const LogsView = page(() => import("@/views/mobile/local/LogsView.vue"));
const FoldersView = page(() => import("@/views/mobile/local/FoldersView.vue"));
const MobileHomeView = page(() => import("@/views/mobile/home/HomeView.vue"));
const RemoteView = page(() => import("@/views/mobile/remote/RemoteView.vue"));
const ProfilesView = page(() => import("@/views/mobile/profiles/ProfilesView.vue"));
const SearchView = page(() => import("@/views/mobile/search/SearchView.vue"));
const AppNotesView = page(() => import("@/views/mobile/app/notes/AppNotesView.vue"));
const AppGtdView = page(() => import("@/views/mobile/app/gtd/AppGtdView.vue"));
const AppListView = page(() => import("@/views/mobile/app/AppListView.vue"));
const AppContactsView = page(() => import("@/views/mobile/app/contacts/AppContactsView.vue"));
const AppSmsView = page(() => import("@/views/mobile/app/sms/AppSmsView.vue"));
const AppTotpView = page(() => import("@/views/mobile/app/otp/AppTotpView.vue"));
// const AppCallLogView = page(() => import("@/views/mobile/app/calllog/AppCallLogView.vue"));
const AppMusicHeaderView = page(() => import("@/views/mobile/app/music/AppMusicHeaderView.vue"));
const AppMusicDetailView = page(() => import("@/views/mobile/app/music/AppMusicDetailView.vue"));
// const AppPhotoAlbumsView = page(() => import("@/views/mobile/app/photo/AppPhotoAlbumsView.vue"));
// const AppPhotoImagesView = page(() => import("@/views/mobile/app/photo/AppPhotoImagesView.vue"));
const App2048View = page(() => import("@/views/mobile/app/game2048/App2048View.vue"));
const ImageViewer = page(() => import("@/views/mobile/viewer/ImageViewerView.vue"));
const TextViewer = page(() => import("@/views/mobile/viewer/TextViewerView.vue"));
const AudioPlayer = page(() => import("@/views/mobile/viewer/AudioPlayerView.vue"));
const VideoPlayer = page(() => import("@/views/mobile/viewer/VideoPlayerView.vue"));
const DocText = page(() => import("@/views/mobile/doc/text/DocTextView.vue"));
const DocImage = page(() => import("@/views/mobile/doc/image/DocImageView.vue"));
const DocAudio = page(() => import("@/views/mobile/doc/audio/DocAudioView.vue"));
const DocVideo = page(() => import("@/views/mobile/doc/video/DocVideoView.vue"));
const DocOffice = page(() => import("@/views/mobile/doc/office/DocOfficeView.vue"));
const DocArchive = page(() => import("@/views/mobile/doc/archive/DocArchiveView.vue"));
// 关于页两端共用桌面实现
const AboutView = page(() => import("@/views/desktop/about/AboutView.vue"));
// sc 组件示例聚合页：两端共用，使用 ScPage
const ScGalleryView = page(() => import("@/views/common/scExamples/ScGalleryView.vue"));
const SharesView = page(() => import("@/views/common/SharesView.vue"));

/**
 * 移动端页面表：桌面端页面在 desktopNav.js 单独注册，这里只放移动端会导航到的条目。
 * 页面键与桌面共用 pageKeys.js；标题用于二级页顶栏，分区入口标题见 SECTION_DEFS。
 *
 * meta 是页面对宿主 chrome 的静态声明（缺省即宿主默认值）：
 *   chrome: "none" —— 沉浸式查看器，宿主让出 appbar / 分段 / 全局通知 / 底栏；
 *   padding: true  —— 未使用 ScPage 的遗留页，由宿主补一份常规内边距。
 * 运行时元数据（title / back / actions / segments / layout）由 ScPage 注册覆盖。
 */
const MOBILE_PAGES = {
  [PAGE_KEYS.bind]: { titleKey: "bind.base.title", component: MobileBindView, closable: false },
  [PAGE_KEYS.home]: { titleKey: "menu.nav.home", component: MobileHomeView, closable: false, meta: { padding: true } },
  [PAGE_KEYS.folders]: { titleKey: "menu.space.folders", component: FoldersView },
  // 桌面 menu.system.syncTasks 是「同步任务」列表，移动端改为浏览目录文件，标题单独使用 syncFiles
  [PAGE_KEYS.sync]: { titleKey: "menu.space.syncFiles", component: SyncView },
  [PAGE_KEYS.logs]: { titleKey: "menu.system.logs", component: LogsView },
  [PAGE_KEYS.devices]: { titleKey: "menu.space.devices", component: DeviceView },
  [PAGE_KEYS.public]: { titleKey: "common.space.public", component: PublicView },
  [PAGE_KEYS.secret]: { titleKey: "common.space.secret", component: SecretView },
  [PAGE_KEYS.trash]: { titleKey: "menu.space.trash", component: TrashView },
  [PAGE_KEYS.shares]: { titleKey: "share.myShares", component: SharesView },
  [PAGE_KEYS.notes]: { titleKey: "menu.app.notes", component: AppNotesView },
  [PAGE_KEYS.gtd]: { titleKey: "menu.app.gtd", component: AppGtdView },
  [PAGE_KEYS.contacts]: { titleKey: "menu.app.contacts", component: AppContactsView },
  [PAGE_KEYS.sms]: { titleKey: "menu.app.sms", component: AppSmsView },
  [PAGE_KEYS.totp]: { titleKey: "menu.app.totp", component: AppTotpView },
  [PAGE_KEYS.search]: { titleKey: "common.action.search", component: SearchView },
  [PAGE_KEYS.remote]: { titleKey: "menu.nav.remote", component: RemoteView },
  [PAGE_KEYS.mine]: { titleKey: "mine.base.title", component: ProfilesView },
  [PAGE_KEYS.about]: { titleKey: "menu.system.about", component: AboutView },
  [PAGE_KEYS.scGallery]: { titleKey: "menu.system.scGallery", component: ScGalleryView },
  // 四类查看器：移动端使用沉浸式查看器页（自绘顶栏，宿主不渲染 chrome）
  [PAGE_KEYS.imageViewer]: { titleKey: "menu.system.filePreview", component: ImageViewer, meta: { chrome: "none" } },
  [PAGE_KEYS.textViewer]: { titleKey: "menu.system.filePreview", component: TextViewer, meta: { chrome: "none" } },
  [PAGE_KEYS.audioPlayer]: { titleKey: "app.audioPlayer.title", component: AudioPlayer, meta: { chrome: "none" } },
  [PAGE_KEYS.videoPlayer]: { titleKey: "menu.system.filePreview", component: VideoPlayer, meta: { chrome: "none" } },
  // 文档库六类：移动端顶栏沿用简短 doc.*，桌面端页面标题用 doc.*Title 传达集合概念。
  [PAGE_KEYS.docText]: { titleKey: "common.type.text", component: DocText },
  [PAGE_KEYS.docImage]: { titleKey: "common.type.image", component: DocImage },
  [PAGE_KEYS.docAudio]: { titleKey: "common.type.audio", component: DocAudio },
  [PAGE_KEYS.docVideo]: { titleKey: "common.type.video", component: DocVideo },
  [PAGE_KEYS.docOffice]: { titleKey: "common.type.office", component: DocOffice },
  [PAGE_KEYS.docArchive]: { titleKey: "common.type.archive", component: DocArchive },
  // 全部应用入口及原生 app 子包对应的移动端页面
  [PAGE_KEYS.appList]: { titleKey: "menu.app.list", component: AppListView },
  // [PAGE_KEYS.calllog]: { titleKey: "menu.app.calllog", component: AppCallLogView },
  [PAGE_KEYS.music]: { titleKey: "menu.app.music", component: AppMusicHeaderView },
  [PAGE_KEYS.musicDetail]: { titleKey: "app.music.songs", component: AppMusicDetailView },
  // [PAGE_KEYS.photo]: { titleKey: "menu.app.photo", component: AppPhotoAlbumsView },
  // [PAGE_KEYS.photoImages]: { titleKey: "app.photo.images", component: AppPhotoImagesView },
  [PAGE_KEYS.game2048]: { titleKey: "menu.app.game2048", component: App2048View },
};

// 六类文档页与 app 包页面统一取自 pageKeys，避免多个文件各写一遍。
const DOC_KEYS = DOC_PAGE_KEYS;
const APP_KEYS = APP_PAGE_KEYS;

/**
 * 移动端导航：底部固定 4 个入口，入口内页面用顶部分段切换。
 *
 * “同步目录”只保留列表：「同步文件」由点击列表项压栈打开，用于浏览该目录的本地文件，
 * 「同步日志」从“详情”压栈打开，图片/文本/音频/视频各自作为独立查看器二级页压栈打开，
 * 都不占分段，作为二级页显示页面标题与返回按钮（对齐原生 ResLocalActivity /
 * LogFileActivity / 各类预览 Activity，返回后列表页仍保留目录层级）。
 * “远端文件”同理只保留入口列表，设备 / 公共 / 私密 / 回收站作为二级页打开。
 * “文档”不占底部导航：六类文档页从首页快捷入口压栈进入，文件再压入对应查看器，
 * 返回依次回到分类列表与首页（对齐原生每个 DocXxxActivity 作为独立页面）。
 *
 * 分区与桌面菜单分组不同（“工具 / 系统”在移动端合并为“我的”），因此单独声明。
 * 分区内所有页面都从 MOBILE_PAGES 解析，组件与标题不再依赖桌面菜单表。
 */
const SECTION_DEFS = [
  {
    key: PAGE_KEYS.home,
    titleKey: "menu.nav.home",
    icon: "nav-home",
    pages: [PAGE_KEYS.home],
    // 搜索页、六类文档页与文档内打开的查看器都作为首页二级页压栈，返回回到首页
    extras: [
      PAGE_KEYS.search,
      ...DOC_KEYS,
      ...VIEWER_KEYS,
      PAGE_KEYS.notes,
      PAGE_KEYS.gtd,
      ...APP_KEYS,
      // 分享管理：从「全部应用」页压栈进入，归属首页分区以便返回
      PAGE_KEYS.shares,
    ],
  },
  {
    key: PAGE_KEYS.folders,
    titleKey: "menu.nav.local",
    icon: "nav-folders",
    pages: [PAGE_KEYS.folders],
    // 同步文件点开后按类型压入独立查看器页，返回回到文件列表（对齐原生 Activity 返回栈）
    extras: [PAGE_KEYS.sync, PAGE_KEYS.logs, ...VIEWER_KEYS],
  },
  {
    key: PAGE_KEYS.remote,
    titleKey: "menu.nav.remote",
    icon: "nav-remote",
    pages: [PAGE_KEYS.remote],
    // 设备 / 公共 / 私密 / 回收站里打开的图片、文本、音视频查看器同样作为本分区二级页，
    // 返回回到来源空间；缺少这些键会让 openMobilePage 回退到首页分区，返回错误地落到首页。
    extras: [PAGE_KEYS.devices, PAGE_KEYS.public, PAGE_KEYS.secret, PAGE_KEYS.trash, ...VIEWER_KEYS],
  },
  {
    key: PAGE_KEYS.mine,
    titleKey: "menu.nav.mine",
    icon: "nav-mine",
    pages: [PAGE_KEYS.mine],
    extras: [PAGE_KEYS.notes, PAGE_KEYS.gtd, PAGE_KEYS.about, PAGE_KEYS.scGallery, PAGE_KEYS.bind],
  },
];

function resolvePage(key) {
  const item = MOBILE_PAGES[key];
  // meta 是宿主 chrome 的静态默认值；运行时由 ScPage 的 usePageMeta 覆盖。
  return item ? { key, ...item, meta: item.meta || {} } : null;
}

const sections = SECTION_DEFS.map((section) => ({
  key: section.key,
  titleKey: section.titleKey,
  icon: section.icon,
  items: section.pages.map(resolvePage).filter(Boolean),
  extras: (section.extras ?? []).map(resolvePage).filter(Boolean),
})).filter((section) => section.items.length > 0);

const state = reactive({
  sectionKey: "",
  pageKey: "",
  // 二级页返回栈：每项记录 { key, sectionKey }。单一 backKey 在「首页→文本→查看器」
  // 这类多层压栈时会被覆盖，导致查看器返回后文本页丢失父级、标题回落到「首页」。
  history: [],
  // 动态标题（预览文件名）改由 pageMeta 注册中心持有；此处不再重复状态。
});

export const mobileNav = state;

export const mobileSections = computed(() => sections);

export const currentSection = computed(() => {
  const matched = sections.find((section) => section.key === state.sectionKey);
  if (matched) {
    return matched;
  }

  // sectionKey 与当前页面不同步时（状态被重置/重建），按 pageKey 反查所属分区，
  // 避免直接兜底到第一个分区（首页）造成"莫名回到首页"。
  return (
    sections.find((section) =>
      [...section.items, ...section.extras].some((item) => item.key === state.pageKey),
    ) ?? sections[0]
  );
});

export const currentPage = computed(() => {
  const section = currentSection.value;
  const pages = [...section.items, ...section.extras];

  return pages.find((item) => item.key === state.pageKey) ?? section.items[0];
});

export function selectSection(section) {
  state.sectionKey = section.key;
  state.pageKey = section.items[0].key;
  state.history = [];
  resetPageTitleOverride();
}

export function selectPage(key) {
  state.pageKey = key;
  state.history = [];
  resetPageTitleOverride();
}

/** 从二级页返回上一层；支持「首页→文本→查看器」多层返回。 */
export function goBack() {
  const parent = state.history.pop();
  if (!parent) {
    return false;
  }

  state.pageKey = parent.key;
  state.sectionKey = parent.sectionKey;
  resetPageTitleOverride();
  return true;
}

/** 二级页设置顶栏动态标题（如预览文件名），返回/切页时由导航统一清空。 */
export function setMobileTitle(text) {
  setPageTitleOverride(text);
}

/** 跨分区打开页面；Key 不存在时返回 false，便于调用方回退。二级页会记录返回目标。 */
export function openMobilePage(key) {
  // 查看器等二级页在多个分区都有注册时，优先使用当前分区，保证返回回到来源页
  const inCurrent = sections.find(
    (item) =>
      item.key === state.sectionKey &&
      [...item.items, ...item.extras].some((entry) => entry.key === key),
  );
  const section =
    inCurrent ??
    sections.find((item) =>
      [...item.items, ...item.extras].some((entry) => entry.key === key),
    );

  if (!section) {
    return false;
  }

  const isExtra = section.extras.some((item) => item.key === key);
  if (!isExtra) {
    state.history = [];
  } else if (state.pageKey !== key) {
    const inSection = [...section.items, ...section.extras].some(
      (item) => item.key === state.pageKey,
    );
    // 从分区外（如首页）打开时，返回到该分区的入口页；
    // 否则压入当前页，保证连续两级返回（查看器→文本页→首页）。
    state.history.push(
      inSection
        ? { key: state.pageKey, sectionKey: state.sectionKey }
        : { key: section.items[0].key, sectionKey: section.key },
    );
  } else if (state.history.length === 0) {
    // 已经在二级页且返回栈为空（状态被重置/重建）：补上入口页，
    // 保持二级页语义（顶栏返回、隐藏底栏），避免回落成分区首页。
    state.history.push({ key: section.items[0].key, sectionKey: section.key });
  }

  state.sectionKey = section.key;
  state.pageKey = key;

  return true;
}
