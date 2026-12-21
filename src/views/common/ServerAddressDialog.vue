<!--
 * ServerAddressDialog —— 修改服务器地址（桌面设置页）。
 * 两种录入方式：直接填写地址（含端口），或扫描局域网选择结果。
 * 只负责收集地址并抛出，实际切换由调用方执行。
 -->
<script setup>
import { ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ServerScanDialog from "@/views/common/ServerScanDialog.vue";
import { t } from "@/i18n";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  host: { type: String, default: "" },
});
const emit = defineEmits(["confirm"]);

const host = ref("");
const scanOpen = ref(false);
const error = ref("");

watch(open, (value) => {
  if (value) {
    host.value = props.host || "";
    error.value = "";
  }
});

function confirm() {
  const value = host.value.trim();
  if (!value) {
    error.value = t("bind.error.host");
    return;
  }
  emit("confirm", value);
  open.value = false;
}
</script>

<template>
  <ScDialog v-model:open="open" :title="$t('server.address.changeHostAction')" width="460px">
    <div class="address-body">
      <div class="address-current">
        <span class="address-current-label">{{ $t("server.address.current") }}</span>
        <span class="address-current-value">{{ host || "—" }}</span>
      </div>

      <label class="address-field">
        <span>{{ $t("bind.form.host") }}</span>
        <div class="address-input-row">
          <input v-model="host" class="input" :placeholder="$t('server.address.placeholder')"
            autocomplete="off" @keyup.enter="confirm" />
          <ScButton icon :title="$t('server.scan.lan')" :aria-label="$t('server.scan.lan')"
            @click="scanOpen = true">
            <ScIcon name="search" />
          </ScButton>
        </div>
      </label>

      <div v-if="error" class="address-error">{{ error }}</div>
    </div>

    <template #actions>
      <ScButton @click="open = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" @click="confirm">{{ $t("common.action.confirm") }}</ScButton>
    </template>

    <ServerScanDialog v-model:open="scanOpen" @select="(value) => (host = value)" />
  </ScDialog>
</template>

<style scoped>
.address-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.address-current {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--sc-hover, var(--panel));
}

.address-current-label {
  color: var(--sc-text-soft, var(--muted));
  font-size: 12px;
}

.address-current-value {
  font-size: 13px;
  word-break: break-all;
}

.address-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.address-input-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.address-input-row .input {
  flex: 1;
  min-width: 0;
  height: 36px;
}

.address-error {
  padding: 8px 10px;
  border: 1px solid var(--sc-error-border, var(--danger-border));
  border-radius: 6px;
  background: var(--sc-error-soft, var(--danger-soft));
  color: var(--sc-error, var(--danger));
  font-size: 12px;
  word-break: break-all;
}
</style>
