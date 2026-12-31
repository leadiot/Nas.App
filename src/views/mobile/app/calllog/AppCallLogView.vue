<!-- 通话记录：Nas.Android 依赖系统 ContentProvider，Web 端降级为 JSON 导入查看。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScCheckbox from "@/components/ScCheckbox.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScPage from "@/components/ScPage.vue";
import { getSetting, setSetting } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { asArray, downloadText, readJsonFile } from "../shared";
import "../app.css";

const CACHE_KEY = "app.calllog.cache";

const rows = ref([]);
const selected = ref([]);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const fileInput = ref(null);
usePageToast({ error, notice });

const menuItems = computed(() => [
  { key: "selectAll", labelKey: "common.action.selectAll" },
  { key: "sync", labelKey: "common.action.sync" },
  { key: "import", labelKey: "common.action.import" },
  { key: "export", labelKey: "common.action.export" },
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
  notice.value = t("common.action.export") + ` ${chosen.length}`;
}

function onMenu(key) {
  if (key === "selectAll") selectAll();
  else if (key === "import") fileInput.value?.click();
  else if (key === "export") dialog.value = "export";
  else if (key === "sync") notice.value = t("app.base.nativeOnly");
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  load();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage layout="flush">
    <template #actions>
      <template v-if="active">
      <ScPopupMenu :items="menuItems" align="end" @select="onMenu" />
      </template>
    </template>

    <ScList :empty="!visible.length" :divided="false">
      <ScListItem v-for="row in visible" :key="rowId(row)"
        :active="selected.includes(rowId(row))" :arrow="false" class="ac-row" @click="toggleSelect(row)">
        <template #leading>
          <ScCheckbox :checked="selected.includes(rowId(row))"
            @click.stop="toggleSelect(row)" />
        </template>
        <span class="cell-body">
          <span class="cell-title call-name">{{ row.name || "—" }}</span>
          <span class="cell-sub call-number">{{ row.number || "—" }}</span>
          <span class="cell-sub">{{ typeText(row.type) }}</span>
        </span>
        <template #trailing>
          <span class="cell-side">
            <span>{{ durationText(row.duration) }}</span>
            <span>{{ formatShortTime(row.date) }}</span>
          </span>
        </template>
      </ScListItem>
      <template #empty><p>{{ $t("common.state.empty") }}</p></template>
    </ScList>
    <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importJson" />

    <ScDialog :open="!!dialog" :title="$t('app.base.exportFormat')" @close="dialog = null">
      <template #actions>
        <ScButton @click="exportRows('json')">JSON</ScButton>
        <ScButton @click="exportRows('csv')">CSV</ScButton>
        <ScButton @click="exportRows('txt')">TXT</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 沿用旧居中确认框的等宽操作按钮，其余外观交给 ScDialog。 */
:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

/* ScList 承担空态与分隔；行内是勾选框 + 三行文本 + 右侧时长，
   ScListItem 默认透明背景，这里补回原生通话行的浅色底与顶部对齐。 */
:deep(.ac-row.sc-list-item) {
  align-items: flex-start;
  padding: 12px;
  background: var(--sc-row);
}

:deep(.ac-row .sc-checkbox) {
  margin-top: 3px;
}

/* 对齐原生通话记录：姓名加粗、号码比通用副标题略大 */
.call-name {
  font-weight: 700;
}

.call-number {
  font-size: 14px;
}
</style>
