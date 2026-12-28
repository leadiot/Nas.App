// 文件级标签与备注的独立窗口状态：两个弹层各自持有显隐，避免共用窗口造成入口混淆。
import { ref } from "vue";

/**
 * 标签与备注分别以独立窗口打开，共享同一批目标文件 ID。
 * 备注仅支持单文件；调用方在批量场景只应打开 tags 模式。
 */
export function useFileMetaWindow() {
  const metaIds = ref([]);
  const metaName = ref("");
  const tagsOpen = ref(false);
  const remarkOpen = ref(false);

  function openMetaWindow(ids, name = "", mode = "tags") {
    metaIds.value = [...new Set((Array.isArray(ids) ? ids : [ids]).map(String).filter(Boolean))];
    metaName.value = name || "";
    if (mode === "remark") {
      tagsOpen.value = false;
      remarkOpen.value = true;
    } else {
      remarkOpen.value = false;
      tagsOpen.value = true;
    }
  }

  return { metaIds, metaName, tagsOpen, remarkOpen, openMetaWindow };
}
