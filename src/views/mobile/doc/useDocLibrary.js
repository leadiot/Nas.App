// 文档库共享逻辑：按 kind 分页列举远端文件、目录栈、搜索，以及按类型打开查看器。
// 对应 Nas.Android DocXxxActivity 的 loadAction / selectItem，六个页面只传入配置。
import { computed, ref } from "vue";
import { docList, remoteDownloadUrl, remoteMediaUrl } from "@/api";
import { useTable } from "@/composables/useTable";
import { usePageToast } from "@/composables/useToast";
import { FILE_TYPE, PAGE } from "@/enums";
import { t } from "@/i18n";
import { setMobileTitle } from "@/mobileNav";
import { goTo } from "@/navigate";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { resolveMediaEntries } from "@/views/common/mediaEntries";
import { recordAccess } from "@/views/common/openFile";

/**
 * @param {Object} options
 * @param {number} options.kind FILE_KIND 类型值（30/41/42/43/50/60）
 * @param {"text"|"image"|"audio"|"video"|"unsupported"} options.viewer 文件打开方式
 */
export function useDocLibrary({ kind, viewer }) {
  const stack = ref([{ id: "0", name: "" }]);
  const keyword = ref("");
  const key = ref("");
  const notice = ref("");
  const opening = ref(false);

  const current = computed(() => stack.value[stack.value.length - 1]);

  const table = useTable({
    fetcher: ({ dirId, key: searchKey, page, limit }) =>
      docList(kind, dirId, page, limit, searchKey),
    params: () => ({ dirId: current.value.id, key: key.value }),
    pageSize: PAGE.SIZE,
    append: true,
  });

  usePageToast({ error: table.error, notice });

  const canGoUp = computed(() => stack.value.length > 1);

  // 层级较深时只保留根与当前层，中间折叠（对齐远端空间页）
  const crumbs = computed(() => {
    const list = stack.value;
    const last = list.length - 1;
    if (list.length <= 2) {
      return list.map((node, index) => ({ ...node, index, gap: false, current: index === last }));
    }
    return [
      { ...list[0], index: 0, gap: false, current: false },
      { id: "gap", name: "", index: 0, gap: true, current: false },
      { ...list[last], index: last, gap: false, current: true },
    ];
  });

  function load() {
    return table.load();
  }

  function reset() {
    stack.value = [{ id: "0", name: "" }];
    keyword.value = "";
    key.value = "";
    notice.value = "";
    return table.setPage(1);
  }

  function enter(item) {
    if (item.type !== FILE_TYPE.DIR) {
      return;
    }
    stack.value.push({ id: item.id, name: item.name });
    keyword.value = "";
    key.value = "";
    return table.setPage(1);
  }

  function jumpTo(index) {
    if (index >= stack.value.length - 1) {
      return;
    }
    stack.value = stack.value.slice(0, index + 1);
    keyword.value = "";
    key.value = "";
    return table.setPage(1);
  }

  function goUp() {
    return jumpTo(stack.value.length - 2);
  }

  function applySearch() {
    key.value = keyword.value.trim();
    return table.setPage(1);
  }

  function clearSearch() {
    keyword.value = "";
    key.value = "";
    return table.setPage(1);
  }

  async function open(row) {
    if (row.type === FILE_TYPE.DIR) {
      enter(row);
      return;
    }
    if (viewer === "unsupported") {
      notice.value = t("doc.unsupported");
      return;
    }
    if (opening.value) {
      return;
    }

    opening.value = true;
    try {
      if (viewer === "text") {
        // 文本内容不在此预取，交给 TextViewer 激活时按 resId 经 Rust 代理懒加载。
        recordAccess({
          resType: 1,
          resId: row.id,
          kind: kind,
          name: row.name,
          path: row.path,
          realPath: row.id,
        });
        openFilePreview({ kind: "text", path: "", name: row.name, resId: row.id, local: false });
        setMobileTitle(row.name);
        goTo(VIEWER_PAGE_KEYS.text);
        return;
      }

      // 媒体文件：只预取当前项附近的少量邻居，并小批量解析下载地址；
      // 不再一次并发请求整目录 50 个地址（打开单文件会被无关请求拖慢）。
      const siblings = table.items.value.filter((item) => item.type !== FILE_TYPE.DIR);
      const rows = siblings.length ? siblings : [row];
      const at = Math.max(0, rows.findIndex((item) => item.id === row.id));
      const urlOf = viewer === "image" ? remoteMediaUrl : remoteDownloadUrl;
      const resolved = await resolveMediaEntries(rows, urlOf, at);
      recordAccess({
        resType: 1,
        resId: row.id,
        kind: kind,
        name: row.name,
        path: row.path,
        realPath: row.id,
      });
      openFilePreview(
        { kind: viewer, path: resolved.entries[resolved.index].path, name: row.name },
        resolved.entries,
      );
      setMobileTitle(row.name);
      goTo(VIEWER_PAGE_KEYS[viewer]);
    } catch {
      notice.value = t("doc.openFailed");
    } finally {
      opening.value = false;
    }
  }

  return {
    stack,
    keyword,
    key,
    notice,
    opening,
    current,
    crumbs,
    canGoUp,
    items: table.items,
    loading: table.loading,
    error: table.error,
    canNext: table.canNext,
    canLoadMore: table.canLoadMore,
    load,
    loadMore: table.loadMore,
    enter,
    goUp,
    jumpTo,
    applySearch,
    clearSearch,
    open,
  };
}
