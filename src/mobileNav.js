import { computed, reactive } from "vue";
import { findMenu, menuGroups } from "@/menu";

/**
 * 移动端导航状态：底部导航为菜单分组，分组内页面用顶部分段切换。
 *
 * 分区由 menu.js 派生，新增菜单页无需维护第二份清单。menu.js 会经菜单页间接
 * 反向引用本模块（menu → 页面 → navigate → mobileNav），因此分区必须惰性构建，
 * 不能在模块顶层读取 menuGroups。
 */
let sections;

function buildSections() {
  if (!sections) {
    sections = menuGroups.map((group) => ({
      key: group.items[0].key,
      titleKey: group.titleKey || group.items[0].titleKey,
      items: group.items,
    }));
  }

  return sections;
}

const state = reactive({
  sectionKey: "",
  pageKey: "",
});

export const mobileNav = state;

export const mobileSections = computed(buildSections);

export const currentSection = computed(() => {
  const list = buildSections();

  return list.find((section) => section.key === state.sectionKey) ?? list[0];
});

export const currentPage = computed(
  () => findMenu(state.pageKey) ?? currentSection.value.items[0],
);

export function selectSection(section) {
  state.sectionKey = section.key;
  state.pageKey = section.items[0].key;
}

export function selectPage(key) {
  state.pageKey = key;
}

/** 跨分区打开页面；Key 不存在时返回 false，便于调用方回退。 */
export function openMobilePage(key) {
  const section = buildSections().find((item) =>
    item.items.some((entry) => entry.key === key),
  );

  if (!section) {
    return false;
  }

  state.sectionKey = section.key;
  state.pageKey = key;

  return true;
}
