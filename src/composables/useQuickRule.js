// 同步文件快捷加规则：桌面 / 移动共用同一套写入逻辑，只负责「生成 → 去重 → 追加 → 保存」。
// 规则写入当前同步目录，下次启动同步时生效；不触发扫描，也不自动打开编辑器。
import { ref } from "vue";
import { syncRuleList, syncRuleSave, syncStatus } from "@/api";
import { WATCH } from "@/enums";
import { t } from "@/i18n";
import { showToast } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import {
  appendRule,
  buildRuleFromEntry,
  hasRuleLine,
} from "@/composables/syncRuleText";

const KIND_LABEL = {
  ext: "sync.quickRule.ext",
  name: "sync.quickRule.name",
  path: "sync.quickRule.path",
  dir: "sync.quickRule.dir",
};

/**
 * 把某个同步文件条目转成排除规则并写入目录规则表。
 * @param {string} folderId 同步目录 id
 * @param {object} entry 文件 / 目录条目（含 name、path）
 * @param {"ext"|"name"|"path"|"dir"} kind 规则类型
 * @returns {Promise<boolean>} 是否成功写入
 */
export function useQuickRule() {
  const busy = ref(false);

  async function addRule(folderId, entry, kind) {
    if (!folderId || busy.value) return false;

    // 与编辑器一致：同步运行中不允许改规则，先提示到列表暂停同步。
    try {
      const status = await syncStatus(1, 0);
      const item = (status?.items ?? []).find((row) => String(row.folderId) === String(folderId));
      if (item?.watch === WATCH.RUNNING) {
        showToast(t("sync.quickRule.running"), "error");
        return false;
      }
    } catch {
      // 状态查询失败不阻断写入，后端保存仍会校验。
    }

    const rule = buildRuleFromEntry(entry, kind);
    if (!rule) {
      showToast(t("sync.quickRule.invalid"), "error");
      return false;
    }

    busy.value = true;
    try {
      const current = await syncRuleList(folderId);
      if (hasRuleLine(current, rule)) {
        showToast(t("sync.quickRule.duplicate", { rule }), "error");
        return false;
      }
      const comment = `# ${t("sync.quickRule.comment", {
        name: entry?.name ?? "",
        kind: t(KIND_LABEL[kind] ?? ""),
      })}`;
      await syncRuleSave(folderId, appendRule(current, rule, comment));
      showToast(t("sync.quickRule.added", { rule }), "success");
      return true;
    } catch (e) {
      showToast(errorText(e), "error");
      return false;
    } finally {
      busy.value = false;
    }
  }

  return { busy, addRule };
}
