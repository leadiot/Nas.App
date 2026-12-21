// 文档库浏览（桌面端）：按 kind 分页列举远端文档。
// 数据源与移动端 useDocLibrary 一致（docList），但桌面端列表仅为同一类型文档，
// 没有目录概念——固定根目录 "0"，不维护目录栈、不支持进入子目录。
// 文件打开由视图层处理；本 composable 只负责状态与动作，不渲染 UI。
import { ref } from "vue";
import { docList } from "@/api";
import { useTable } from "@/composables/useTable";
import { PAGE } from "@/enums";
import { formatSize } from "@/utils/format";

// 文档库固定四列，不提供列设置（精简），与桌面端远端文件页保持一致的信息结构。
const COLUMN_DEFAULTS = [
  { key: "name", label: "common.field.name", width: 0, class: "cell-name" },
  { key: "type", label: "common.field.type", width: 100 },
  { key: "size", label: "common.field.size", width: 100 },
  { key: "modified", label: "common.field.modified", width: 180 },
];

export function useDocExplorer({ kind }) {
  const keyword = ref("");
  const key = ref("");

  const table = useTable({
    fetcher: ({ key: searchKey, page, limit }) =>
      docList(kind, "0", page, limit, searchKey),
    params: () => ({ key: key.value }),
    pageSize: PAGE.SIZE,
    append: false,
  });

  function load() {
    return table.load();
  }

  function applySearch() {
    key.value = keyword.value.trim();
    return table.setPage(1);
  }

  function clearSearch() {
    if (!keyword.value && !key.value) return;
    keyword.value = "";
    key.value = "";
    return table.setPage(1);
  }

  function formatTime(item) {
    if (item.updateTimes) return item.updateTimes;
    if (!item.updateTime) return "—";
    return new Date(Number(item.updateTime) * 1000).toLocaleString();
  }

  return {
    columns: COLUMN_DEFAULTS,
    items: table.items,
    total: table.total,
    totalPages: table.totalPages,
    page: table.page,
    canPrev: table.canPrev,
    canNext: table.canNext,
    loading: table.loading,
    error: table.error,
    keyword,
    key,
    load,
    changePage: table.changePage,
    applySearch,
    clearSearch,
    formatSize,
    formatTime,
  };
}
