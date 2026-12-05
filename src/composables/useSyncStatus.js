/**
 * 同步目录状态轮询：桌面 / 移动端同步目录列表共用。
 * 固定 5 秒拉取一次全量状态；KeepAlive 页面在失活时自行 stop，卸载时自动清理。
 */
import { onBeforeUnmount, ref } from "vue";
import { syncStatus } from "@/api";
import { t } from "@/i18n";
import { WATCH } from "@/enums";

const WATCH_TEXT = {
  [WATCH.IDLE]: "sync.tasks.state.pending",
  [WATCH.RUNNING]: "sync.tasks.state.running",
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

/** 状态文案：供直接持有 status 对象的列表行使用。 */
export function watchStatusText(status) {
  const key = WATCH_TEXT[status?.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

export function useSyncStatus({ interval = 5000 } = {}) {
  const folderStatus = ref({});
  let timer = null;

  async function refreshStatus() {
    const status = await syncStatus(1, 0);
    const map = {};
    for (const item of status?.items ?? []) {
      map[String(item.folderId)] = item;
    }
    folderStatus.value = map;
  }

  function startStatusTimer() {
    if (timer) return;
    timer = setInterval(() => {
      refreshStatus().catch(() => {});
    }, interval);
  }

  function stopStatusTimer() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function statusOf(id) {
    return folderStatus.value[String(id)] ?? null;
  }

  function isRunning(row) {
    return statusOf(row?.id)?.watch === WATCH.RUNNING;
  }

  function statusText(row) {
    return watchStatusText(statusOf(row?.id));
  }

  onBeforeUnmount(stopStatusTimer);

  return { folderStatus, refreshStatus, startStatusTimer, stopStatusTimer, statusOf, isRunning, statusText };
}
