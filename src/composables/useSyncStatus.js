/**
 * 同步目录状态轮询：桌面 / 移动端同步目录列表共用。
 * 固定 5 秒拉取一次全量状态；KeepAlive 页面在失活时自行 stop，卸载时自动清理。
 * 顺带轮询同步闸门状态，供列表展示「网络/退避导致暂停」的顶部提示。
 */
import { computed, onBeforeUnmount, ref } from "vue";
import { syncNetState, syncStatus } from "@/api";
import { t } from "@/i18n";
import { WATCH } from "@/enums";

const WATCH_TEXT = {
  [WATCH.IDLE]: "sync.tasks.state.pending",
  [WATCH.RUNNING]: "sync.tasks.state.running",
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

const GATE_BANNER_TEXT = {
  offline: "sync.gate.bannerOffline",
  metered: "sync.gate.bannerMetered",
  degraded: "sync.gate.bannerDegraded",
};

/** 状态文案：供直接持有 status 对象的列表行使用。 */
export function watchStatusText(status) {
  const key = WATCH_TEXT[status?.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

/** 闸门暂停提示文案：未暂停或原因未知时返回空串。 */
export function gateBannerText(gate) {
  const key = GATE_BANNER_TEXT[gate?.reason];
  return key ? t(key) : "";
}

export function useSyncStatus({ interval = 5000 } = {}) {
  const folderStatus = ref({});
  const gateState = ref(null);
  let timer = null;

  async function refreshGate() {
    try {
      gateState.value = await syncNetState();
    } catch {
      gateState.value = null;
    }
  }

  async function refreshStatus() {
    const status = await syncStatus(1, 0);
    const map = {};
    for (const item of status?.items ?? []) {
      map[String(item.folderId)] = item;
    }
    folderStatus.value = map;
    await refreshGate();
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

  const gateBlocked = computed(() => !!gateState.value?.blocked);
  const gateBanner = computed(() => gateBannerText(gateState.value));

  onBeforeUnmount(stopStatusTimer);

  return {
    folderStatus,
    gateState,
    gateBlocked,
    gateBanner,
    refreshStatus,
    refreshGate,
    startStatusTimer,
    stopStatusTimer,
    statusOf,
    isRunning,
    statusText,
  };
}
