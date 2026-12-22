// 同步文件快捷加规则：桌面 / 移动共用同一套写入逻辑，只负责「生成 → 去重 → 追加 → 保存」。
// 规则写入当前同步目录，下次启动同步时生效；不触发扫描，也不自动打开编辑器、不判断同步状态。
// 可选「同时删除」：加规则成功后入队一条删除日志，仅移除远端文件，不碰本地文件。
import { ref } from "vue";
import { syncRuleDeleteFile, syncRuleList, syncRuleSave } from "@/api";
import { t } from "@/i18n";
import { showToast } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import {
  appendRule,
  buildRuleFromEntry,
  hasRuleLine,
  ruleTimePrefix,
} from "@/composables/syncRuleText";

const KIND_LABEL = {
  ext: "sync.quickRule.ext",
  name: "sync.quickRule.name",
  path: "sync.quickRule.path",
  "dir-any": "sync.quickRule.dirAny",
  "dir-path": "sync.quickRule.dirPath",
};

/**
 * 把某个同步文件条目转成排除规则并写入目录规则表。
 * @param {string} folderId 同步目录 id
 * @param {object} entry 文件 / 目录条目（含 name、path、id）
 * @param {"ext"|"name"|"path"|"dir-any"|"dir-path"} kind 规则类型
 * @param {boolean} deleteRemote 是否同时入队删除日志移除远端文件
 * @returns {Promise<boolean>} 是否成功写入
 */
export function useQuickRule() {
  const busy = ref(false);

  async function addRule(folderId, entry, kind, deleteRemote = false) {
    if (!folderId || busy.value) return false;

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
      const comment = `# ${ruleTimePrefix()} ${t("sync.quickRule.comment", {
        name: entry?.name ?? "",
        kind: t(KIND_LABEL[kind] ?? ""),
      })}`;
      await syncRuleSave(folderId, appendRule(current, rule, comment));

      // 勾选用到删除：入队删除日志，仅移除远端文件；失败不回滚规则，单独提示。
      let removed = false;
      if (deleteRemote && entry?.id) {
        try {
          removed = await syncRuleDeleteFile(folderId, String(entry.id));
        } catch {
          showToast(t("sync.quickRule.deleteFailed"), "error");
        }
      }

      showToast(
        removed
          ? t("sync.quickRule.addedWithDelete", { rule })
          : t("sync.quickRule.added", { rule }),
        "success",
      );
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
