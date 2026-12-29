/**
 * 首页快捷入口个性化（双端共享）：本地数据库持久化显隐 / 置顶 / 自定义顺序 / 使用频次。
 * 偏好存 nas_cfg_quick_entry（managed 区分显式保存与自动统计），排序方式存 scm_config；
 * 目录来自 appCatalog，按当前平台过滤；浏览器预览无 Tauri 运行时时回退 localStorage。
 */
import { computed, reactive, ref } from "vue";
import {
  getSetting,
  quickEntriesList,
  quickEntriesSave,
  quickEntriesUsageReset,
  quickEntryUse,
  setSetting,
} from "@/api";
import { PREVIEW_MODE, resolveAppPlatform } from "@/platform";
import { availableApps } from "@/views/common/appCatalog";

export const QUICK_SORT_KEY = "quickEntries.sort";
export const QUICK_SORT_MODES = ["default", "frequency", "recent", "custom"];
export const HOME_GRID_LIMIT = 12;
const PREVIEW_KEY = "quickEntries.prefs";

const sortMode = ref("default");
const states = reactive({});
const ready = ref(false);
let loadTask = null;
let pending = Promise.resolve();
let currentPlatform = "desktop";

function defaultState(index) {
  return {
    managed: false,
    visible: true,
    pinned: false,
    sortOrder: index,
    useCount: 0,
    lastUseTime: 0,
  };
}

/** 当前端可用的应用目录（platform 可选，未传则用启动时解析的平台）。 */
export function availableQuickEntries(platform) {
  return availableApps(platform === undefined ? currentPlatform : platform);
}

function normalizeSort(mode) {
  return QUICK_SORT_MODES.includes(mode) ? mode : "default";
}

function readPreview() {
  try {
    const raw = window.localStorage.getItem(PREVIEW_KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw);
    sortMode.value = normalizeSort(parsed.sort);
    if (parsed.states && typeof parsed.states === "object") {
      Object.entries(parsed.states).forEach(([code, value]) => {
        states[code] = { ...defaultState(0), ...value };
      });
    }
  } catch {
    // 忽略预览存储异常
  }
}

function writePreview() {
  try {
    window.localStorage.setItem(
      PREVIEW_KEY,
      JSON.stringify({ sort: sortMode.value, states: { ...states } }),
    );
  } catch {
    // 忽略预览存储异常
  }
}

function applyRows(rows) {
  if (!Array.isArray(rows)) return;
  rows.forEach((row) => {
    if (!row?.code) return;
    states[row.code] = {
      managed: Boolean(row.managed),
      visible: row.visible !== false,
      pinned: Boolean(row.pinned),
      sortOrder: Number.isFinite(row.sortOrder) ? row.sortOrder : 0,
      useCount: Number(row.useCount) || 0,
      lastUseTime: Number(row.lastUseTime) || 0,
    };
  });
}

function load(force = false) {
  if (ready.value && !force) return Promise.resolve();
  if (loadTask) return loadTask;

  loadTask = (async () => {
    currentPlatform = await resolveAppPlatform();
    if (PREVIEW_MODE) {
      readPreview();
    } else {
      const [rows, savedSort] = await Promise.all([
        quickEntriesList().catch(() => []),
        getSetting(QUICK_SORT_KEY).catch(() => ""),
      ]);
      applyRows(rows);
      sortMode.value = normalizeSort(savedSort);
    }
    ready.value = true;
  })().finally(() => {
    loadTask = null;
  });

  return loadTask;
}

function entryState(code, index) {
  return states[code] || defaultState(index);
}

/** 生效的首页显示状态：显式管理过则依勾选，否则依目录 defaultVisible。 */
function effectiveVisible(entry) {
  const state = states[entry.code];
  return state?.managed ? state.visible !== false : entry.defaultVisible;
}

/**
 * 是否进入首页候选池：
 * - 默认 / 自定义：按生效显示状态；
 * - 频次 / 最近：勾选不生效，默认项 + 用户显式添加的项参与竞争。
 */
function isCandidate(entry, mode) {
  if (mode === "frequency" || mode === "recent") {
    return entry.defaultVisible || effectiveVisible(entry);
  }
  return effectiveVisible(entry);
}

/** 生成展示列表：置顶优先；同组内按所选方式稳定排序，并列按内置顺序。 */
function resolveEntries({ all = false, sort = sortMode.value } = {}) {
  const mode = normalizeSort(sort);
  const base = availableQuickEntries();
  const pool = all ? base : base.filter((entry) => isCandidate(entry, mode));
  const list = pool.map((entry) => {
    const state = entryState(entry.code, entry.index);
    return {
      ...entry,
      ...state,
      visible: effectiveVisible(entry),
      index: entry.index,
    };
  });

  list.sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    if (mode === "frequency" && a.useCount !== b.useCount) {
      return b.useCount - a.useCount;
    }
    if (mode === "recent" && a.lastUseTime !== b.lastUseTime) {
      return b.lastUseTime - a.lastUseTime;
    }
    if (mode === "custom" && a.sortOrder !== b.sortOrder) {
      return a.sortOrder - b.sortOrder;
    }
    return a.index - b.index;
  });

  return all ? list : list.slice(0, HOME_GRID_LIMIT);
}

function setSort(mode) {
  const next = normalizeSort(mode);
  const prev = sortMode.value;
  sortMode.value = next;
  if (PREVIEW_MODE) {
    writePreview();
    return Promise.resolve();
  }
  return setSetting(QUICK_SORT_KEY, next).catch(() => {
    sortMode.value = prev;
  });
}

function saveLayout(items) {
  const patches = items.map((item) => ({
    code: String(item.code),
    visible: item.visible !== false,
    pinned: Boolean(item.pinned),
    sortOrder: Number(item.sortOrder) || 0,
  }));
  patches.forEach((item) => {
    states[item.code] = { ...entryState(item.code, 0), ...item, managed: true };
  });
  if (PREVIEW_MODE) {
    writePreview();
    return Promise.resolve();
  }
  pending = pending
    .catch(() => {})
    .then(() => quickEntriesSave(patches))
    .catch(() => {});
  return pending;
}

function resetUsage() {
  Object.values(states).forEach((item) => {
    item.useCount = 0;
    item.lastUseTime = 0;
  });
  if (PREVIEW_MODE) {
    writePreview();
    return Promise.resolve();
  }
  return quickEntriesUsageReset().catch(() => {});
}

/** 恢复默认布局与排序，不清空使用统计；只写当前平台目录内的项。 */
function resetDefaults() {
  const items = availableQuickEntries().map((entry) => ({
    code: entry.code,
    visible: entry.defaultVisible,
    pinned: false,
    sortOrder: entry.index,
  }));
  return Promise.all([saveLayout(items), setSort("default")]);
}

/** 导航埋点：只递增计数，不等待结果、不阻塞切页；失败时从数据库重载校准。 */
function trackUse(code) {
  if (!code) return;
  if (ready.value) {
    const entry = states[code] || defaultState(0);
    states[code] = {
      ...entry,
      useCount: (Number(entry.useCount) || 0) + 1,
      lastUseTime: Date.now(),
    };
    if (PREVIEW_MODE) {
      writePreview();
      return;
    }
  }
  quickEntryUse(code).catch(() => {
    load(true).catch(() => {});
  });
}

export function useQuickEntries() {
  return {
    sortMode: computed(() => sortMode.value),
    ready: computed(() => ready.value),
    load,
    resolveEntries,
    setSort,
    saveLayout,
    resetUsage,
    resetDefaults,
    trackUse,
    availableQuickEntries,
  };
}
