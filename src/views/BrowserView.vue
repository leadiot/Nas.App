<script setup>
import { onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { browserOpen } from "@/api";
import { t } from "@/i18n";

const STORAGE_KEY = "nas.browser.recent";
const MAX_RECENT = 20;

const url = ref("");
const opening = ref(false);
const error = ref("");
const recent = ref([]);

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function normalize(text) {
  const value = text.trim();
  if (!value) {
    return "";
  }

  return value.includes("://") ? value : `https://${value}`;
}

function remember(value) {
  recent.value = [value, ...recent.value.filter((item) => item !== value)].slice(0, MAX_RECENT);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(recent.value));
}

function loadRecent() {
  try {
    const list = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    if (Array.isArray(list)) {
      recent.value = list.filter((item) => typeof item === "string").slice(0, MAX_RECENT);
    }
  } catch {
    recent.value = [];
  }
}

async function open(target = url.value) {
  const value = normalize(target);
  if (!value) {
    error.value = t("tools.browser.urlRequired");
    return;
  }

  error.value = "";
  opening.value = true;

  try {
    await browserOpen(value);
    url.value = value;
    remember(value);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    opening.value = false;
  }
}

function removeRecent(value) {
  recent.value = recent.value.filter((item) => item !== value);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(recent.value));
}

function clearRecent() {
  recent.value = [];
  localStorage.removeItem(STORAGE_KEY);
}

onMounted(loadRecent);
</script>

<template>
  <PageShell :title="$t('tools.browser.title')" :description="$t('tools.browser.description')">
    <div class="browser-bar">
      <input
        v-model="url"
        class="input"
        :placeholder="$t('tools.browser.urlPlaceholder')"
        @keyup.enter="open()"
      />
      <button type="button" class="btn primary" :disabled="opening" @click="open()">
        {{ opening ? $t("tools.browser.opening") : $t("common.open") }}
      </button>
    </div>

    <p v-if="error" class="notice">{{ error }}</p>

    <section class="browser-recent">
      <header class="browser-head">
        <h3>{{ $t("tools.browser.recent") }}</h3>
        <button v-if="recent.length" type="button" class="btn" @click="clearRecent">{{ $t("tools.browser.clear") }}</button>
      </header>

      <p v-if="recent.length === 0" class="browser-empty">{{ $t("tools.browser.emptyRecent") }}</p>
      <ul v-else class="browser-list">
        <li v-for="item in recent" :key="item" class="browser-item">
          <button type="button" class="browser-link" :title="item" @click="open(item)">
            {{ item }}
          </button>
          <button type="button" class="browser-remove" :title="$t('tools.browser.removeTitle')" @click="removeRecent(item)">
            {{ $t("common.delete") }}
          </button>
        </li>
      </ul>
    </section>

    <p class="browser-tip">
      {{ $t("tools.browser.tip") }}
    </p>
  </PageShell>
</template>

<style scoped>
.browser-bar {
  display: flex;
  gap: 8px;
}

.browser-bar .input {
  flex: 1;
  min-width: 0;
}

.browser-recent {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.browser-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.browser-head h3 {
  font-size: 14px;
}

.browser-empty {
  padding: 24px 12px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.browser-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.browser-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 6px;
}

.browser-item:hover {
  background: #eef1f6;
}

.browser-link {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  border: none;
  background: transparent;
  color: var(--accent);
  font-size: 13px;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.browser-remove {
  flex: none;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
  cursor: pointer;
}

.browser-remove:hover {
  color: var(--danger);
}

.browser-tip {
  color: var(--muted);
  font-size: 12px;
}
</style>
