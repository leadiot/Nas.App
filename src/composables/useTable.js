// 列表页通用状态机：分页、加载、错误、多选。
// 只负责数据与状态，不涉及任何表格渲染，渲染交给视图或 DataTable 组件。
import { computed, ref } from "vue";

// 把不同接口的返回结构归一为 { items, total }
// 兼容：{ items, total }、{ items, totalItems }、纯数组
function defaultNormalize(result) {
  if (Array.isArray(result)) {
    return { items: result, total: result.length };
  }

  const items = result?.items ?? [];
  const total = Number(result?.total ?? result?.totalItems ?? items.length);
  return { items, total };
}

/**
 * @param {Object} options
 * @param {(params: Object) => Promise<any>} options.fetcher 必填，接收合并后的查询参数
 * @param {() => Object} [options.params] 额外的查询参数构造器，每次请求时调用
 * @param {number} [options.pageSize]
 * @param {string} [options.rowKey] 选择集使用的唯一键，默认 id
 * @param {(result: any) => { items: any[], total: number }} [options.normalize]
 */
export function useTable(options = {}) {
  const {
    fetcher,
    params = () => ({}),
    pageSize = 50,
    rowKey = "id",
    normalize = defaultNormalize,
  } = options;

  if (typeof fetcher !== "function") {
    throw new Error("useTable: fetcher is required");
  }

  const items = ref([]);
  const total = ref(0);
  const page = ref(1);
  const size = ref(pageSize);
  const loading = ref(false);
  const error = ref("");
  const selectedIds = ref([]);

  const totalPages = computed(() =>
    Math.max(1, Math.ceil(total.value / size.value)),
  );
  const canPrev = computed(() => page.value > 1);
  const canNext = computed(() => page.value < totalPages.value);
  const allSelected = computed(
    () =>
      items.value.length > 0 &&
      selectedIds.value.length === items.value.length,
  );

  // silent 为 true 时不切换加载态、失败也不清空列表，用于轮询刷新
  async function load(options = {}) {
    const silent = options?.silent === true;
    if (!silent) {
      loading.value = true;
      error.value = "";
    }

    try {
      const result = await fetcher({ ...params(), page: page.value, limit: size.value });
      const data = normalize(result);
      items.value = data.items ?? [];
      total.value = Number(data.total ?? 0);

      const ids = new Set(items.value.map((item) => item[rowKey]));
      selectedIds.value = selectedIds.value.filter((id) => ids.has(id));
    } catch (e) {
      if (!silent) {
        error.value = e instanceof Error ? e.message : String(e);
        items.value = [];
        total.value = 0;
        selectedIds.value = [];
      }
    } finally {
      if (!silent) {
        loading.value = false;
      }
    }
  }

  // 条件变更后回到第一页
  function search() {
    page.value = 1;
    return load();
  }

  function changePage(offset) {
    const next = page.value + offset;
    if (next < 1 || next > totalPages.value) {
      return;
    }

    page.value = next;
    return load();
  }

  function setPage(number) {
    page.value = Math.min(Math.max(1, number), totalPages.value);
    return load();
  }

  function toggle(item) {
    const id = item[rowKey];
    const index = selectedIds.value.indexOf(id);
    if (index >= 0) {
      selectedIds.value.splice(index, 1);
    } else {
      selectedIds.value.push(id);
    }
  }

  function toggleAll() {
    selectedIds.value = allSelected.value
      ? []
      : items.value.map((item) => item[rowKey]);
  }

  function clearSelection() {
    selectedIds.value = [];
  }

  return {
    // 数据
    items,
    total,
    totalPages,
    // 分页
    page,
    pageSize: size,
    canPrev,
    canNext,
    // 状态
    loading,
    error,
    // 选择
    selectedIds,
    allSelected,
    toggle,
    toggleAll,
    clearSelection,
    // 动作
    load,
    search,
    changePage,
    setPage,
  };
}
