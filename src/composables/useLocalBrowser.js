// 本地目录浏览：当前路径、上级、条目与存储根限制。
// 同步目录选择、媒体浏览等场景共用，只负责状态与导航，不涉及界面。
import { computed, ref } from "vue";
import { localList, localRoots } from "@/api";
import { errorText } from "@/utils/format";

export function useLocalBrowser() {
  const path = ref("");
  const parent = ref("");
  const entries = ref([]);
  const roots = ref([]);
  const loading = ref(false);
  const error = ref("");

  /** 去掉末尾分隔符，便于和存储根比较（保留 "/" 这类单字符根）。 */
  function normalizePath(value) {
    const text = String(value ?? "");
    return text.length > 1 ? text.replace(/[\\/]+$/, "") : text;
  }

  /**
   * 已处于存储根（内部存储、外置卡或磁盘根）时禁止再向上。
   * 根列表尚未加载时退回 parent 判断，保证浏览类场景维持原有行为。
   */
  const canGoUp = computed(() => {
    const current = normalizePath(path.value);
    if (!current) {
      return false;
    }
    if (roots.value.length === 0) {
      return !!parent.value;
    }
    return !roots.value.some((root) => normalizePath(root) === current);
  });

  /** 加载可跳转的存储根，供目录选择器展示磁盘/存储卷。 */
  async function loadRoots() {
    try {
      roots.value = (await localRoots()) ?? [];
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /** 列出目录；path 为空时由后端回落到用户主目录。失败保留原路径并写入 error。 */
  async function open(target = "") {
    loading.value = true;
    error.value = "";

    try {
      const result = await localList(target);
      path.value = result.path;
      parent.value = result.parent;
      entries.value = result.entries ?? [];
    } catch (e) {
      error.value = errorText(e);
      entries.value = [];
    } finally {
      loading.value = false;
    }
  }

  function enter(entry) {
    if (entry?.isDir) {
      open(entry.path);
    }
  }

  function up() {
    if (canGoUp.value) {
      open(parent.value);
    }
  }

  function refresh() {
    if (path.value) {
      open(path.value);
    }
  }

  /** 清空浏览状态，用于切换到没有本地目录的数据源（如相册备份）。 */
  function reset() {
    path.value = "";
    parent.value = "";
    entries.value = [];
    error.value = "";
    loading.value = false;
  }

  return {
    path,
    parent,
    entries,
    roots,
    loading,
    error,
    canGoUp,
    loadRoots,
    open,
    enter,
    up,
    refresh,
    reset,
  };
}
