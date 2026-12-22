// 同步文件快捷加规则：桌面 / 移动共用同一套写入逻辑，只负责「生成 → 去重 → 追加 → 保存」。
// 规则写入后立即生效（调度下轮读取），已上传文件默认不处理；可选立即提交一次后台扫描，不判断同步状态。
// 可选「同时删除」：按本次生成的规则批量入队删除日志，仅移除远端文件，不碰本地文件。
import { ref } from "vue";
import {
  syncRuleDeleteMatching,
  syncRuleDeletePreview,
  syncRuleList,
  syncRuleSave,
  syncScan,
  syncStatus,
} from "@/api";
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

const SCAN_POLL_MS = 400;
const SCAN_POLL_MAX = 75;
const SCAN_BUSY_HINTS = ["正在同步中", "正在执行手动任务", "网络不满足同步条件"];

function isScanBusy(message) {
  return SCAN_BUSY_HINTS.some((hint) => message.includes(hint));
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** 后台扫描提交后轮询目录的 manual 状态，扫描结束或超时即返回。 */
async function waitScan(folderId) {
  let sawRunning = false;
  for (let i = 0; i < SCAN_POLL_MAX; i += 1) {
    const status = await syncStatus(1, 0);
    const item = status?.items?.find((row) => String(row.folderId) === String(folderId));
    const manual = Number(item?.manual ?? 0);
    if (manual === 1) sawRunning = true;
    // 任务极快结束或状态未暴露时不要一直转圈，最多多观察几次。
    if (sawRunning && manual === 0) return true;
    if (!sawRunning && i >= 3) return true;
    await sleep(SCAN_POLL_MS);
  }
  return false;
}

/**
 * 把某个同步文件条目转成排除规则并写入目录规则表。
 * @param {string} folderId 同步目录 id
 * @param {object} entry 文件 / 目录条目（含 name、path、id）
 * @param {"ext"|"name"|"path"|"dir-any"|"dir-path"} kind 规则类型
 * @param {string} deleteRule 需要批量删除远端时传入本次生成的规则，空串表示不删除
 * @param {boolean} scanNow 是否在写入后提交一次后台扫描
 * @returns {Promise<boolean>} 是否成功写入
 */
export function useQuickRule() {
  const busy = ref(false);
  const scanning = ref(false);

  /** 预览本次规则命中的台账数量；失败时已弹错误提示，返回 null。 */
  async function previewDelete(folderId, rule) {
    try {
      return await syncRuleDeletePreview(folderId, rule);
    } catch (e) {
      showToast(errorText(e), "error");
      return null;
    }
  }

  async function addRule(folderId, entry, kind, deleteRule = "", scanNow = false) {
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

      // 勾选删除：按本次规则批量入队，仅移除远端文件；失败不回滚规则，单独提示。
      let queued = 0;
      if (deleteRule) {
        try {
          const result = await syncRuleDeleteMatching(folderId, deleteRule);
          queued = Number(result?.queued ?? 0);
        } catch (e) {
          showToast(t("sync.quickRule.deleteFailed", { error: errorText(e) }), "error");
        }
      }

      showToast(
        queued > 0
          ? t("sync.quickRule.addedWithDelete", { rule, count: queued })
          : t("sync.quickRule.added", { rule }),
        "success",
      );

      // 立即扫描：sync_scan 只提交后台任务，前端轮询 manual 状态给出 loading 反馈。
      if (scanNow) {
        scanning.value = true;
        try {
          await syncScan(folderId);
          const done = await waitScan(folderId);
          showToast(
            t(done ? "sync.quickRule.scanned" : "sync.quickRule.scanPending"),
            done ? "success" : "info",
          );
        } catch (e) {
          const message = errorText(e);
          if (isScanBusy(message)) {
            showToast(t("sync.quickRule.scanSkipped", { reason: message }), "info");
          } else {
            showToast(t("sync.quickRule.scanFailed", { error: message }), "error");
          }
        } finally {
          scanning.value = false;
        }
      }
      return true;
    } catch (e) {
      showToast(errorText(e), "error");
      return false;
    } finally {
      busy.value = false;
    }
  }

  return { busy, scanning, previewDelete, addRule };
}
