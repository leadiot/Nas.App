// 列表页通用状态机：分页、加载、错误、多选。
// 只负责数据与状态，不涉及任何表格渲染，渲染交给视图或 DataTable 组件。
import { computed, ref } from "vue";
import { errorCode, errorText } from "@/utils/format";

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
 * @param {boolean} [options.append] 追加模式：load 回到第一页并替换，loadMore 追加下一页（移动端触底加载）
 * @param {number} [options.maxPages] 追加模式最多加载页数，避免无限触底把内存撑爆
 */
export function useTable(options = {}) {
  const {
    fetcher,
    params = () => ({}),
    pageSize = 50,
    rowKey = "id",
    normalize = defaultNormalize,
    append = false,
    maxPages = 20,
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
  // 最近一次请求失败的结构化错误码（如 unauthorized），error 只保留展示文案
  const errorKind = ref("");
  const selectedIds = ref([]);
  // 请求序号：后发起的请求生效，过期响应直接丢弃
  let requestSeq = 0;

  const totalPages = computed(() =>
    Math.max(1, Math.ceil(total.value / size.value)),
  );
  const canPrev = computed(() => page.value > 1);
  const canNext = computed(() => page.value < totalPages.value);
  // 触底加载在总量很大时按页数封顶，后续让用户用搜索缩小范围。
  const canLoadMore = computed(
    () => append && page.value < Math.min(totalPages.value, maxPages),
  );
  const allSelected = computed(
    () =>
      items.value.length > 0 &&
      selectedIds.value.length === items.value.length,
  );

  // silent 为 true 时不切换加载态、失败也不清空列表，用于轮询刷新
  // merge 为 true 时把结果追加到现有列表，用于触底加载
  async function requestPage(targetPage, { silent = false, merge = false } = {}) {
    const seq = ++requestSeq;

    if (!silent) {
      loading.value = true;
      error.value = "";
      errorKind.value = "";
    }

    try {
      const result = await fetcher({ ...params(), page: targetPage, limit: size.value });
      // 期间又发起了新请求，丢弃过期响应，避免旧页覆盖或混入新列表
      if (seq !== requestSeq) {
        return false;
      }

      const data = normalize(result);
      const next = data.items ?? [];
      items.value = merge ? [...items.value, ...next] : next;
      total.value = Number(data.total ?? 0);

      const ids = new Set(items.value.map((item) => item[rowKey]));
      selectedIds.value = selectedIds.value.filter((id) => ids.has(id));
      return true;
    } catch (e) {
      if (seq !== requestSeq) {
        return false;
      }

      if (!silent) {
        error.value = errorText(e);
        errorKind.value = errorCode(e);
        if (!merge) {
          items.value = [];
          total.value = 0;
          selectedIds.value = [];
        }
      }
      return false;
    } finally {
      if (!silent) {
        loading.value = false;
      }
    }
  }

  async function load(options = {}) {
    if (append) {
      page.value = 1;
    }
    return requestPage(page.value, options);
  }

  // 追加模式下静默刷新「已加载的全部页」（轮询用），避免 load() 把列表退回第一页。
  // silent 语义与 requestPage 一致：不切换 loading/error，失败也保留现有列表。
  async function refreshAll() {
    if (!append) {
      return load({ silent: true });
    }

    const lastPage = Math.min(page.value, maxPages);
    const seq = ++requestSeq;
    try {
      const collected = [];
      for (let current = 1; current <= lastPage; current += 1) {
        const result = await fetcher({
          ...params(),
          page: current,
          limit: size.value,
        });
        // 期间发起了新请求，丢弃这次过期结果
        if (seq !== requestSeq) {
          return false;
        }

        const data = normalize(result);
        collected.push(...(data.items ?? []));
        if (current === lastPage) {
          total.value = Number(data.total ?? 0);
        }
      }

      items.value = collected;
      const ids = new Set(items.value.map((item) => item[rowKey]));
      selectedIds.value = selectedIds.value.filter((id) => ids.has(id));
      return true;
    } catch {
      return false;
    }
  }

  // 触底追加下一页；仅追加模式可用
  async function loadMore() {
    if (!canLoadMore.value || loading.value) {
      return;
    }

    const next = page.value + 1;
    const ok = await requestPage(next, { merge: true });
    if (ok) {
      page.value = next;
    }
  }

  // 条件变更后回到第一页
  function search() {
    page.value = 1;
    return requestPage(1);
  }

  function changePage(offset) {
    const next = page.value + offset;
    if (next < 1 || next > totalPages.value) {
      return;
    }

    page.value = next;
    return requestPage(next);
  }

  function setPage(number) {
    page.value = Math.min(Math.max(1, number), totalPages.value);
    return requestPage(page.value);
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
    canLoadMore,
    // 状态
    loading,
    error,
    errorKind,
    // 选择
    selectedIds,
    allSelected,
    toggle,
    toggleAll,
    clearSelection,
    // 动作
    load,
    loadMore,
    refreshAll,
    search,
    changePage,
    setPage,
  };
}
