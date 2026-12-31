// 桌面端文件拖拽投放：Tauri 拦截系统拖放并下发路径（HTML5 drop 在 webview 里拿不到真实路径），
// 移动端没有该能力，注册直接跳过；KeepAlive 缓存的页面只在激活时响应投放。
import { onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import { isMobile } from "@/platform";

/**
 * @param {Object} options
 * @param {(paths: string[]) => void} options.onDrop 投放文件回调，参数为本地绝对路径
 */
export function useFileDrop({ onDrop } = {}) {
  const dragging = ref(false);
  // 页面被 KeepAlive 缓存后仍在监听，未激活时必须忽略投放，避免多个空间同时响应
  const active = ref(true);
  let unlisten = null;

  onActivated(() => {
    active.value = true;
  });

  onDeactivated(() => {
    active.value = false;
    dragging.value = false;
  });

  onMounted(async () => {
    if (isMobile()) {
      return;
    }
    try {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      unlisten = await getCurrentWebview().onDragDropEvent(handleEvent);
    } catch (e) {
      // 浏览器预览态或权限缺失时没有拖放事件，仅记录，不影响其它上传入口
      console.warn("文件拖放监听注册失败：", e);
    }
  });

  function handleEvent({ payload }) {
    if (!active.value) {
      return;
    }
    if (payload?.type === "enter" || payload?.type === "over") {
      dragging.value = true;
      return;
    }
    if (payload?.type === "leave") {
      dragging.value = false;
      return;
    }
    if (payload?.type === "drop") {
      dragging.value = false;
      const paths = (payload.paths || []).filter(Boolean);
      if (paths.length) {
        onDrop?.(paths);
      }
    }
  }

  onBeforeUnmount(() => {
    unlisten?.();
    unlisten = null;
  });

  return { dragging };
}
