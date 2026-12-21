<!--
 * CloseConfirmDialog —— 桌面端关闭窗口时的确认对话框。
 * Rust 侧已阻止窗口关闭并发出 close-requested 事件，这里让用户选择
 * 「隐藏到托盘」或「退出」，并可勾选记住偏好（下次关闭直接执行不再询问）。
 * 取消 / 点遮罩 / 返回键 = 留在应用（窗口本来就没关）。
 -->
<script setup>
import { ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScSwitch from "@/components/ScSwitch.vue";

const open = defineModel("open", { type: Boolean, default: false });

const emit = defineEmits(["decide", "cancel"]);

const remember = ref(false);

// 每次弹出时重置「记住」勾选，避免沿用上次的选择。
watch(open, (value) => {
  if (value) remember.value = false;
});

function decide(action) {
  emit("decide", { action, remember: remember.value });
  open.value = false;
}

function cancel() {
  emit("cancel");
  open.value = false;
}
</script>

<template>
  <ScDialog
    :open="open"
    :title="$t('closeConfirm.dialog.title')"
    :close-on-mask="false"
    @close="cancel"
  >
    <p class="close-confirm__desc">{{ $t("closeConfirm.dialog.description") }}</p>
    <label class="close-confirm__remember">
      <span>{{ $t("closeConfirm.dialog.remember") }}</span>
      <ScSwitch v-model="remember" :aria-label="$t('closeConfirm.dialog.remember')" />
    </label>
    <template #actions>
      <ScButton @click="cancel">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton @click="decide('hide')">{{ $t("common.action.hideToTray") }}</ScButton>
      <ScButton type="primary" @click="decide('quit')">{{ $t("closeConfirm.dialog.quit") }}</ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.close-confirm__desc {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-md);
  line-height: 1.6;
}

.close-confirm__remember {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-3);
  padding-top: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  cursor: pointer;
}

:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}
</style>
