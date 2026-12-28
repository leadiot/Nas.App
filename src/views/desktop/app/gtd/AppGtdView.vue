/**
* 待办视图
*/
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, nextTick, onMounted, reactive, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSegmented from "@/components/ScSegmented.vue";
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
import {
  GTD_HANDLE,
  GTD_NOTICE,
  GTD_CRITICALITY,
  GTD_CRITICALITY_COLOR,
  GTD_PRIORITY,
  GTD_REMIND,
} from "@/enums";
import { errorText, formatDateTime } from "@/utils/format";

// ScSegmented 的 items 契约：key 为选中值（null 表示「全部」），labelKey 走 $t。
const FILTERS = [
  { key: 0, labelKey: "common.option.all" },
  { key: GTD_HANDLE.TODO, labelKey: "app.gtd.handleTodo" },
  { key: GTD_HANDLE.DOING, labelKey: "app.gtd.handleDoing" },
  { key: GTD_HANDLE.DONE, labelKey: "common.state.done" },
];

const HANDLE_KEYS = {
  [GTD_HANDLE.TODO]: "app.gtd.handleTodo",
  [GTD_HANDLE.DOING]: "app.gtd.handleDoing",
  [GTD_HANDLE.DONE]: "common.state.done",
};

// 复选框是二态开关：未完成（待处理/进行中）→ 已完成，已完成 → 待处理。
// 需要指定进行中等具体状态时，在编辑对话框里选。
const HANDLE_NEXT = {
  [GTD_HANDLE.TODO]: GTD_HANDLE.DONE,
  [GTD_HANDLE.DOING]: GTD_HANDLE.DONE,
  [GTD_HANDLE.DONE]: GTD_HANDLE.TODO,
};

const HANDLE_ICONS = {
  [GTD_HANDLE.TODO]: "check_box_outline_blank",
  [GTD_HANDLE.DOING]: "indeterminate_check_box_outline",
  [GTD_HANDLE.DONE]: "check_box_outline",
};

const CRITICALITY_KEYS = {
  [GTD_CRITICALITY.LEVEL_1]: "app.gtd.criticalityLevel1",
  [GTD_CRITICALITY.LEVEL_2]: "app.gtd.criticalityLevel2",
  [GTD_CRITICALITY.LEVEL_3]: "app.gtd.criticalityLevel3",
  [GTD_CRITICALITY.LEVEL_4]: "app.gtd.criticalityLevel4",
};

const PRIORITY_KEYS = {
  [GTD_PRIORITY.LOW]: "app.gtd.priorityLevel1",
  [GTD_PRIORITY.MEDIUM]: "app.gtd.priorityLevel2",
  [GTD_PRIORITY.HIGH]: "app.gtd.priorityLevel3",
};

const REMIND_KEYS = {
  [GTD_REMIND.CLOSE]: "app.gtd.remindClose",
  [GTD_REMIND.OPEN]: "app.gtd.remindOpen",
};

const NOTICE_KEYS = {
  [GTD_NOTICE.NONE]: "app.gtd.noticeNone",
  [GTD_NOTICE.SMS]: "menu.app.sms",
  [GTD_NOTICE.EMAIL]: "app.gtd.noticeEmail",
  [GTD_NOTICE.ALERT]: "app.gtd.noticeAlert",
};

const tasks = ref([]);
const quickTitle = ref("");
const quickAdding = ref(false);
const quickInputRef = ref(null);
const filter = ref(GTD_HANDLE.TODO);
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
  return t(HANDLE_KEYS[value] ?? "common.state.unknown");
}

function criticalityText(value) {
  return t(CRITICALITY_KEYS[value] ?? CRITICALITY_KEYS[GTD_CRITICALITY.LEVEL_3]);
}

function priorityText(value) {
  return t(PRIORITY_KEYS[value] ?? PRIORITY_KEYS[GTD_PRIORITY.MEDIUM]);
}

/** 优先级改用行首竖向色条，与移动端保持一致的语义映射。 */
function priorityRail(value) {
  const level = Number(value) || GTD_PRIORITY.MEDIUM;
  if (level === GTD_PRIORITY.HIGH) {
    return "danger";
  }
  if (level === GTD_PRIORITY.MEDIUM) {
    return "brand";
  }
  return "";
}

function criticalityColor(value) {
  return GTD_CRITICALITY_COLOR[value] ?? GTD_CRITICALITY_COLOR[GTD_CRITICALITY.LEVEL_3];
}

const moreItems = computed(() => [
  { key: "create", labelKey: "app.gtd.create" },
  { key: "divider", divider: true },
  { key: "sync", labelKey: syncing.value ? "common.state.syncing" : "common.action.sync", disabled: syncing.value },
]);
function onMore(key) {
  if (key === "create") openCreate();
  else if (key === "sync") syncTasks();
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

/** v-model 已更新 filter，change 只负责筛选后的业务副作用（重新请求）。 */
function onFilterChange() {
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
    notice.value = t("app.gtd.created");
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    quickAdding.value = false;
    // 添加期间输入框被 disabled 会丢焦点；解除禁用后把焦点还回去，方便连续录入。
    await nextTick();
    quickInputRef.value?.focus();
  }
}

async function saveTask() {
  if (!form.title.trim()) {
    formError.value = t("app.gtd.titleRequired");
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
    notice.value = t(editing.value ? "app.gtd.updated" : "app.gtd.created");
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
    notice.value = t("common.message.syncResult", {
      upload: result?.uploaded ?? 0,
      download: result?.downloaded ?? 0,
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
    notice.value = t("app.gtd.deleted");
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

onMounted(() => load());
</script>

<template>
  <ScPage layout="fill" :title="$t('app.gtd.title')" :description="$t('app.gtd.description')">
    <template #actions>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load()">
        <ScIcon name="refresh" />
      </ScButton>
      <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
    </template>

    <ScInputGroup class="gtd-quick-group">
      <input ref="quickInputRef" v-model="quickTitle" class="input" type="text" :placeholder="$t('app.gtd.addPlaceholder')"
        :disabled="quickAdding" @keyup.enter="quickAdd" />
      <ScButton :disabled="quickAdding || !quickTitle.trim()" @click="quickAdd">
        {{ $t("common.action.add") }}
      </ScButton>
    </ScInputGroup>

    <ScSegmented v-model="filter" :items="FILTERS" :aria-label="$t('common.field.status')" @change="onFilterChange" />

    <div class="gtd-list">
      <p v-if="loading" class="gtd-empty">{{ $t("common.state.loading") }}</p>
      <p v-else-if="tasks.length === 0" class="gtd-empty">{{ $t("app.gtd.empty") }}</p>
      <template v-else>
        <article v-for="task in tasks" :key="task.id" class="gtd-item">
          <span class="cell-rail" :class="priorityRail(task.priority)"
            :title="`${$t('common.field.priority')} ${priorityText(task.priority)}`"
            :aria-label="`${$t('common.field.priority')} ${priorityText(task.priority)}`" />
          <button type="button" class="gtd-status" :class="`h${task.handle}`"
            :title="$t('app.gtd.toggleTitle', { status: statusText(HANDLE_NEXT[task.handle] ?? GTD_HANDLE.DONE) })"
            :aria-label="$t('app.gtd.toggleTitle', { status: statusText(HANDLE_NEXT[task.handle] ?? GTD_HANDLE.DONE) })"
            @click="toggleStatus(task)">
            <ScIcon :name="HANDLE_ICONS[task.handle] ?? HANDLE_ICONS[GTD_HANDLE.TODO]" />
          </button>

          <div class="gtd-main">
            <div class="gtd-head">
              <span class="gtd-title" :class="{ done: task.handle === GTD_HANDLE.DONE }">{{ task.title }}</span>
              <span v-if="isOverdue(task)" class="gtd-overdue">{{ $t("app.gtd.overdue") }}</span>
              <span v-if="task.syncHandle === 1" class="gtd-pending"
                :title="task.syncMessage || $t('app.gtd.pendingSync')">
                {{ $t("app.gtd.pendingSync") }}
              </span>
            </div>
            <p v-if="task.remark" class="gtd-content">{{ task.remark }}</p>
            <div class="gtd-meta">
              <span class="gtd-criticality" :style="{ background: criticalityColor(task.criticality) }">
                {{ criticalityText(task.criticality) }}
              </span>
              <span>{{ formatDateTime(task.modifyTime, "") }}</span>
              <span v-if="task.nextTime">{{ $t("app.gtd.due", { date: formatDateTime(task.nextTime) }) }}</span>
              <span v-else>{{ $t("app.gtd.noDue") }}</span>
              <span v-if="task.cron">{{ $t("app.gtd.cron") }}: {{ task.cron }}</span>
            </div>
          </div>

          <div class="gtd-actions">
            <button type="button" class="gtd-action" :title="$t('common.action.edit')" :aria-label="$t('common.action.edit')"
              @click="openEdit(task)">
              <ScIcon name="edit" />
            </button>
            <button type="button" class="gtd-action danger" :title="$t('common.action.delete')"
              :aria-label="$t('common.action.delete')" @click="requestDelete(task)">
              <ScIcon name="delete" />
            </button>
          </div>
        </article>
      </template>
    </div>

    <ScDialog :open="dialogOpen" :title='$t(editing ? "app.gtd.editTitle" : "app.gtd.create")' @close="closeDialog">

      <div class="form-row">
        <label>{{ $t("app.gtd.formTitle") }}</label>
        <input v-model="form.title" class="input" :placeholder="$t('app.gtd.titlePlaceholder')" />
      </div>

      <div class="form-row">
        <label>{{ $t("app.gtd.remark") }}</label>
        <textarea v-model="form.remark" class="input textarea" rows="3"
          :placeholder="$t('app.gtd.contentPlaceholder')" />
      </div>

      <div class="form-grid">
        <div class="form-row">
          <label>{{ $t("common.field.status") }}</label>
          <ScSelect v-model.number="form.handle">
            <option v-for="(key, value) in HANDLE_KEYS" :key="value" :value="Number(value)">
              {{ $t(key) }}
            </option>
          </ScSelect>
        </div>

        <div class="form-row">
          <label>{{ $t("app.gtd.criticality") }}</label>
          <ScSelect v-model.number="form.criticality">
            <option v-for="(key, value) in CRITICALITY_KEYS" :key="value" :value="Number(value)">
              {{ $t(key) }}
            </option>
          </ScSelect>
        </div>

        <div class="form-row">
          <label>{{ $t("common.field.priority") }}</label>
          <ScSelect v-model.number="form.priority">
            <option v-for="(key, value) in PRIORITY_KEYS" :key="value" :value="Number(value)">
              {{ $t(key) }}
            </option>
          </ScSelect>
        </div>

        <div class="form-row">
          <label>{{ $t("app.gtd.dueDate") }}</label>
          <input v-model="form.nextTime" class="input" type="datetime-local" />
        </div>

        <div class="form-row">
          <label>{{ $t("app.gtd.remind") }}</label>
          <ScSelect v-model.number="form.remind" disabled>
            <option v-for="(key, value) in REMIND_KEYS" :key="value" :value="Number(value)">
              {{ $t(key) }}
            </option>
          </ScSelect>
        </div>

        <div class="form-row">
          <label>{{ $t("app.gtd.notice") }}</label>
          <ScSelect v-model.number="form.notice" disabled>
            <option v-for="(key, value) in NOTICE_KEYS" :key="value" :value="Number(value)">
              {{ $t(key) }}
            </option>
          </ScSelect>
        </div>

      </div>

      <p v-if="formError" class="form-status error">{{ formError }}</p>
      <template #actions>
        <ScButton @click="closeDialog">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" @click="saveTask">{{ $t("common.action.save") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!pendingDelete" :title='$t("app.gtd.deleteTitle")' @close="pendingDelete = null">
      <p class="dialog-text">{{ $t("common.message.deleteConfirmIrreversible", { name: pendingDelete.title }) }}</p>
      <template #actions>
        <ScButton @click="pendingDelete = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.gtd-quick-group {
  display: flex;
  flex: none;
  width: 100%;
}

.gtd-quick-group > .input {
  flex: 1;
}

.gtd-notice {
  padding: 10px 12px;
  border: 1px solid var(--sc-success-border);
  border-radius: 6px;
  background: var(--sc-success-soft);
  color: var(--sc-success);
  font-size: 13px;
}

.gtd-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.gtd-empty {
  padding: 48px 12px;
  border: 1px dashed var(--sc-outline);
  border-radius: 8px;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
  text-align: center;
}

.gtd-item {
  position: relative;
  display: flex;
  align-items: flex-start;
  gap: 12px;
  overflow: hidden;
  padding: 12px 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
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
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.gtd-status svg {
  display: block;
  width: 24px;
  height: 24px;
}

.gtd-status:hover {
  color: var(--sc-primary);
}

.gtd-status.h1 {
  color: var(--sc-primary);
}

.gtd-status.h2 {
  color: var(--notice-text);
}

.gtd-status.h3 {
  color: var(--sc-success);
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
  color: var(--sc-on-surface);
  word-break: break-all;
}

.gtd-title.done {
  color: var(--sc-on-surface-hint);
  text-decoration: line-through;
}

.gtd-criticality {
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
  border: 1px solid var(--sc-error-border);
  border-radius: 4px;
  background: var(--sc-error-soft);
  color: var(--sc-error);
  font-size: 11px;
  line-height: 18px;
}

.gtd-pending {
  flex: none;
  padding: 0 6px;
  border: 1px solid var(--sc-outline);
  border-radius: 4px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-hint);
  font-size: 11px;
  line-height: 18px;
}

.gtd-content {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gtd-meta {
  display: flex;
  align-items: center;
  gap: 12px;
  color: var(--sc-on-surface-hint);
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
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.gtd-action svg {
  display: block;
  width: 20px;
  height: 20px;
}

.gtd-action:hover {
  color: var(--sc-primary);
}

.gtd-action.danger:hover {
  color: var(--sc-error);
}

.gtd-details {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 12px;
  border-top: 1px solid var(--sc-outline);
}

.gtd-details-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 600;
}

.gtd-details-count {
  color: var(--sc-on-surface-hint);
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
  color: var(--sc-on-surface-hint);
  text-decoration: line-through;
}

.gtd-detail-empty {
  color: var(--sc-on-surface-hint);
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
  background: var(--sc-surface);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
}

.dialog-text {
  color: var(--sc-on-surface-hint);
  font-size: 13px;
  word-break: break-all;
}

.textarea {
  height: auto;
  padding: 8px 10px;
  line-height: 1.6;
  resize: vertical;
}

</style>
