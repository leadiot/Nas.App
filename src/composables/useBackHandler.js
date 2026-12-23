import { watch, onActivated, onBeforeUnmount, onDeactivated } from "vue";

/**
 * 移动端返回键消费栈，分两类消费方：
 * - overlay：弹层、全屏、编辑态、多选态等，顶栏返回按钮与系统返回键都会优先关闭；
 * - navigation：目录上移等页内导航，只归系统返回键消费，顶栏返回按钮直接退上一页面。
 *
 * 原生层（MainActivity）按系统返回键时调用 window.__nasHandleBack，由 MobileLayout
 * 转调到 consumeBack；顶栏返回按钮走 consumeOverlayBack。两类都从栈顶往下找第一个
 * 返回 true 的消费方，后注册（后打开）的压入栈顶，天然匹配视觉层级。
 *
 * 桌面端没有系统返回键，此栈不会被遍历；组件在桌面端注册的 handler 只是空转，无害。
 */
const stack = [];

/** 注册一个返回键消费函数，返回注销函数。kind: "overlay" | "navigation" */
export function registerBackHandler(handler, kind = "overlay") {
  const entry = { handler, kind };
  stack.push(entry);
  let removed = false;
  return function unregister() {
    if (removed) return;
    removed = true;
    const index = stack.indexOf(entry);
    if (index !== -1) stack.splice(index, 1);
  };
}

/**
 * 组件级返回键消费：visible 为真时把 close 注册进栈，为假或组件失活/卸载时移除。
 *
 * @param {import('vue').Ref | Function} visible 弹层/状态是否生效，传 ref 或 getter
 * @param {Function} close 消费返回键时调用的函数
 * @param {"overlay" | "navigation"} kind 消费类别，默认 overlay
 * @returns {Function} 手动注销函数
 */
export function useBackHandler(visible, close, kind = "overlay") {
  let unregister = null;

  const readVisible = () =>
    typeof visible === "function" ? visible() : visible.value;

  const attach = () => {
    if (unregister) return;
    if (!readVisible()) return;
    unregister = registerBackHandler(() => {
      close();
      return true;
    }, kind);
  };

  const detach = () => {
    if (unregister) {
      unregister();
      unregister = null;
    }
  };

  // 打开时注册、关闭时移除；immediate 覆盖初始即为打开态的场景
  watch(visible, (value) => {
    value ? attach() : detach();
  }, { immediate: true });

  // KeepAlive 缓存页失活时其弹层不可见，必须移出栈，避免按返回关掉看不见的弹层
  onActivated(attach);
  onDeactivated(detach);
  onBeforeUnmount(detach);

  return detach;
}

/** 从栈顶往下找第一个消费方；overlayOnly 为 true 时跳过 navigation 类消费方。 */
function consume(overlayOnly) {
  for (let i = stack.length - 1; i >= 0; i--) {
    const entry = stack[i];
    if (overlayOnly && entry.kind !== "overlay") continue;
    if (entry.handler()) return true;
  }
  return false;
}

/** 系统返回键：先关最上层弹层，再由 navigation 消费（如回上级目录）。 */
export function consumeBack() {
  return consume(false);
}

/** 顶栏返回按钮：只关弹层/退出编辑态，不消费目录上移，直接退上一个页面。 */
export function consumeOverlayBack() {
  return consume(true);
}
