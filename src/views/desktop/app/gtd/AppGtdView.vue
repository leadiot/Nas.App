/**
* 待办视图
*/
<script setup>
import { onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import PageShell from "@/components/PageShell.vue";
import {
  gtdDetailDelete,
  gtdDetailList,
  gtdDetailSave,
  gtdTaskDelete,
  gtdTaskList,
  gtdTaskSave,
  gtdTaskSync,
  gtdTaskToggle,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { GTD_HANDLE, GTD_NOTICE, GTD_CRITICALITY, GTD_PRIORITY, GTD_REMIND } from "@/enums";
import { errorText, formatDateTime } from "@/utils/format";

const FILTERS = [
  { value: null, label: "common.all" },
  { value: GTD_HANDLE.TODO, label: "tools.gtd.handle.todo" },
  { value: GTD_HANDLE.DOING, label: "tools.gtd.handle.doing" },
  { value: GTD_HANDLE.DONE, label: "tools.gtd.handle.done" },
];

const HANDLE_KEYS = {
  [GTD_HANDLE.TODO]: "tools.gtd.handle.todo",
  [GTD_HANDLE.DOING]: "tools.gtd.handle.doing",
  [GTD_HANDLE.DONE]: "tools.gtd.handle.done",
};

const HANDLE_NEXT = {
  [GTD_HANDLE.TODO]: GTD_HANDLE.DOING,
  [GTD_HANDLE.DOING]: GTD_HANDLE.DONE,
  [GTD_HANDLE.DONE]: GTD_HANDLE.TODO,
};

const HANDLE_ICONS = {
  [GTD_HANDLE.TODO]: "app-gtd-todo",
  [GTD_HANDLE.DOING]: "app-gtd-doing",
  [GTD_HANDLE.DONE]: "app-gtd-done",
};

const CRITICALITY_KEYS = {
  [GTD_CRITICALITY.LEVEL_1]: "tools.gtd.criticality.level1",
  [GTD_CRITICALITY.LEVEL_2]: "tools.gtd.criticality.level2",
  [GTD_CRITICALITY.LEVEL_3]: "tools.gtd.criticality.level3",
  [GTD_CRITICALITY.LEVEL_4]: "tools.gtd.criticality.level4",
};

const CRITICALITY_COLOR = {
  [GTD_CRITICALITY.LEVEL_1]: "#ef5350",
  [GTD_CRITICALITY.LEVEL_2]: "#ff8a65",
  [GTD_CRITICALITY.LEVEL_3]: "#ffd54f",
  [GTD_CRITICALITY.LEVEL_4]: "#90caf9",
};

const PRIORITY_KEYS = {
  [GTD_PRIORITY.LOW]: "tools.gtd.priority.level1",
  [GTD_PRIORITY.MEDIUM]: "tools.gtd.priority.level2",
  [GTD_PRIORITY.HIGH]: "tools.gtd.priority.level3",
};

const PRIORITY_COLOR = {
  [GTD_PRIORITY.LOW]: "#90a4ae",
  [GTD_PRIORITY.MEDIUM]: "#42a5f5",
  [GTD_PRIORITY.HIGH]: "#ef5350",
};

const REMIND_KEYS = {
  [GTD_REMIND.CLOSE]: "tools.gtd.remind.close",
  [GTD_REMIND.OPEN]: "tools.gtd.remind.open",
};

const NOTICE_KEYS = {
  [GTD_NOTICE.NONE]: "tools.gtd.notice.none",
  [GTD_NOTICE.SMS]: "tools.gtd.notice.sms",
  [GTD_NOTICE.EMAIL]: "tools.gtd.notice.email",
  [GTD_NOTICE.ALERT]: "tools.gtd.notice.alert",
};

const tasks = ref([]);
const quickTitle = ref("");
const quickAdding = ref(false);
const filter = ref(null);
const loading = ref(false);
const syncing = ref(false);
const error = ref("");
const notice = ref("");

const dialogOpen = ref(false);
const editing = ref(false);
const formError = ref("");
const form = reactive({
  id: "",
  title: "",
  remark: "",
  handle: GTD_HANDLE.TODO,
  criticality: GTD_CRITICALITY.LEVEL_3,
  priority: GTD_PRIORITY.MEDIUM,
  remind: GTD_REMIND.CLOSE,
  notice: GTD_NOTICE.NONE,
  cron: "",
  nextTime: "",
});

const details = ref([]);
const detailTitle = ref("");
const detailError = ref("");

usePageToast({ error, notice, detailError });

const pendingDelete = ref(null);

function pad(value) {
  return String(value).padStart(2, "0");
}

/** 毫秒时间戳转 datetime-local 输入值。 */
function dateTimeText(millis) {
  const value = Number(millis ?? 0);
  if (!value) {
    return "";
  }

  const date = new Date(value);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** datetime-local 输入值转毫秒时间戳。 */
function toMillis(text) {
  if (!text) {
    return 0;
  }

  const value = new Date(text).getTime();
  return Number.isNaN(value) ? 0 : value;
}

function isOverdue(task) {
  if (!task.nextTime || task.handle === GTD_HANDLE.DONE) {
    return false;
  }

  return task.nextTime < Date.now();
}

function statusText(value) {
  return t(HANDLE_KEYS[value] ?? "common.unknown");
}

function criticalityText(value) {
  return t(CRITICALITY_KEYS[value] ?? CRITICALITY_KEYS[GTD_CRITICALITY.LEVEL_3]);
}

function priorityText(value) {
  return t(PRIORITY_KEYS[value] ?? PRIORITY_KEYS[GTD_PRIORITY.MEDIUM]);
}

function criticalityColor(value) {
  return CRITICALITY_COLOR[value] ?? CRITICALITY_COLOR[GTD_CRITICALITY.LEVEL_3];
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

async function loadDetails(headerId) {
  if (!headerId) {
    details.value = [];
    return;
  }

  detailError.value = "";
  try {
    details.value = (await gtdDetailList(headerId)) ?? [];
  } catch (e) {
    detailError.value = errorText(e);
    details.value = [];
  }
}

function resetForm() {
  form.id = "";
  form.title = "";
  form.remark = "";
  form.handle = GTD_HANDLE.TODO;
  form.criticality = GTD_CRITICALITY.LEVEL_3;
  form.priority = GTD_PRIORITY.MEDIUM;
  form.remind = GTD_REMIND.CLOSE;
  form.notice = GTD_NOTICE.NONE;
  form.cron = "";
  form.nextTime = "";
  formError.value = "";
  details.value = [];
  detailTitle.value = "";
  detailError.value = "";
}

function openCreate() {
  resetForm();
  editing.value = false;
  dialogOpen.value = true;
}

function openEdit(task) {
  form.id = task.id;
  form.title = task.title;
  form.remark = task.remark ?? "";
  form.handle = task.handle;
  form.criticality = task.criticality;
  form.priority = Number(task.priority ?? GTD_PRIORITY.MEDIUM);
  form.remind = task.remind;
  form.notice = task.notice;
  form.cron = task.cron ?? "";
  form.nextTime = dateTimeText(task.nextTime);
  formError.value = "";
  detailTitle.value = "";
  detailError.value = "";
  editing.value = true;
  dialogOpen.value = true;
  loadDetails(task.id);
}

function closeDialog() {
  dialogOpen.value = false;
}

async function quickAdd() {
  const title = quickTitle.value.trim();
  if (!title || quickAdding.value) return;
  quickAdding.value = true;
  error.value = "";
  try {
    await gtdTaskSave({
      title,
      remark: "",
      handle: GTD_HANDLE.TODO,
      criticality: GTD_CRITICALITY.LEVEL_3,
      priority: GTD_PRIORITY.MEDIUM,
      remind: GTD_REMIND.CLOSE,
      notice: GTD_NOTICE.NONE,
      cron: "",
      nextTime: 0,
    });
    quickTitle.value = "";
    notice.value = t("tools.gtd.created");
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    quickAdding.value = false;
  }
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
      remark: form.remark,
      handle: Number(form.handle),
      criticality: Number(form.criticality),
      priority: Number(form.priority),
      remind: Number(form.remind),
      notice: Number(form.notice),
      cron: form.cron,
      nextTime: toMillis(form.nextTime),
    });
    closeDialog();
    notice.value = t(editing.value ? "tools.gtd.updated" : "tools.gtd.created");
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

async function syncTasks() {
  if (syncing.value) {
    return;
  }

  syncing.value = true;
  error.value = "";
  notice.value = "";
  try {
    const result = await gtdTaskSync();
    notice.value = t("tools.gtd.syncResult", {
      uploaded: result?.uploaded ?? 0,
      downloaded: result?.downloaded ?? 0,
      failed: result?.failed ?? 0,
    });
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
  }
}

async function addDetail() {
  const title = detailTitle.value.trim();
  if (!title || !form.id) {
    return;
  }

  detailError.value = "";
  try {
    const saved = await gtdDetailSave({
      headerId: form.id,
      title,
      priority: Number(form.criticality),
      remind: Number(form.remind),
      notice: Number(form.notice),
      handle: GTD_HANDLE.TODO,
    });
    details.value = [...details.value, saved];
    detailTitle.value = "";
  } catch (e) {
    detailError.value = errorText(e);
  }
}

async function toggleDetail(detail) {
  detailError.value = "";
  try {
    const saved = await gtdDetailSave({
      id: detail.id,
      headerId: detail.headerId,
      time: detail.time,
      title: detail.title,
      remark: detail.remark,
      priority: detail.priority,
      remind: detail.remind,
      notice: detail.notice,
      handle:
        detail.handle === GTD_HANDLE.DONE ? GTD_HANDLE.TODO : GTD_HANDLE.DONE,
    });
    details.value = details.value.map((item) =>
      item.id === saved.id ? saved : item,
    );
  } catch (e) {
    detailError.value = errorText(e);
  }
}

async function removeDetail(detail) {
  detailError.value = "";
  try {
    await gtdDetailDelete([detail.id]);
    details.value = details.value.filter((item) => item.id !== detail.id);
  } catch (e) {
    detailError.value = errorText(e);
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
    notice.value = t("tools.gtd.deleted");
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
      <button type="button" class="btn" :disabled="syncing" @click="syncTasks">
        {{ syncing ? $t("tools.gtd.syncing") : $t("tools.gtd.sync") }}
      </button>
      <button type="button" class="btn btn-primary" @click="openCreate">{{ $t("tools.gtd.create") }}</button>
      <button type="button" class="btn" :disabled="loading" @click="load()">{{ $t("common.refresh") }}</button>
    </template>

    <input v-model="quickTitle" class="input gtd-quick-input" :placeholder="$t('app.gtd.addPlaceholder')"
      :disabled="quickAdding" @keyup.enter="quickAdd" />

    <div class="seg">
      <button v-for="item in FILTERS" :key="String(item.value)" type="button" class="seg-item"
        :class="{ active: filter === item.value }" @click="setFilter(item.value)">
        {{ $t(item.label) }}
      </button>
    </div>

    <div class="gtd-list">
      <p v-if="loading" class="gtd-empty">{{ $t("common.loading") }}</p>
      <p v-else-if="tasks.length === 0" class="gtd-empty">{{ $t("tools.gtd.empty") }}</p>
      <template v-else>
        <article v-for="task in tasks" :key="task.id" class="gtd-item">
          <button type="button" class="gtd-status" :class="`h${task.handle}`"
            :title="$t('tools.gtd.toggleTitle', { status: statusText(HANDLE_NEXT[task.handle] ?? GTD_HANDLE.TODO) })"
            :aria-label="statusText(task.handle)" @click="toggleStatus(task)">
            <AppIcon :name="HANDLE_ICONS[task.handle] ?? HANDLE_ICONS[GTD_HANDLE.TODO]" />
          </button>

          <div class="gtd-main">
            <div class="gtd-head">
              <span class="gtd-title" :class="{ done: task.handle === GTD_HANDLE.DONE }">{{ task.title }}</span>
              <span v-if="isOverdue(task)" class="gtd-overdue">{{ $t("tools.gtd.overdue") }}</span>
              <span v-if="task.syncHandle === 1" class="gtd-pending"
                :title="task.syncMessage || $t('tools.gtd.pendingSync')">
                {{ $t("tools.gtd.pendingSync") }}
              </span>
            </div>
            <p v-if="task.remark" class="gtd-content">{{ task.remark }}</p>
            <div class="gtd-meta">
              <span class="gtd-criticality" :style="{ background: criticalityColor(task.criticality) }">
                {{ criticalityText(task.criticality) }}
              </span>
              <span class="gtd-priority"
                :style="{ background: PRIORITY_COLOR[task.priority] || PRIORITY_COLOR[GTD_PRIORITY.MEDIUM] }">
                {{ priorityText(task.priority) }}
              </span>
              <span>{{ formatDateTime(task.modifyTime, "") }}</span>
              <span v-if="task.nextTime">{{ $t("tools.gtd.due", { date: formatDateTime(task.nextTime) }) }}</span>
              <span v-else>{{ $t("tools.gtd.noDue") }}</span>
              <span v-if="task.cron">{{ $t("tools.gtd.cron") }}: {{ task.cron }}</span>
            </div>
          </div>

          <div class="gtd-actions">
            <button type="button" class="gtd-action" :title="$t('common.edit')" :aria-label="$t('common.edit')"
              @click="openEdit(task)">
              <AppIcon name="edit" />
            </button>
            <button type="button" class="gtd-action danger" :title="$t('common.delete')"
              :aria-label="$t('common.delete')" @click="requestDelete(task)">
              <AppIcon name="delete" />
            </button>
          </div>
        </article>
      </template>
    </div>

    <div v-if="dialogOpen" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog gtd-dialog">
        <h3 class="dialog-title">{{ $t(editing ? "tools.gtd.editTitle" : "tools.gtd.createTitle") }}</h3>

        <div class="form-row">
          <label>{{ $t("tools.gtd.formTitle") }}</label>
          <input v-model="form.title" class="input" :placeholder="$t('tools.gtd.titlePlaceholder')" />
        </div>

        <div class="form-row">
          <label>{{ $t("tools.gtd.remark") }}</label>
          <textarea v-model="form.remark" class="input textarea" rows="3"
            :placeholder="$t('tools.gtd.contentPlaceholder')" />
        </div>

        <div class="form-grid">
          <div class="form-row">
            <label>{{ $t("common.status") }}</label>
            <select v-model.number="form.handle" class="select">
              <option v-for="(key, value) in HANDLE_KEYS" :key="value" :value="Number(value)">
                {{ $t(key) }}
              </option>
            </select>
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.criticality") }}</label>
            <select v-model.number="form.criticality" class="select">
              <option v-for="(key, value) in CRITICALITY_KEYS" :key="value" :value="Number(value)">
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
            <input v-model="form.nextTime" class="input" type="datetime-local" />
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.remind") }}</label>
            <select v-model.number="form.remind" class="select" disabled>
              <option v-for="(key, value) in REMIND_KEYS" :key="value" :value="Number(value)">
                {{ $t(key) }}
              </option>
            </select>
          </div>

          <div class="form-row">
            <label>{{ $t("tools.gtd.notice") }}</label>
            <select v-model.number="form.notice" class="select" disabled>
              <option v-for="(key, value) in NOTICE_KEYS" :key="value" :value="Number(value)">
                {{ $t(key) }}
              </option>
            </select>
          </div>

        </div>

        <p v-if="formError" class="form-status error">{{ formError }}</p>

        <div class="dialog-actions">
          <button type="button" class="btn" @click="closeDialog">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="saveTask">{{ $t("common.save") }}</button>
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
.gtd-quick-input {
  width: 100%;
}

.gtd-notice {
  padding: 10px 12px;
  border: 1px solid var(--success-border);
  border-radius: 6px;
  background: var(--success-soft);
  color: var(--success);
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
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  background: none;
  color: var(--text-soft);
  cursor: pointer;
}

.gtd-status svg {
  display: block;
  width: 24px;
  height: 24px;
}

.gtd-status:hover {
  color: var(--accent);
}

.gtd-status.h1 {
  color: var(--accent);
}

.gtd-status.h2 {
  color: var(--notice-text);
}

.gtd-status.h3 {
  color: var(--success);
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

.gtd-criticality,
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
  border: 1px solid var(--danger-border);
  border-radius: 4px;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 11px;
  line-height: 18px;
}

.gtd-pending {
  flex: none;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--panel-alt);
  color: var(--muted);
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

.gtd-actions {
  display: flex;
  flex: none;
  gap: 8px;
}

.gtd-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  background: none;
  color: var(--text-soft);
  cursor: pointer;
}

.gtd-action svg {
  display: block;
  width: 20px;
  height: 20px;
}

.gtd-action:hover {
  color: var(--accent);
}

.gtd-action.danger:hover {
  color: var(--danger);
}

.gtd-dialog {
  max-height: calc(100vh - 48px);
  overflow-y: auto;
}

.gtd-details {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}

.gtd-details-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 600;
}

.gtd-details-count {
  color: var(--muted);
  font-size: 12px;
  font-weight: 400;
}

.gtd-detail-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.gtd-detail {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
}

.gtd-detail-title {
  flex: 1;
  min-width: 0;
  word-break: break-all;
}

.gtd-detail-title.done {
  color: var(--muted);
  text-decoration: line-through;
}

.gtd-detail-empty {
  color: var(--muted);
  font-size: 12px;
}

.gtd-detail-add {
  display: flex;
  gap: 8px;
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

.btn-danger:hover {
  border-color: #b42318;
  background: #b42318;
  color: #ffffff;
}
</style>
