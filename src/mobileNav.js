import { computed, reactive } from "vue";
import DeviceMobileView from "@/views/mobile/remote/DeviceMobileView.vue";
import PublicMobileView from "@/views/mobile/remote/PublicMobileView.vue";
import SecretMobileView from "@/views/mobile/remote/SecretMobileView.vue";
import TrashMobileView from "@/views/mobile/remote/TrashMobileView.vue";
import { findMenu } from "@/menu";

/**
 * 移动端导航：底部固定 4 个入口，入口内页面用顶部分段切换。
 *
 * “同步目录”只保留列表：同步日志不占分段，作为二级页从列表“详情”压栈打开，
 * 顶栏显示页面标题与返回按钮（对齐原生 LogFileActivity）。
 * “远端文件”同理只保留入口列表，设备 / 公共 / 私密 / 回收站作为二级页打开。
 *
 * 分区与桌面菜单分组不同（“工具 / 系统”在移动端合并为“我的”），因此单独声明，
 * 页面键与标题复用 menu.js，空间页则替换为移动端实现。menu.js 会经菜单页
 * 间接反向引用本模块（menu → 页面 → navigate → mobileNav），所以分区必须
 * 惰性构建，不能在模块顶层读取菜单。
 */
const SECTION_DEFS = [
  { key: "home", titleKey: "menu.home", icon: "nav-home", pages: ["home"] },
  {
    key: "folders",
    titleKey: "mobile.nav.folders",
    icon: "nav-folders",
    pages: ["folders"],
    extras: ["logs"],
  },
  {
    key: "remote",
    titleKey: "mobile.nav.remote",
    icon: "nav-remote",
    pages: ["remote"],
    extras: ["devices", "public", "secret", "trash"],
  },
  {
    key: "mine",
    titleKey: "mobile.nav.mine",
    icon: "nav-mine",
    pages: ["mine"],
    extras: ["notes", "gtd", "about"],
  },
];

// 空间页桌面与移动端实现不同：键仍取自 menu.js，组件换成移动端页面
const MOBILE_COMPONENTS = {
  devices: DeviceMobileView,
  public: PublicMobileView,
  secret: SecretMobileView,
  trash: TrashMobileView,
};

function resolvePage(key) {
  const item = findMenu(key);
  if (!item) {
    return null;
  }

  const component = MOBILE_COMPONENTS[key];
  return component ? { ...item, component } : item;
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
  backKey: "",
});

export const mobileNav = state;

export const mobileSections = computed(buildSections);

export const currentSection = computed(() => {
  const list = buildSections();

  return list.find((section) => section.key === state.sectionKey) ?? list[0];
});

export const currentPage = computed(() => {
  const section = currentSection.value;
  const pages = [...section.items, ...section.extras];

  return pages.find((item) => item.key === state.pageKey) ?? section.items[0];
});

export function selectSection(section) {
  state.sectionKey = section.key;
  state.pageKey = section.items[0].key;
  state.backKey = "";
}

export function selectPage(key) {
  state.pageKey = key;
  state.backKey = "";
}

/** 从二级页返回入口页。 */
export function goBack() {
  if (!state.backKey) {
    return false;
  }

  state.pageKey = state.backKey;
  state.backKey = "";
  return true;
}

/** 跨分区打开页面；Key 不存在时返回 false，便于调用方回退。二级页会记录返回目标。 */
export function openMobilePage(key) {
  const section = buildSections().find((item) =>
    [...item.items, ...item.extras].some((entry) => entry.key === key),
  );

  if (!section) {
    return false;
  }

  const isExtra = section.extras.some((item) => item.key === key);
  if (!isExtra) {
    state.backKey = "";
  } else if (state.pageKey !== key) {
    const inSection = [...section.items, ...section.extras].some(
      (item) => item.key === state.pageKey,
    );
    // 从分区外（如首页）打开时，返回到该分区的入口页
    state.backKey = inSection ? state.pageKey : section.items[0].key;
  }

  state.sectionKey = section.key;
  state.pageKey = key;

  return true;
}
