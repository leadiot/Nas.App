// 远端目录浏览：目录栈、分页列表、选择与文件操作。
// 只负责状态与动作，布局与渲染由视图负责。
import { computed, ref } from "vue";
import { save } from "@tauri-apps/plugin-dialog";
import {
  remoteCreateFolder,
  remoteDelete,
  remoteDownload,
  remoteList,
  remoteRename,
} from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";

const COLUMN_DEFAULTS = [
  { key: "name", label: "common.name", width: 0, class: "cell-name" },
  { key: "type", label: "common.type", width: 100 },
  { key: "size", label: "common.size", width: 100 },
  { key: "modified", label: "common.modified", width: 180 },
];

/**
 * @param {Object} options
 * @param {string} options.space 远端空间标识：devices / public / secret
 * @param {() => string} [options.secret] 私密空间令牌读取函数
 * @param {() => void} [options.onUnauthorized] 收到 401 时的回调（如重新锁定）
 */
export function useRemoteExplorer(options = {}) {
  const { space, secret = () => "", onUnauthorized } = options;

  const stack = ref([{ id: "", name: "" }]);
  const keyword = ref("");
  const key = ref("");
  const busy = ref(false);
  const notice = ref("");
  const dialog = ref(null);
  const dialogValue = ref("");

  const current = computed(() => stack.value[stack.value.length - 1]);

  const table = useTable({
    fetcher: ({ dirId, key: searchKey, page, limit }) =>
      remoteList(space, dirId, page, limit, secret(), searchKey),
    params: () => ({ dirId: current.value.id, key: key.value }),
    pageSize: PAGE.SIZE,
  });

  const selectedItems = computed(() =>
    table.items.value.filter((item) => table.selectedIds.value.includes(item.id)),
  );

  function errorText(e) {
    return e instanceof Error ? e.message : String(e);
  }

  function fail(e) {
    const message = errorText(e);
    table.error.value = message;
    if (message.includes("401")) {
      onUnauthorized?.();
    }
  }

  async function load() {
    await table.load();
    if (table.error.value.includes("401")) {
      onUnauthorized?.();
    }
  }

  function reset() {
    stack.value = [{ id: "", name: "" }];
    keyword.value = "";
    key.value = "";
    notice.value = "";
    dialog.value = null;
    return table.setPage(1);
  }

  function enter(item) {
    if (item.type !== FILE_TYPE.DIR) {
      return;
    }

    stack.value.push({ id: item.id, name: item.name });
    keyword.value = "";
    key.value = "";
    notice.value = "";
    return table.setPage(1);
  }

  function goTo(index) {
    if (index >= stack.value.length - 1) {
      return;
    }

    stack.value = stack.value.slice(0, index + 1);
    keyword.value = "";
    key.value = "";
    notice.value = "";
    return table.setPage(1);
  }

  const canGoUp = computed(() => stack.value.length > 1);

  // 层级较深时只展示根目录与当前目录，中间层级用省略号折叠
  const crumbs = computed(() => {
    const list = stack.value;
    const last = list.length - 1;

    if (list.length <= 2) {
      return list.map((node, index) => ({
        id: node.id,
        name: node.name,
        index,
        gap: false,
        current: index === last,
      }));
    }

    return [
      { id: list[0].id, name: list[0].name, index: 0, gap: false, current: false },
      { id: "gap", name: "", index: 0, gap: true, current: false },
      { id: list[last].id, name: list[last].name, index: last, gap: false, current: true },
    ];
  });

  function goUp() {
    return goTo(stack.value.length - 2);
  }

  function applySearch() {
    key.value = keyword.value.trim();
    return table.setPage(1);
  }

  function clearSearch() {
    if (!keyword.value && !key.value) {
      return;
    }

    keyword.value = "";
    key.value = "";
    return table.setPage(1);
  }

  function openCreate() {
    dialog.value = {
      mode: "create",
      title: t("files.newFolder"),
      confirmText: t("files.create"),
    };
    dialogValue.value = "";
  }

  function openRename() {
    const item = selectedItems.value[0];
    if (selectedItems.value.length !== 1 || !item) {
      return;
    }

    dialog.value = {
      mode: "rename",
      title: t("common.rename"),
      confirmText: t("common.save"),
    };
    dialogValue.value = item.name;
  }

  function openDelete() {
    if (selectedItems.value.length === 0) {
      return;
    }

    dialog.value = {
      mode: "delete",
      title: t("common.delete"),
      confirmText: t("common.delete"),
    };
  }

  function closeDialog() {
    if (!busy.value) {
      dialog.value = null;
    }
  }

  async function confirmDialog() {
    const mode = dialog.value?.mode;
    if (!mode) {
      return;
    }

    busy.value = true;
    table.error.value = "";
    notice.value = "";

    try {
      if (mode === "create") {
        await remoteCreateFolder(space, current.value.id || "0", dialogValue.value);
        notice.value = t("files.remote.folderCreated");
      } else if (mode === "rename") {
        const item = selectedItems.value[0];
        await remoteRename(space, item.id, dialogValue.value);
        notice.value = t("files.remote.renameSuccess");
      } else {
        await remoteDelete(space, [...table.selectedIds.value]);
        notice.value = t("files.remote.deleteSuccess");
      }

      dialog.value = null;
      table.clearSelection();
      await load();
    } catch (e) {
      fail(e);
    } finally {
      busy.value = false;
    }
  }

  async function download() {
    const item = selectedItems.value[0];
    if (selectedItems.value.length !== 1 || !item || item.type === FILE_TYPE.DIR) {
      return;
    }

    const dot = item.name.lastIndexOf(".");
    const extension = dot > 0 ? item.name.slice(dot + 1) : "";

    busy.value = true;
    table.error.value = "";
    notice.value = "";

    try {
      // 与回收站导出保持一致：先弹出另存为对话框选择保存位置
      const target = await save({
        defaultPath: item.name,
        filters: extension
          ? [{ name: extension.toUpperCase(), extensions: [extension] }]
          : undefined,
      });
      if (!target) {
        return;
      }

      const path = await remoteDownload(
        item.id,
        item.name,
        Number(item.size ?? 0),
        target,
      );
      notice.value = t("files.remote.savedTo", { path });
      table.clearSelection();
    } catch (e) {
      fail(e);
    } finally {
      busy.value = false;
    }
  }

  function formatSize(size) {
    const value = Number(size ?? 0);
    if (!value) {
      return "—";
    }

    const units = ["B", "KB", "MB", "GB", "TB"];
    let result = value;
    let index = 0;
    while (result >= 1024 && index < units.length - 1) {
      result /= 1024;
      index += 1;
    }

    return `${result.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
  }

  function formatTime(item) {
    if (item.updateTimes) {
      return item.updateTimes;
    }
    if (!item.updateTime) {
      return "—";
    }

    return new Date(Number(item.updateTime) * 1000).toLocaleString();
  }

  const columnConfig = useColumnSettings(`${space}.columns`, COLUMN_DEFAULTS);

  return {
    // 目录栈
    stack,
    crumbs,
    canGoUp,
    // 数据与分页
    items: table.items,
    total: table.total,
    totalPages: table.totalPages,
    page: table.page,
    canPrev: table.canPrev,
    canNext: table.canNext,
    loading: table.loading,
    error: table.error,
    selectedIds: table.selectedIds,
    selectedItems,
    // 检索
    keyword,
    key,
    // 页面状态
    busy,
    notice,
    dialog,
    dialogValue,
    // 列配置
    columns: columnConfig.columns,
    visibleColumns: columnConfig.visibleColumns,
    loadColumns: columnConfig.load,
    toggleColumn: columnConfig.toggle,
    moveColumn: columnConfig.move,
    setColumnWidth: columnConfig.setWidth,
    resetColumns: columnConfig.reset,
    // 动作
    load,
    reset,
    enter,
    goTo,
    goUp,
    changePage: table.changePage,
    toggle: table.toggle,
    clearSelection: table.clearSelection,
    applySearch,
    clearSearch,
    openCreate,
    openRename,
    openDelete,
    closeDialog,
    confirmDialog,
    download,
    formatSize,
    formatTime,
  };
}
