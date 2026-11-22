<script setup>
import { onMounted, reactive, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { gtdTaskDelete, gtdTaskList, gtdTaskSave, gtdTaskToggle } from "@/api";
import { t } from "@/i18n";
import { GTD_PRIORITY, GTD_STATUS } from "@/enums";

const FILTERS = [
  { value: null, label: "common.all" },
  { value: GTD_STATUS.TODO, label: "tools.gtd.status.todo" },
  { value: GTD_STATUS.DOING, label: "tools.gtd.status.doing" },
  { value: GTD_STATUS.DONE, label: "tools.gtd.status.done" },
  { value: GTD_STATUS.CANCELED, label: "tools.gtd.status.cancelled" },
];

const STATUS_KEYS = {
  [GTD_STATUS.TODO]: "tools.gtd.status.todo",
  [GTD_STATUS.DOING]: "tools.gtd.status.doing",
  [GTD_STATUS.DONE]: "tools.gtd.status.done",
  [GTD_STATUS.CANCELED]: "tools.gtd.status.cancelled",
};

const STATUS_NEXT = {
  [GTD_STATUS.TODO]: GTD_STATUS.DOING,
  [GTD_STATUS.DOING]: GTD_STATUS.DONE,
  [GTD_STATUS.DONE]: GTD_STATUS.TODO,
  [GTD_STATUS.CANCELED]: GTD_STATUS.TODO,
};

const PRIORITY_KEYS = {
  [GTD_PRIORITY.LOW]: "tools.gtd.priority.low",
  [GTD_PRIORITY.MEDIUM]: "tools.gtd.priority.medium",
  [GTD_PRIORITY.HIGH]: "tools.gtd.priority.high",
  [GTD_PRIORITY.URGENT]: "tools.gtd.priority.urgent",
};

const PRIORITY_COLOR = {
  [GTD_PRIORITY.LOW]: "#90caf9",
  [GTD_PRIORITY.MEDIUM]: "#ffd54f",
  [GTD_PRIORITY.HIGH]: "#ff8a65",
  [GTD_PRIORITY.URGENT]: "#ef5350",
};

const tasks = ref([]);
const filter = ref(null);
const loading = ref(false);
const error = ref("");
const notice = ref("");

const dialogOpen = ref(false);
const editing = ref(false);
const formError = ref("");
const form = reactive({
  id: "",
  title: "",
  content: "",
  status: GTD_STATUS.TODO,
  priority: GTD_PRIORITY.MEDIUM,
  dueDate: "",
  category: "",
});

const pendingDelete = ref(null);

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function pad(value) {
  return String(value).padStart(2, "0");
}

function dateText(seconds) {
  const value = Number(seconds ?? 0);
  if (!value) {
    return "";
  }

  const date = new Date(value * 1000);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function toSeconds(text) {
  if (!text) {
    return 0;
  }

  const date = new Date(`${text}T00:00:00`);
  if (Number.isNaN(date.getTime())) {
    return 0;
  }

  return Math.floor(date.getTime() / 1000);
}

function isOverdue(task) {
  if (!task.dueDate || task.status === GTD_STATUS.DONE) {
    return false;
  }

  const start = new Date();
  start.setHours(0, 0, 0, 0);
  return new Date(task.dueDate * 1000) < start;
}

function statusText(value) {
  return t(STATUS_KEYS[value] ?? "common.unknown");
}

function priorityText(value) {
  return t(PRIORITY_KEYS[value] ?? PRIORITY_KEYS[GTD_PRIORITY.MEDIUM]);
}

function priorityColor(value) {
  return PRIORITY_COLOR[value] ?? PRIORITY_COLOR[GTD_PRIORITY.MEDIUM];
}

async function load(silent = false) {
  if (!silent) {
    loading.value = true;
  }
  error.value = "";

  try {
    tasks.value = (await gtdTaskList(filter.value)) ?? [];
  } catch (e) {
    error.value = errorText(e);
    tasks.value = [];
  } finally {
    loading.value = false;
  }
}

function setFilter(value) {
  if (filter.value === value) {
    return;
  }

  filter.value = value;
  notice.value = "";
  load();
}

function resetForm() {
  form.id = "";
  form.title = "";
  form.content = "";
  form.status = GTD_STATUS.TODO;
  form.priority = GTD_PRIORITY.MEDIUM;
  form.dueDate = "";
  form.category = "";
  formError.value = "";
}

function openCreate() {
  resetForm();
  editing.value = false;
  dialogOpen.value = true;
}

function openEdit(task) {
  form.id = task.id;
  form.title = task.title;
  form.content = task.content ?? "";
  form.status = task.status;
  form.priority = task.priority;
  form.dueDate = dateText(task.dueDate);
  form.category = task.category ?? "";
  formError.value = "";
  editing.value = true;
  dialogOpen.value = true;
}

function closeDialog() {
  dialogOpen.value = false;
}

async function saveTask() {
  if (!form.title.trim()) {
    formError.value = t("tools.gtd.titleRequired");
    return;
  }

  try {
    await gtdTaskSave({
      id: form.id || undefined,
      title: form.title,
      content: form.content,
      status: form.status,
      priority: form.priority,
      dueDate: toSeconds(form.dueDate),
      category: form.category,
    });
    closeDialog();
    notice.value = editing.value ? "tools.gtd.updated" : "tools.gtd.created";
    await load(true);
  } catch (e) {
    formError.value = errorText(e);
  }
}

async function toggleStatus(task) {
  notice.value = "";
  try {
    await gtdTaskToggle(task.id);
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(task) {
  pendingDelete.value = task;
}

async function confirmDelete() {
  const task = pendingDelete.value;
  if (!task) {
    return;
  }

  try {
    await gtdTaskDelete([task.id]);
    pendingDelete.value = null;
    notice.value = "tools.gtd.deleted";
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

onMounted(() => load());
</script>

<template>
  <PageShell :title="$t('tools.gtd.title')" :description="$t('tools.gtd.description')">
    <template #actions>
      <button type="button" class="btn primary" @click="openCreate">{{ $t("tools.gtd.create") }}</button>
      <button type="button" class="btn" :disabled="loading" @click="load()">{{ $t("common.refresh") }}</button>
    </template>

    <div class="seg">
      <button
        v-for="item in FILTERS"
        :key="String(item.value)"
        type="button"
        class="seg-item"
        :class="{ active: filter === item.value }"
        @click="setFilter(item.value)"
      >
        {{ $t(item.label) }}
      </button>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="gtd-notice">{{ $t(notice) }}</div>

    <div class="gtd-list">
      <p v-if="loading" class="gtd-empty">{{ $t("common.loading") }}</p>
      <p v-else-if="tasks.length === 0" class="gtd-empty">{{ $t("tools.gtd.empty") }}</p>
      <template v-else>
        <article v-for="task in tasks" :key="task.id" class="gtd-item">
          <button
            type="button"
            class="gtd-status"
            :class="`s${task.status}`"
            :title="$t('tools.gtd.toggleTitle', { status: statusText(STATUS_NEXT[task.status] ?? GTD_STATUS.TODO) })"
            @click="toggleStatus(task)"
          >
            {{ statusText(task.status) }}
          </button>

          <div class="gtd-main">
            <div class="gtd-head">
              <span class="gtd-title" :class="{ done: task.status === GTD_STATUS.DONE }">{{ task.title }}</span>
              <span class="gtd-priority" :style="{ background: priorityColor(task.priority) }">
                {{ priorityText(task.priority) }}
              </span>
              <span v-if="isOverdue(task)" class="gtd-overdue">{{ $t("tools.gtd.overdue") }}</span>
            </div>
            <p v-if="task.content" class="gtd-content">{{ task.content }}</p>
            <div class="gtd-meta">
              <span v-if="task.dueDate">{{ $t("tools.gtd.due", { date: dateText(task.dueDate) }) }}</span>
              <span v-else>{{ $t("tools.gtd.noDue") }}</span>
              <span v-if="task.category" class="gtd-category">{{ task.category }}</span>
            </div>
          </div>

          <div class="gtd-actions">
            <button type="button" class="btn" @click="openEdit(task)">{{ $t("common.edit") }}</button>
            <button type="button" class="btn btn-danger" @click="requestDelete(task)">{{ $t("common.delete") }}</button>
          </div>
        </article>
      </template>
    </div>

    <div v-if="dialogOpen" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t(editing ? "tools.gtd.editTitle" : "tools.gtd.createTitle") }}</h3>

        <div class="form-row">
          <label>{{ $t("tools.gtd.formTitle") }}</label>
          <input v-model="form.title" class="input" :placeholder="$t('tools.gtd.titlePlaceholder')" />
        </div>

        <div class="form-row">
          <label>{{ $t("tools.gtd.remark") }}</label>
          <textarea
            v-model="form.content"
            class="input textarea"
            rows="3"
            :placeholder="$t('tools.gtd.contentPlaceholder')"
          />
        </div>

        <div class="form-grid">
          <div class="form-row">
            <label>{{ $t("common.status") }}</label>
            <select v-model.number="form.status" class="select">
              <option v-for="(key, value) in STATUS_KEYS" :key="value" :value="Number(value)">
                {{ $t(key) }}
              </option>
            </select>
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.priority") }}</label>
            <select v-model.number="form.priority" class="select">
              <option v-for="(key, value) in PRIORITY_KEYS" :key="value" :value="Number(value)">
                {{ $t(key) }}
              </option>
            </select>
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.dueDate") }}</label>
            <input v-model="form.dueDate" class="input" type="date" />
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.category") }}</label>
            <input v-model="form.category" class="input" :placeholder="$t('tools.gtd.optional')" />
          </div>
        </div>

        <p v-if="formError" class="form-status error">{{ formError }}</p>

        <div class="dialog-actions">
          <button type="button" class="btn" @click="closeDialog">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn primary" @click="saveTask">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-if="pendingDelete" class="dialog-mask" @click.self="pendingDelete = null">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("tools.gtd.deleteTitle") }}</h3>
        <p class="dialog-text">{{ $t("tools.gtd.deleteConfirm", { name: pendingDelete.title }) }}</p>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="pendingDelete = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.gtd-notice {
  padding: 10px 12px;
  border: 1px solid #cfe3cf;
  border-radius: 6px;
  background: #f1f9f1;
  color: #3d7a3d;
  font-size: 13px;
}

.gtd-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.gtd-empty {
  padding: 48px 12px;
  border: 1px dashed var(--border);
  border-radius: 8px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.gtd-item {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 12px 14px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.gtd-status {
  flex: none;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--border);
  border-radius: 14px;
  background: var(--panel-alt);
  color: var(--text-soft);
  font-size: 12px;
  cursor: pointer;
}

.gtd-status:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.gtd-status.s0 {
  border-color: #c9d8f5;
  background: #eef4ff;
  color: #2b6de5;
}

.gtd-status.s1 {
  border-color: #f0d6a8;
  background: #fdf6e8;
  color: #8a6a20;
}

.gtd-status.s2 {
  border-color: #cfe3cf;
  background: #f1f9f1;
  color: #3d7a3d;
}

.gtd-status.s3 {
  border-color: var(--border);
  background: var(--panel-alt);
  color: var(--muted);
}

.gtd-main {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  gap: 4px;
}

.gtd-head {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.gtd-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
  word-break: break-all;
}

.gtd-title.done {
  color: var(--muted);
  text-decoration: line-through;
}

.gtd-priority {
  flex: none;
  padding: 0 6px;
  border-radius: 4px;
  color: #ffffff;
  font-size: 11px;
  line-height: 18px;
}

.gtd-overdue {
  flex: none;
  padding: 0 6px;
  border: 1px solid #f3d4d1;
  border-radius: 4px;
  background: #fdf1f0;
  color: var(--danger);
  font-size: 11px;
  line-height: 18px;
}

.gtd-content {
  overflow: hidden;
  color: var(--text-soft);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gtd-meta {
  display: flex;
  align-items: center;
  gap: 12px;
  color: var(--muted);
  font-size: 12px;
}

.gtd-category {
  color: var(--accent);
}

.gtd-actions {
  display: flex;
  flex: none;
  gap: 8px;
}

.dialog-mask {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.35);
}

.dialog {
  display: flex;
  flex-direction: column;
  gap: 14px;
  width: 460px;
  max-width: calc(100vw - 32px);
  padding: 20px;
  border-radius: 10px;
  background: var(--panel, #fff);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
}

.dialog-title {
  font-size: 16px;
}

.dialog-text {
  color: var(--muted);
  font-size: 13px;
  word-break: break-all;
}

.textarea {
  height: auto;
  padding: 8px 10px;
  line-height: 1.6;
  resize: vertical;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.btn-danger {
  border-color: #d92d20;
  background: #d92d20;
  color: #ffffff;
}

.btn-danger:hover {
  border-color: #b42318;
  background: #b42318;
  color: #ffffff;
}
</style>
