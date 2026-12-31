// 远端目录浏览：目录栈、分页列表、选择与文件操作。
// 只负责状态与动作，布局与渲染由视图负责。
import { computed, ref } from "vue";
import {
  remoteCreateFolder,
  remoteDelete,
  remoteList,
  remoteRename,
} from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { remoteCapabilities } from "@/composables/useRemoteCapabilities";
import { useTable } from "@/composables/useTable";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE, ROOT_DIR_ID } from "@/enums";
import { isDirWriteBlocked, REMOTE_SPACES } from "@/composables/useRemoteCapabilities";
import {
  errorCode,
  errorText,
  formatSize,
  isUnauthorized,
  isUnauthorizedCode,
} from "@/utils/format";

// 远端空间首级路径导航的文案 key，与菜单 / 移动端标题一致（设备 / 公共 / 私密）
export const SPACE_LABEL_KEY = {
  [REMOTE_SPACES.DEVICES]: "menu.space.devices",
  [REMOTE_SPACES.PUBLIC]: "common.space.public",
  [REMOTE_SPACES.SECRET]: "common.space.secret",
};

const COLUMN_DEFAULTS = [
  { key: "name", label: "common.field.name", width: 0, class: "cell-name" },
  { key: "type", label: "common.field.type", width: 100 },
  { key: "size", label: "common.field.size", width: 100 },
  { key: "modified", label: "common.field.modified", width: 180 },
];

/**
 * @param {Object} options
 * @param {string} options.space 远端空间标识：devices / public / secret
 * @param {() => string} [options.secret] 私密空间令牌读取函数
 * @param {() => void} [options.onUnauthorized] 收到 401 时的回调（如重新锁定）
 * @param {boolean} [options.append] 追加模式：移动端触底加载，不分页
 * @param {boolean} [options.allowRootCreate] 允许在根目录新建（默认取空间能力表：公共 / 私密允许，设备只读）
 * @param {Array} [options.extraColumns] 附加列（如桌面端行尾操作列），按空间启用，不影响私密空间
 */
export function useRemoteExplorer(options = {}) {
  const {
    space,
    secret = () => "",
    onUnauthorized,
    append = false,
    allowRootCreate = remoteCapabilities(space).rootCreate,
    extraColumns = [],
  } = options;

  const stack = ref([{ id: "", name: "", label: "" }]);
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
    append,
  });

  const selectedItems = computed(() =>
    table.items.value.filter((item) => table.selectedIds.value.includes(item.id)),
  );

  function fail(e) {
    table.error.value = errorText(e);
    table.errorKind.value = errorCode(e);
    if (isUnauthorized(e)) {
      onUnauthorized?.();
    }
  }

  async function load() {
    await table.load();
    if (isUnauthorizedCode(table.errorKind.value)) {
      onUnauthorized?.();
    }
  }

  function reset() {
    stack.value = [{ id: "", name: "", label: "" }];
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

    stack.value.push({ id: item.id, name: item.name, label: item.label || "" });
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
    dialog.value = null;
    return table.setPage(1);
  }

  const canGoUp = computed(() => stack.value.length > 1);

  // 当前目录层级：空间根为 1，进入子目录逐级 +1（与路径层级同源，不额外持久化）
  const depth = computed(() => stack.value.length);
  // 本层目录自身只读：设备三级、公共 / 私密二级，不能新建 / 上传 / 移入
  const dirLocked = computed(() => isDirWriteBlocked(space, depth.value));

  // 通用建目录入口 /Api/NasResUpload/Folder/Create 在 dir_id=0 时定位对应空间根；
  // 设备根只读，公共与私密根允许新建，子目录按空间通用能力放行。
  const canCreate = computed(() => !dirLocked.value && (allowRootCreate || depth.value > 1));

  // 删除 / 改名仅作用于列表中的子项：设备空间根层级（各终端一级目录）只读；
  // 空间根节点本身不出现在列表中，服务端 NasResSpacePolicy 亦硬校验禁止删改。
  const caps = remoteCapabilities(space);
  const canModify = computed(() => caps.rename && caps.delete
    && !(space === REMOTE_SPACES.DEVICES && stack.value.length === 1));

  // 子项层级只读时仅目录受限：同层文件仍可删改 / 移出
  function isEntryLocked(item) {
    return item?.type === FILE_TYPE.DIR && isDirWriteBlocked(space, depth.value + 1);
  }

  // 单个条目是否可改名 / 删除 / 移出
  function canModifyEntry(item) {
    return Boolean(canModify.value && item && !isEntryLocked(item));
  }

  // 当前选择集是否整体可删改（工具条与移动入口共用）
  const canModifySelection = computed(() =>
    selectedItems.value.every((item) => !isEntryLocked(item)));

  // 完整层级交给 ScBreadcrumb，中间层级的折叠由组件内聚处理，此处不再各写一份
  const crumbs = computed(() => stack.value.map((node, index) => ({
    name: node.name,
    label: node.label || "",
    index,
    id: node.id,
    current: index === stack.value.length - 1,
  })));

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
    if (!canCreate.value) {
      return;
    }

    dialog.value = {
      mode: "create",
      title: t("files.action.newFolder"),
      confirmText: t("common.action.create"),
    };
    dialogValue.value = "";
  }

  function openRename() {
    const item = selectedItems.value[0];
    if (!canModify.value || selectedItems.value.length !== 1 || !item || !canModifyEntry(item)) {
      return;
    }

    dialog.value = {
      mode: "rename",
      title: t("common.action.rename"),
      confirmText: t("common.action.save"),
    };
    dialogValue.value = item.name;
  }

  function openDelete() {
    if (!canModify.value || selectedItems.value.length === 0
      || !selectedItems.value.every((item) => canModifyEntry(item))) {
      return;
    }

    dialog.value = {
      mode: "delete",
      title: t("common.action.delete"),
      confirmText: t("common.action.delete"),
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
        await remoteCreateFolder(space, current.value.id || ROOT_DIR_ID, dialogValue.value, secret());
        notice.value = t("files.remote.folderCreated");
      } else if (mode === "rename") {
        const item = selectedItems.value[0];
        await remoteRename(space, item.id, dialogValue.value);
        notice.value = t("files.remote.renameSuccess");
      } else if (mode === "delete") {
        await remoteDelete([...table.selectedIds.value]);
        notice.value = t("files.remote.deleteSuccess");
      } else {
        return;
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

  function formatTime(item) {
    if (item.modifyTimes) {
      return item.modifyTimes;
    }
    if (!item.modifyTime) {
      return "—";
    }

    return new Date(Number(item.modifyTime)).toLocaleString();
  }

  const columnConfig = useColumnSettings(`${space}.columns`, [
    ...COLUMN_DEFAULTS,
    ...extraColumns,
  ]);

  return {
    // 目录栈
    stack,
    current,
    crumbs,
    canGoUp,
    canCreate,
    canModify,
    canModifyEntry,
    canModifySelection,
    // 数据与分页
    items: table.items,
    total: table.total,
    totalPages: table.totalPages,
    page: table.page,
    canPrev: table.canPrev,
    canNext: table.canNext,
    canLoadMore: table.canLoadMore,
    loading: table.loading,
    error: table.error,
    selectedIds: table.selectedIds,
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
    loadMore: table.loadMore,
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
    formatSize,
    formatTime,
  };
}
