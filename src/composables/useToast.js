// 跨端轻提示：统一收集 error / notice，由 ToastHost 展示（桌面端与移动端共用）。
import { reactive, readonly, watch } from "vue";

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
 * 把页面的 error / notice 引用接到 Toast，桌面端与移动端统一生效。
 * 展示后清空原引用，避免 KeepAlive 页面切回时重复弹出旧消息。
 * 表单字段级校验错误请不要接入，保留在模板内联展示即可。
 */
export function usePageToast(messages = {}) {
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
}
