/**
* 首页视图
*/
<script setup>
import { onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { getAppInfo, ping } from "@/api";
import { findMenu } from "@/menu";
import { openTab } from "@/tabs";

const info = ref(null);
const error = ref("");
const pong = ref("");

onMounted(async () => {
  try {
    info.value = await getAppInfo();
  } catch (e) {
    error.value = String(e);
  }
});

async function check() {
  pong.value = "";
  try {
    pong.value = await ping();
    error.value = "";
  } catch (e) {
    error.value = String(e);
  }
}
</script>

<template>
  <PageShell :title="$t('home.title')" :description="$t('home.description')">
    <div v-if="error" class="notice">{{ error }}</div>

    <div class="cards">
      <div class="card">
        <span class="card-label">{{ $t("home.card.app") }}</span>
        <span class="card-value">{{ info ? `${info.name} ${info.version}` : "—" }}</span>
        <span class="card-hint">Tauri {{ info?.tauriVersion ?? "—" }}</span>
      </div>
      <div class="card">
        <span class="card-label">{{ $t("home.card.platform") }}</span>
        <span class="card-value">{{ info ? `${info.os} / ${info.arch}` : "—" }}</span>
        <span class="card-hint">{{ $t("home.card.stack") }}</span>
      </div>
      <div class="card">
        <span class="card-label">{{ $t("home.card.dataDir") }}</span>
        <span class="card-value">{{ $t("home.card.localStorage") }}</span>
        <span class="card-hint">{{ info?.dataDir ?? "—" }}</span>
      </div>
      <div class="card">
        <span class="card-label">{{ $t("home.card.database") }}</span>
        <span class="card-value">SQLite</span>
        <span class="card-hint">{{ info?.dbPath ?? "—" }}</span>
      </div>
    </div>

    <div class="quick">
      <span class="quick-label">{{ $t("home.quick") }}</span>
      <button type="button" class="btn" @click="openTab(findMenu('local'))">
        {{ $t("menu.local") }}
      </button>
      <button type="button" class="btn" @click="openTab(findMenu('devices'))">
        {{ $t("menu.devices") }}
      </button>
      <button type="button" class="btn" @click="openTab(findMenu('public'))">
        {{ $t("menu.public") }}
      </button>
      <button type="button" class="btn" @click="openTab(findMenu('private'))">
        {{ $t("menu.private") }}
      </button>
      <button type="button" class="btn" @click="openTab(findMenu('recycle'))">
        {{ $t("menu.recycle") }}
      </button>
      <button type="button" class="btn" @click="openTab(findMenu('logs'))">
        {{ $t("menu.logs") }}
      </button>
      <button type="button" class="btn" :disabled="!info" @click="check">
        {{ $t("home.ping") }}
      </button>
      <span v-if="pong" class="form-status">
        {{ $t("home.pingResult", { value: pong }) }}
      </span>
    </div>

    <div class="placeholder">
      <p class="placeholder-title">{{ $t("home.readyTitle") }}</p>
      <p>{{ $t("home.readyText") }}</p>
    </div>
  </PageShell>
</template>

<style scoped>
.quick {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.quick-label {
  font-size: 13px;
  color: var(--muted);
}
</style>
