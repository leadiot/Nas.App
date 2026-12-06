import { watch, onActivated, onBeforeUnmount, onDeactivated } from "vue";

/**
 * 移动端系统返回键消费栈。
 *
 * 原生层（MainActivity）按系统返回键时调用 window.__nasHandleBack，由 MobileLayout
 * 转调到 consumeBack：从栈顶往下找第一个返回 true 的消费方，对应"最上层弹层先关闭"。
 * 后注册（后打开）的弹层压入栈顶，天然匹配视觉层级。
 *
 * 桌面端没有系统返回键，此栈不会被遍历；组件在桌面端注册的 handler 只是空转，无害。
 */
const stack = [];

/** 注册一个返回键消费函数，返回注销函数。 */
export function registerBackHandler(handler) {
  stack.push(handler);
  let removed = false;
  return function unregister() {
    if (removed) return;
    removed = true;
    const index = stack.indexOf(handler);
    if (index !== -1) stack.splice(index, 1);
  };
}

/**
 * 组件级返回键消费：visible 为真时把 close 注册进栈，为假或组件失活/卸载时移除。
 *
 * @param {import('vue').Ref | Function} visible 弹层是否可见，传 ref 或 getter
 * @param {Function} close 关闭当前弹层的函数（按返回键时调用）
 * @returns {Function} 手动注销函数
 */
export function useBackHandler(visible, close) {
  let unregister = null;

  const readVisible = () =>
    typeof visible === "function" ? visible() : visible.value;

  const attach = () => {
    if (unregister) return;
    if (!readVisible()) return;
    unregister = registerBackHandler(() => {
      close();
      return true;
    });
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

/** MobileLayout 调用：从栈顶往下找第一个消费方，返回是否已消费。 */
export function consumeBack() {
  for (let i = stack.length - 1; i >= 0; i--) {
    if (stack[i]()) return true;
  }
  return false;
}
