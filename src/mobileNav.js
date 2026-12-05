import { computed, defineAsyncComponent, reactive } from "vue";
import { APP_PAGE_KEYS, DOC_PAGE_KEYS, PAGE_KEYS, VIEWER_KEYS } from "@/pageKeys";
import { findMenu } from "@/desktopNav";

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
const AppNotesView = page(() => import("@/views/mobile/app/notes/AppNotesView.vue"));
const AppGtdView = page(() => import("@/views/mobile/app/gtd/AppGtdView.vue"));
const AppContactsView = page(() => import("@/views/mobile/app/contacts/AppContactsView.vue"));
const AppSmsView = page(() => import("@/views/mobile/app/sms/AppSmsView.vue"));
const AppTotpView = page(() => import("@/views/mobile/app/otp/AppTotpView.vue"));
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
 * 分区与桌面菜单分组不同（“工具 / 系统”在移动端合并为“我的”），因此单独声明，
 * 页面键复用 desktopNav.js，组件与部分标题替换为移动端独立实现（远端空间页、
 * 同步文件、日志视图各有专属移动版；sync 在桌面是「同步任务」，在移动端
 * 是「同步文件」——浏览同步目录的本地文件）。desktopNav.js 会经菜单页间接反向引用本模块
 * （menu → 页面 → navigate → mobileNav），所以分区必须惰性构建，
 * 不能在模块顶层读取菜单。
 */
const SECTION_DEFS = [
  {
    key: PAGE_KEYS.home,
    titleKey: "menu.home",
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
    ],
  },
  {
    key: PAGE_KEYS.folders,
    titleKey: "mobile.nav.folders",
    icon: "nav-folders",
    pages: [PAGE_KEYS.folders],
    // 同步文件点开后按类型压入独立查看器页，返回回到文件列表（对齐原生 Activity 返回栈）
    extras: [PAGE_KEYS.sync, PAGE_KEYS.logs, ...VIEWER_KEYS],
  },
  {
    key: PAGE_KEYS.remote,
    titleKey: "mobile.nav.remote",
    icon: "nav-remote",
    pages: [PAGE_KEYS.remote],
    extras: [PAGE_KEYS.devices, PAGE_KEYS.public, PAGE_KEYS.secret, PAGE_KEYS.trash],
  },
  {
    key: PAGE_KEYS.mine,
    titleKey: "mobile.nav.mine",
    icon: "nav-mine",
    pages: [PAGE_KEYS.mine],
    extras: [PAGE_KEYS.notes, PAGE_KEYS.gtd, PAGE_KEYS.about, PAGE_KEYS.bind],
  },
];

// 部分页面桌面与移动端实现不同：键取自 desktopNav.js，组件换成移动端页面
const MOBILE_COMPONENTS = {
  [PAGE_KEYS.bind]: MobileBindView,
  [PAGE_KEYS.home]: MobileHomeView,
  [PAGE_KEYS.folders]: FoldersView,
  [PAGE_KEYS.notes]: AppNotesView,
  [PAGE_KEYS.gtd]: AppGtdView,
  [PAGE_KEYS.contacts]: AppContactsView,
  [PAGE_KEYS.sms]: AppSmsView,
  [PAGE_KEYS.totp]: AppTotpView,
  [PAGE_KEYS.devices]: DeviceView,
  [PAGE_KEYS.public]: PublicView,
  [PAGE_KEYS.secret]: SecretView,
  [PAGE_KEYS.trash]: TrashView,
  [PAGE_KEYS.sync]: SyncView,
  [PAGE_KEYS.logs]: LogsView,
  // 四类查看器：desktopNav.js 默认注册桌面查看器，移动端覆盖为移动端沉浸式查看器
  [PAGE_KEYS.imageViewer]: ImageViewer,
  [PAGE_KEYS.textViewer]: TextViewer,
  [PAGE_KEYS.audioPlayer]: AudioPlayer,
  [PAGE_KEYS.videoPlayer]: VideoPlayer,
  // 文档库六类：desktopNav.js 默认注册桌面端 view，移动端覆盖为移动端组件
  [PAGE_KEYS.docText]: DocText,
  [PAGE_KEYS.docImage]: DocImage,
  [PAGE_KEYS.docAudio]: DocAudio,
  [PAGE_KEYS.docVideo]: DocVideo,
  [PAGE_KEYS.docOffice]: DocOffice,
  [PAGE_KEYS.docArchive]: DocArchive,
};

// 桌面 menu.sync 是「同步任务」列表，移动端改为浏览目录文件，标题单独覆盖。
// 桌面菜单仍显示原标题，二级页顶栏与无障碍标签则用移动端标题。
const MOBILE_TITLES = {
  [PAGE_KEYS.bind]: "bind.title",
  [PAGE_KEYS.sync]: "menu.syncFiles",
  [PAGE_KEYS.notes]: "app.notes.title",
  // 文档库移动端顶栏沿用简短 doc.*，桌面端页面标题用 doc.*Title 传达集合概念
  [PAGE_KEYS.docText]: "doc.text",
  [PAGE_KEYS.docImage]: "doc.image",
  [PAGE_KEYS.docAudio]: "doc.audio",
  [PAGE_KEYS.docVideo]: "doc.video",
  [PAGE_KEYS.docOffice]: "doc.office",
  [PAGE_KEYS.docArchive]: "doc.archive",
};

function resolvePage(key) {
  const item = findMenu(key);
  if (!item) {
    return null;
  }

  const component = MOBILE_COMPONENTS[key];
  const titleKey = MOBILE_TITLES[key];
  if (!component && !titleKey) {
    return item;
  }

  return {
    ...item,
    ...(component ? { component } : {}),
    ...(titleKey ? { titleKey } : {}),
  };
}

let sections;

function buildSections() {
  if (!sections) {
    sections = SECTION_DEFS.map((section) => ({
      key: section.key,
      titleKey: section.titleKey,
      icon: section.icon,
      items: section.pages.map(resolvePage).filter(Boolean),
      extras: (section.extras ?? []).map(resolvePage).filter(Boolean),
    })).filter((section) => section.items.length > 0);
  }

  return sections;
}

const state = reactive({
  sectionKey: "",
  pageKey: "",
  // 二级页返回栈：每项记录 { key, sectionKey }。单一 backKey 在「首页→文本→查看器」
  // 这类多层压栈时会被覆盖，导致查看器返回后文本页丢失父级、标题回落到「首页」。
  history: [],
  // 预览页等二级页的动态标题（文件名），为空时用页面的 titleKey
  titleOverride: "",
});

export const mobileNav = state;

export const mobileSections = computed(buildSections);

export const currentSection = computed(() => {
  const list = buildSections();
  const matched = list.find((section) => section.key === state.sectionKey);
  if (matched) {
    return matched;
  }

  // sectionKey 与当前页面不同步时（状态被重置/重建），按 pageKey 反查所属分区，
  // 避免直接兜底到第一个分区（首页）造成"莫名回到首页"。
  return (
    list.find((section) =>
      [...section.items, ...section.extras].some((item) => item.key === state.pageKey),
    ) ?? list[0]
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
  state.titleOverride = "";
}

export function selectPage(key) {
  state.pageKey = key;
  state.history = [];
  state.titleOverride = "";
}

/** 从二级页返回上一层；支持「首页→文本→查看器」多层返回。 */
export function goBack() {
  const parent = state.history.pop();
  if (!parent) {
    return false;
  }

  state.pageKey = parent.key;
  state.sectionKey = parent.sectionKey;
  state.titleOverride = "";
  return true;
}

/** 二级页设置顶栏动态标题（如预览文件名），返回/切页时由导航统一清空。 */
export function setMobileTitle(text) {
  state.titleOverride = text || "";
}

/** 跨分区打开页面；Key 不存在时返回 false，便于调用方回退。二级页会记录返回目标。 */
export function openMobilePage(key) {
  // 查看器等二级页在多个分区都有注册时，优先使用当前分区，保证返回回到来源页
  const sections = buildSections();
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
