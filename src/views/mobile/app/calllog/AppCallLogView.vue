<!-- 通话记录：Nas.Android 依赖系统 ContentProvider，Web 端降级为 JSON 导入查看。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppBarMenu from "../AppBarMenu.vue";
import { getSetting, setSetting } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { asArray, downloadText, readJsonFile } from "../shared";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

const CACHE_KEY = "app.calllog.cache";

const rows = ref([]);
const selected = ref([]);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const fileInput = ref(null);
useBackHandler(dialog, () => { dialog.value = null; });
usePageToast({ error, notice });

const menuItems = computed(() => [
  { key: "selectAll", label: t("app.selectAll") },
  { key: "sync", label: t("app.sync") },
  { key: "import", label: t("app.import") },
  { key: "export", label: t("app.export") },
]);

const visible = computed(() =>
  [...rows.value].sort((a, b) => Number(b.date || 0) - Number(a.date || 0)),
);

function rowId(row) {
  return String(row.id ?? `${row.date}-${row.number}`);
}

function typeText(type) {
  const value = Number(type);
  if (value === 1) return t("app.calllog.incoming");
  if (value === 2) return t("app.calllog.outgoing");
  if (value === 3 || value === 5) return t("app.calllog.missed");
  return String(type ?? "");
}

function durationText(seconds) {
  const value = Number(seconds || 0);
  if (value < 60) return `${value}s`;
  if (value < 3600) return `${Math.floor(value / 60)}m ${value % 60}s`;
  return `${Math.floor(value / 3600)}h ${Math.floor((value % 3600) / 60)}m`;
}

async function load() {
  try {
    const cache = await getSetting(CACHE_KEY);
    rows.value = cache ? JSON.parse(cache) : [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

async function importJson(event) {
  try {
    const list = await readJsonFile(event.target.files?.[0]);
    rows.value = asArray(list).map((item) => ({
      ...item,
      id: rowId(item),
    }));
    await setSetting(CACHE_KEY, JSON.stringify(rows.value));
    notice.value = t("app.calllog.imported", { count: rows.value.length });
  } catch (e) {
    error.value = t("app.calllog.importError");
  } finally {
    event.target.value = "";
  }
}

function toggleSelect(row) {
  const id = rowId(row);
  const index = selected.value.indexOf(id);
  if (index >= 0) {
    selected.value.splice(index, 1);
  } else {
    selected.value.push(id);
  }
}

function selectAll() {
  selected.value = visible.value.map(rowId);
}

function exportRows(format) {
  const chosen = selected.value.length
    ? rows.value.filter((row) => selected.value.includes(rowId(row)))
    : rows.value;
  if (!chosen.length) {
    return;
  }
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  if (format === "json") {
    downloadText(`call_log_${stamp}.json`, JSON.stringify(chosen, null, 2), "application/json");
  } else {
    const head = format === "csv" ? "name,number,type,duration,date\n" : "";
    const body = chosen.map((row) => {
      const cells = [row.name, row.number, typeText(row.type), durationText(row.duration), formatShortTime(row.date)];
      if (format === "csv") {
        return cells.map((cell) => `"${String(cell ?? "").replace(/"/g, '""')}"`).join(",");
      }
      return cells.filter(Boolean).join(" · ");
    }).join("\n");
    downloadText(`call_log_${stamp}.${format}`, head + body, format === "csv" ? "text/csv" : "text/plain");
  }
  dialog.value = null;
  notice.value = t("app.export") + ` ${chosen.length}`;
}

function onMenu(key) {
  if (key === "selectAll") selectAll();
  else if (key === "import") fileInput.value?.click();
  else if (key === "export") dialog.value = "export";
  else if (key === "sync") notice.value = t("app.nativeOnly");
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(load);
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div class="ap-page">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <div class="ap-list">
      <div v-for="row in visible" :key="rowId(row)" class="ap-row">
        <div class="ap-call-row" @click="toggleSelect(row)">
          <input type="checkbox" class="ap-check" :checked="selected.includes(rowId(row))" @click.stop="toggleSelect(row)" />
          <div class="ap-call-main">
            <div class="ap-name" style="font-weight: 700">{{ row.name || "—" }}</div>
            <div class="ap-desc" style="font-size: 14px">{{ row.number || "—" }}</div>
            <div class="ap-desc" style="font-size: 12px">{{ typeText(row.type) }}</div>
          </div>
          <div class="ap-call-side">
            <span>{{ durationText(row.duration) }}</span>
            <span>{{ formatShortTime(row.date) }}</span>
          </div>
        </div>
      </div>
      <p v-if="!visible.length" class="ap-empty">{{ $t("common.empty") }}</p>
    </div>
    <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importJson" />

    <div v-if="dialog === 'export'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.exportFormat") }}</h3>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="exportRows('json')">JSON</button>
          <button type="button" class="btn" @click="exportRows('csv')">CSV</button>
          <button type="button" class="btn" @click="exportRows('txt')">TXT</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ap-call-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 12px;
  background: var(--row-bg);
}

.ap-call-main {
  flex: 1;
  min-width: 0;
}

.ap-call-side {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: flex-end;
  gap: 4px;
  color: var(--muted);
  font-size: 12px;
}
</style>
