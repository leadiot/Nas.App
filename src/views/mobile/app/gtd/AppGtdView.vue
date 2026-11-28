<!-- 待办：对应 Nas.Android AppGtdActivity / AppGtdEditActivity。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { gtdTaskDelete, gtdTaskList, gtdTaskSave, gtdTaskSync, gtdTaskToggle } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { GTD_HANDLE, GTD_PRIORITY } from "@/enums";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import "../app.css";

const FILTERS = [
  { value: null, label: "app.gtd.all" },
  { value: GTD_HANDLE.TODO, label: "app.gtd.pending" },
  { value: GTD_HANDLE.DOING, label: "app.gtd.doing" },
  { value: GTD_HANDLE.DONE, label: "app.gtd.done" },
];

const rows = ref([]);
const filter = ref(null);
const draft = ref("");
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const active = ref(false);
const form = ref({ id: "", title: "", remark: "", priority: GTD_PRIORITY.LEVEL_3, handle: GTD_HANDLE.TODO });
const toastMode = usePageToast({ error, notice });

const menuItems = computed(() => [
  { key: "sync", label: t("app.sync") },
  { key: "clear", label: t("app.gtd.clearDone") },
]);

const visible = computed(() =>
  [...rows.value].sort((a, b) => (a.handle ?? 0) - (b.handle ?? 0)),
);

async function load() {
  try {
    rows.value = (await gtdTaskList(filter.value)) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

function selectFilter(value) {
  filter.value = value;
  load();
}

async function quickAdd() {
  const title = draft.value.trim();
  if (!title) {
    return;
  }
  try {
    await gtdTaskSave({
      title,
      remark: "",
      priority: GTD_PRIORITY.LEVEL_3,
      handle: GTD_HANDLE.TODO,
    });
    draft.value = "";
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function openCreate() {
  form.value = { id: "", title: draft.value.trim(), remark: "", priority: GTD_PRIORITY.LEVEL_3, handle: GTD_HANDLE.TODO };
  dialog.value = "edit";
}

function openEdit(row) {
  form.value = {
    id: row.id,
    title: row.title || "",
    remark: row.remark || "",
    priority: Number(row.priority ?? GTD_PRIORITY.LEVEL_3),
    handle: Number(row.handle ?? GTD_HANDLE.TODO),
  };
  dialog.value = "edit";
}

async function save() {
  if (!form.value.title.trim()) {
    error.value = t("app.gtd.add");
    return;
  }
  try {
    await gtdTaskSave({
      ...form.value,
      title: form.value.title.trim(),
      priority: Number(form.value.priority),
      handle: Number(form.value.handle),
    });
    dialog.value = null;
    draft.value = "";
    notice.value = t("app.saved");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function toggle(row) {
  try {
    await gtdTaskToggle(row.id);
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  form.value = { ...row };
  dialog.value = "delete";
}

async function confirmDelete() {
  try {
    await gtdTaskDelete([form.value.id]);
    dialog.value = null;
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function clearDone() {
  const done = rows.value.filter((row) => row.handle === GTD_HANDLE.DONE);
  if (!done.length) {
    return;
  }
  try {
    await gtdTaskDelete(done.map((row) => row.id));
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function sync() {
  try {
    await gtdTaskSync();
    notice.value = t("app.syncDone");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function onMenu(key) {
  if (key === "sync") {
    sync();
  } else if (key === "clear") {
    clearDone();
  }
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

    <div style="padding: 12px 12px 0">
      <div class="ap-card ap-quick-add">
        <input v-model="draft" :placeholder="$t('app.gtd.add')" @keyup.enter="quickAdd" />
        <button type="button" class="ap-add-circle" :aria-label="$t('app.add')" @click="quickAdd">
          <AppIcon name="plus" />
        </button>
      </div>

      <div class="ap-chips" style="padding: 12px 0 0">
        <button
          v-for="item in FILTERS"
          :key="item.value ?? 'all'"
          type="button"
          class="ap-chip"
          :class="{ active: filter === item.value }"
          @click="selectFilter(item.value)"
        >
          {{ $t(item.label) }}
        </button>
      </div>
    </div>

    <p v-if="!visible.length" class="ap-empty">{{ $t("app.gtd.empty") }}</p>
    <div v-else class="ap-card-list">
      <div v-for="row in visible" :key="row.id" class="ap-card">
        <div class="ap-card-btn">
          <button
            type="button"
            class="ap-icon-btn"
            style="width: 24px; height: 24px"
            :aria-label="$t('app.gtd.done')"
            @click="toggle(row)"
          >
            <AppIcon :name="row.handle === GTD_HANDLE.DONE ? 'check' : 'circle'" />
          </button>
          <button type="button" class="ap-task-title" @click="openEdit(row)">
            <span class="ap-name" :style="row.handle === GTD_HANDLE.DONE ? { textDecoration: 'line-through', opacity: 0.6 } : null">
              {{ row.title }}
            </span>
            <span class="ap-desc">{{ row.remark || "—" }} · {{ formatShortTime(row.createTime) }}</span>
          </button>
          <button type="button" class="ap-icon-btn" :aria-label="$t('common.delete')" @click="requestDelete(row)">
            <AppIcon name="trash" />
          </button>
        </div>
      </div>
    </div>

    <div v-if="dialog === 'edit'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog">
        <h3>{{ form.id ? $t("common.edit") : $t("app.gtd.add") }}</h3>
        <label class="ap-field">
          <span>{{ $t("app.gtd.add") }}</span>
          <input v-model="form.title" class="ap-input" />
        </label>
        <label class="ap-field">
          <span>{{ $t("app.gtd.remark") }}</span>
          <textarea v-model="form.remark" class="ap-textarea" />
        </label>
        <label class="ap-field">
          <span>{{ $t("app.gtd.priority") }}</span>
          <select v-model.number="form.priority" class="ap-select">
            <option v-for="n in 4" :key="n" :value="n">{{ n }}</option>
          </select>
        </label>
        <label class="ap-field">
          <span>{{ $t("app.gtd.status") }}</span>
          <select v-model.number="form.handle" class="ap-select">
            <option :value="GTD_HANDLE.TODO">{{ $t("app.gtd.pending") }}</option>
            <option :value="GTD_HANDLE.DOING">{{ $t("app.gtd.doing") }}</option>
            <option :value="GTD_HANDLE.DONE">{{ $t("app.gtd.done") }}</option>
          </select>
        </label>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn primary" @click="save">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.gtd.deleteConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>
