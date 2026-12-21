<!--
 * ServerScanDialog —— 局域网服务发现弹层。
 * 绑定页与「修改服务器地址」入口共用：扫描候选、点选回填 host。
 * 只负责发现与选择，不绑定、不切换（由调用方处理）。
 -->
<script setup>
import { ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { lanScan, localIpv4Addresses } from "@/api";
import { errorText } from "@/utils/format";

const open = defineModel("open", { type: Boolean, default: false });
const emit = defineEmits(["select"]);

const port = ref(9999);
const scanning = ref(false);
const scanned = ref(false);
const services = ref([]);
const error = ref("");
const localIps = ref([]);
const localIpError = ref("");

watch(open, (value) => {
  if (value) {
    error.value = "";
    scanned.value = false;
    services.value = [];
    loadLocalIps();
  }
});

async function loadLocalIps() {
  localIpError.value = "";
  try {
    const list = await localIpv4Addresses();
    localIps.value = Array.isArray(list) ? list : [];
  } catch (e) {
    localIps.value = [];
    localIpError.value = errorText(e);
  }
}

async function scan() {
  const value = Number(port.value);
  if (!Number.isInteger(value) || value < 1 || value > 65535) {
    error.value = "端口须为 1-65535 的整数";
    return;
  }
  scanning.value = true;
  error.value = "";
  scanned.value = false;
  try {
    const list = await lanScan(value);
    services.value = Array.isArray(list) ? list : [];
    scanned.value = true;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    scanning.value = false;
  }
}

function pick(item) {
  emit("select", item.host);
  open.value = false;
}
</script>

<template>
  <ScDialog v-model:open="open" :title="$t('server.scan.title')" width="440px">
    <div class="scan-body">
      <p class="scan-hint">{{ $t("server.scan.hint") }}</p>

      <div class="scan-local">
        <span class="scan-local__label">{{ $t("server.address.localIp") }}</span>
        <div v-if="localIps.length" class="scan-local__list">
          <span v-for="item in localIps" :key="`${item.ip}/${item.prefix}`" class="scan-local__item"
            :class="{ 'is-skipped': !item.scanned }">
            {{ item.ip }}/{{ item.prefix }}
            <span v-if="!item.scanned" class="scan-local__tag">{{ $t("server.address.localIpSkipped") }}</span>
          </span>
        </div>
        <span v-else class="scan-local__empty">{{ localIpError || $t("server.address.localIpEmpty") }}</span>
      </div>

      <div class="scan-port">
        <label for="scan-port-input">{{ $t("server.address.port") }}</label>
        <input id="scan-port-input" v-model="port" class="input" type="number" min="1" max="65535"
          inputmode="numeric" />
        <ScButton :disabled="scanning" :loading="scanning" @click="scan" type="primary">
          {{ scanning ? $t("server.scan.scanning") : $t("server.scan.action") }}
        </ScButton>
      </div>

      <div v-if="error" class="scan-error">{{ error }}</div>

      <div v-if="scanned && !services.length" class="scan-empty">
        {{ $t("server.scan.empty") }}
      </div>

      <ul v-if="services.length" class="scan-list">
        <li v-for="item in services" :key="item.serverId" class="scan-item">
          <button type="button" class="scan-item__btn" @click="pick(item)">
            <span class="scan-item__name">{{ item.name || item.host }}</span>
            <span class="scan-item__host">{{ item.host }}</span>
            <span v-if="item.version" class="scan-item__meta">{{ item.version }}</span>
          </button>
        </li>
      </ul>
    </div>
  </ScDialog>
</template>

<style scoped>
.scan-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.scan-hint {
  color: var(--sc-text-soft, var(--muted));
  font-size: 13px;
  line-height: 1.5;
}

.scan-local {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--sc-border, var(--border));
  border-radius: 6px;
}

.scan-local__label {
  color: var(--sc-text-soft, var(--muted));
  font-size: 12px;
}

.scan-local__list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.scan-local__item {
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--sc-hover, var(--panel));
  color: var(--sc-text, var(--text));
  font-size: 12px;
}

.scan-local__item.is-skipped {
  color: var(--sc-text-soft, var(--muted));
}

.scan-local__tag {
  margin-left: 4px;
  color: var(--sc-warning, var(--muted));
  font-size: 11px;
}

.scan-local__empty {
  color: var(--sc-text-soft, var(--muted));
  font-size: 12px;
}

.scan-port {
  display: flex;
  align-items: center;
  gap: 8px;
}

.scan-port label {
  flex: none;
  font-size: 13px;
}

.scan-port .input {
  flex: 1;
  min-width: 0;
  height: 36px;
}

.scan-error {
  padding: 8px 10px;
  border: 1px solid var(--sc-error-border, var(--danger-border));
  border-radius: 6px;
  background: var(--sc-error-soft, var(--danger-soft));
  color: var(--sc-error, var(--danger));
  font-size: 12px;
  word-break: break-all;
}

.scan-empty {
  padding: 20px;
  color: var(--sc-text-soft, var(--muted));
  font-size: 13px;
  text-align: center;
}

.scan-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 320px;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

.scan-item__btn {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  padding: 10px 12px;
  border: 1px solid var(--sc-border, var(--border));
  border-radius: 8px;
  background: var(--sc-surface, var(--panel));
  color: var(--sc-text, var(--text));
  text-align: left;
  cursor: pointer;
}

.scan-item__btn:hover {
  border-color: var(--sc-accent, var(--accent));
}

.scan-item__name {
  font-size: 14px;
  font-weight: 600;
}

.scan-item__host {
  color: var(--sc-text-soft, var(--muted));
  font-size: 12px;
}

.scan-item__meta {
  color: var(--sc-text-soft, var(--muted));
  font-size: 11px;
}
</style>
