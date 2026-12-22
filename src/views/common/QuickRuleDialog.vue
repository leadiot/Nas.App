<!--
 * QuickRuleDialog —— 同步文件快捷添加过滤规则的跨端共用弹窗。
 * 负责类型选择、规则预览、删除预览与二次确认；实际写入由 useQuickRule 完成。
 -->
<script setup>
import { computed, ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import { buildRuleFromEntry } from "@/composables/syncRuleText";
import { useQuickRule } from "@/composables/useQuickRule";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  folderId: { type: [String, Number], default: "" },
  entry: { type: Object, default: null },
});
const emit = defineEmits(["added"]);

const FILE_RULE_KINDS = [
  { key: "ext", labelKey: "sync.quickRule.ext" },
  { key: "name", labelKey: "sync.quickRule.name" },
  { key: "path", labelKey: "sync.quickRule.path" },
];
const DIR_RULE_KINDS = [
  { key: "dir-any", labelKey: "sync.quickRule.dirAny" },
  { key: "dir-path", labelKey: "sync.quickRule.dirPath" },
];

const { busy, previewDelete, addRule } = useQuickRule();

const ruleKind = ref("ext");
const ruleDelete = ref(false);
const deleteConfirmOpen = ref(false);
const deleteCount = ref(0);
const deleteDirs = ref(0);

const ruleKinds = computed(() => (props.entry?.isDir ? DIR_RULE_KINDS : FILE_RULE_KINDS));
const rulePreview = computed(() =>
  props.entry ? buildRuleFromEntry(props.entry, ruleKind.value) : "",
);

watch(open, (value) => {
  if (!value) return;
  ruleKind.value = props.entry?.isDir ? "dir-any" : "ext";
  ruleDelete.value = false;
  deleteConfirmOpen.value = false;
  deleteCount.value = 0;
  deleteDirs.value = 0;
});

function close() {
  open.value = false;
  deleteConfirmOpen.value = false;
}

async function commitRule(deleteRule = "") {
  if (!props.folderId || !props.entry) return;
  const ok = await addRule(String(props.folderId), props.entry, ruleKind.value, deleteRule);
  if (!ok) return;
  deleteConfirmOpen.value = false;
  open.value = false;
  emit("added", { entry: props.entry, rule: rulePreview.value });
}

async function confirmRule() {
  if (!props.entry || !rulePreview.value || busy.value) return;
  if (!ruleDelete.value) {
    await commitRule();
    return;
  }
  const preview = await previewDelete(String(props.folderId), rulePreview.value);
  if (!preview) return;
  deleteCount.value = Number(preview.matched ?? 0);
  deleteDirs.value = Number(preview.dirs ?? 0);
  if (deleteCount.value === 0) {
    showToast(t("sync.quickRule.deleteNoMatch"), "info");
    await commitRule();
    return;
  }
  deleteConfirmOpen.value = true;
}
</script>

<template>
  <ScDialog v-model:open="open" :title="$t('sync.quickRule.add')" @close="close">
    <div class="rule-form">
      <ScSegmented v-model="ruleKind" :items="ruleKinds" :aria-label="$t('sync.quickRule.kind')" />
      <p class="rule-preview">{{ $t("sync.quickRule.preview", { rule: rulePreview }) }}</p>
      <p class="rule-hint">{{ $t("sync.quickRule.hint") }}</p>
      <label class="rule-delete">
        <input v-model="ruleDelete" type="checkbox" />
        <span>{{ $t("sync.quickRule.delete") }}</span>
      </label>
      <p v-if="ruleDelete" class="rule-hint">{{ $t("sync.quickRule.deleteHint") }}</p>
    </div>
    <template #actions>
      <ScButton @click="close">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="!rulePreview" :loading="busy" @click="confirmRule">
        {{ $t("sync.quickRule.confirm") }}
      </ScButton>
    </template>
  </ScDialog>

  <ScDialog v-model:open="deleteConfirmOpen" :title="$t('sync.quickRule.deleteConfirmTitle')">
    <div class="rule-form">
      <p class="rule-hint">
        {{ $t("sync.quickRule.deleteConfirmContent", {
          rule: rulePreview, count: deleteCount, dirs: deleteDirs,
        }) }}
      </p>
      <p v-if="deleteCount >= 100" class="rule-hint rule-danger">
        {{ $t("sync.quickRule.deleteConfirmWarning") }}
      </p>
    </div>
    <template #actions>
      <ScButton @click="deleteConfirmOpen = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="danger" :loading="busy" @click="commitRule(rulePreview)">
        {{ $t("sync.quickRule.deleteConfirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.rule-form {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
}

.rule-preview {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  word-break: break-all;
}

.rule-hint {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

.rule-danger {
  color: var(--sc-error);
  font-weight: 600;
}

.rule-delete {
  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  cursor: pointer;
}
</style>
