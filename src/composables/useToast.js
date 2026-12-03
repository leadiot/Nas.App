// 移动端轻提示：统一收集 error / notice，由 ToastHost 展示。
import { reactive, readonly, watch } from "vue";
import { isMobile } from "@/platform";

const DURATION = 2800;
const MAX_ITEMS = 3;

const state = reactive({ items: [] });
export const toasts = readonly(state);
let seq = 0;

function dismiss(id) {
  const index = state.items.findIndex((item) => item.id === id);
  if (index >= 0) {
    state.items.splice(index, 1);
  }
}

export function showToast(message, type = "info") {
  if (!message) {
    return;
  }

  const id = ++seq;
  state.items.push({ id, message: String(message), type });
  if (state.items.length > MAX_ITEMS) {
    state.items.splice(0, state.items.length - MAX_ITEMS);
  }
  setTimeout(() => dismiss(id), DURATION);
}

export function toastError(message) {
  showToast(message, "error");
}

export function toastSuccess(message) {
  showToast(message, "success");
}

export function dismissToast(id) {
  dismiss(id);
}

/**
 * 把页面的 error / notice 引用接到 Toast，默认仅在移动端生效；
 * 桌面页面可通过 desktop: true 显式启用，不影响其他桌面页面的内联提示。
 * 展示后清空原引用，避免 KeepAlive 页面切回时重复弹出旧消息。
 * 返回是否启用了 Toast，供共享页面决定隐藏内联提示。
 */
export function usePageToast(messages = {}, { desktop = false } = {}) {
  const mobile = isMobile();
  if (!mobile && !desktop) {
    return false;
  }

  for (const [type, source] of Object.entries(messages)) {
    if (!source) {
      continue;
    }

    watch(source, (value) => {
      if (!value) {
        return;
      }

      if (type === "notice") {
        toastSuccess(value);
      } else {
        toastError(value);
      }
      source.value = "";
    });
  }

  return true;
}
