import { onActivated, onBeforeUnmount, onDeactivated, onMounted, reactive } from "vue";

/**
 * 页面元数据注册中心 —— 宿主 chrome（appbar / 分段 / 全局通知）的唯一运行时来源。
 *
 * 职责边界：
 *   - 真实移动端页面里的 ScPage 通过 usePageMeta 注册「当前页的运行时元数据」；
 *   - 未使用 ScPage 的遗留页由 mobileNav 的 MOBILE_PAGES.meta 提供静态默认值；
 *   - MobileLayout 只消费「已激活且 ownerKey === currentPage.key」的注册项，
 *     KeepAlive 缓存页失活即让出，避免多个实例同时注入顶栏。
 *
 * 刻意不导入 mobileNav，避免与导航模块形成循环引用。
 */
const state = reactive({
  key: "",
  getMeta: null,
});

export const pageMetaState = state;

export function registerPageMeta(key, getMeta) {
  state.key = key;
  state.getMeta = getMeta;
}

/** 仅当自己仍是 owner 时清空：切换顺序上旧页 deactivate 可能晚于新页 activate。 */
export function clearPageMeta(key) {
  if (state.key !== key) return;
  state.key = "";
  state.getMeta = null;
}

/**
 * 在组件 setup 中注册当前页元数据。
 *
 * @param {() => string} getKey 页面 key（与 MobileLayout 的 :key 一致）
 * @param {() => object} getMeta 返回元数据的函数。宿主在 computed 中调用它，
 *        因此页面内 ref / computed / slot 的变化会自动触发宿主重渲染。
 * @param {() => boolean} enabled 是否注册（ScDemo 等独立预览实例传 false）
 */
export function usePageMeta(getKey, getMeta, enabled = () => true) {
  // 激活时固化 key：导航切换后 currentPage.key 会先变成新页，旧页 deactivate
  // 若再取 getKey() 会拿到新页 key，误把新页刚注册的元数据清掉。
  let ownerKey = "";
  const activate = () => {
    if (!enabled()) return;
    ownerKey = getKey();
    registerPageMeta(ownerKey, getMeta);
  };
  const deactivate = () => clearPageMeta(ownerKey);

  onMounted(activate);
  onActivated(activate);
  onDeactivated(deactivate);
  onBeforeUnmount(deactivate);
}

/** 动态标题覆盖（setMobileTitle 的存储；导航切换时由 mobileNav 清空）。 */
export const pageTitleOverride = reactive({ value: "" });

export function setPageTitleOverride(text) {
  pageTitleOverride.value = text || "";
}

export function resetPageTitleOverride() {
  pageTitleOverride.value = "";
}
