/**
 * 移动端左滑手势一次性引导。
 *
 * 由 ScSwipeRow 首次挂载时触发，全局只显示一次；用户点「知道了」或自行完成一次
 * 左滑后写入 localStorage，之后不再出现。纯客户端引导状态，不占服务端配置。
 */
import { ref } from "vue";

const STORAGE_KEY = "nas.swipe_hint_shown";
const DELAY_MS = 450;

export const swipeHintVisible = ref(false);
let initialized = false;
let timer = null;

function readShown() {
  try {
    return localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

function markShown() {
  try {
    localStorage.setItem(STORAGE_KEY, "1");
  } catch {
    // 隐私模式下不可写时，本次会话内仍只显示一次
  }
}

/** 首次出现左滑行时延迟弹出提示；非移动端壳层不触发、也不标记已读。 */
export function maybeShowSwipeHint() {
  if (initialized || readShown()) return;
  if (typeof document === "undefined" || !document.querySelector('[data-platform="mobile"]')) {
    return;
  }
  initialized = true;
  timer = setTimeout(() => {
    timer = null;
    swipeHintVisible.value = true;
  }, DELAY_MS);
}

/** 关闭引导并记住偏好。 */
export function dismissSwipeHint() {
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
  if (swipeHintVisible.value || initialized) markShown();
  swipeHintVisible.value = false;
}
