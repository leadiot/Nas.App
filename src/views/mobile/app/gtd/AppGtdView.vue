<!--
 * 待办：布局与风格对齐 Nas.Android activity_app_gtd / activity_app_gtd_edit / item_app_gtd_task。
 * 顶部快速添加卡片 + 药丸筛选 + 卡片列表（勾选 / 标题 / 时间 / 删除），空态按筛选切换文案；
 * 编辑弹窗拆为「标题/紧要性/优先级/状态」与「备注」两张卡片，紧要性显示语义标签。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { gtdTaskDelete, gtdTaskList, gtdTaskSave, gtdTaskSync, gtdTaskToggle } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { GTD_HANDLE, GTD_CRITICALITY, GTD_PRIORITY } from "@/enums";
import { t } from "@/i18n";
import { errorText, formatDateTime } from "@/utils/format";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

const FILTERS = [
  { value: null, label: "common.all" },
  { value: GTD_HANDLE.TODO, label: "app.gtd.handle.todo" },
  { value: GTD_HANDLE.DOING, label: "app.gtd.handle.doing" },
  { value: GTD_HANDLE.DONE, label: "app.gtd.handle.done" },
];

const HANDLE_ICONS = {
  [GTD_HANDLE.TODO]: "app-gtd-todo",
  [GTD_HANDLE.DOING]: "app-gtd-doing",
  [GTD_HANDLE.DONE]: "app-gtd-done",
};

const CRITICALITY_COLORS = {
  [GTD_CRITICALITY.LEVEL_1]: "#ef5350",
  [GTD_CRITICALITY.LEVEL_2]: "#ff8a65",
  [GTD_CRITICALITY.LEVEL_3]: "#ffd54f",
  [GTD_CRITICALITY.LEVEL_4]: "#90caf9",
};

const PRIORITY_COLORS = {
  [GTD_PRIORITY.LOW]: "#90a4ae",
  [GTD_PRIORITY.MEDIUM]: "#42a5f5",
  [GTD_PRIORITY.HIGH]: "#ef5350",
};

const rows = ref([]);
const filter = ref(null);
const draft = ref("");
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const active = ref(false);
const form = ref({
  id: "",
  title: "",
  remark: "",
  criticality: GTD_CRITICALITY.LEVEL_1,
  priority: GTD_PRIORITY.MEDIUM,
  handle: GTD_HANDLE.TODO,
});
usePageToast({ error, notice });

useBackHandler(dialog, () => { dialog.value = null; });

const menuItems = computed(() => [
  { key: "sync", label: t("app.gtd.sync") },
  { key: "clear", label: t("app.gtd.clearDone") },
]);

// 对齐原生：先按 handle 升序，同状态内按创建时间升序。
const visible = computed(() =>
  [...rows.value].sort((a, b) => {
    const t = (a.handle ?? 0) - (b.handle ?? 0);
    if (t !== 0) {
      return t;
    }
    return (a.createTime ?? 0) - (b.createTime ?? 0);
  }),
);

// 空态文案随筛选切换（对齐原生 getEmptyText）。
const emptyText = computed(() => {
  if (filter.value === GTD_HANDLE.TODO) {
    return t("app.gtd.emptyTodo");
  }
  if (filter.value === GTD_HANDLE.DOING) {
    return t("app.gtd.emptyDoing");
  }
  if (filter.value === GTD_HANDLE.DONE) {
    return t("app.gtd.emptyDone");
  }
  return t("app.gtd.empty");
});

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
      criticality: GTD_CRITICALITY.LEVEL_4,
      priority: GTD_PRIORITY.MEDIUM,
      handle: GTD_HANDLE.TODO,
    });
    draft.value = "";
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function openCreate() {
  form.value = {
    id: "",
    title: draft.value.trim(),
    remark: "",
    criticality: GTD_CRITICALITY.LEVEL_1,
    priority: GTD_PRIORITY.MEDIUM,
    handle: GTD_HANDLE.TODO,
  };
  dialog.value = "edit";
}

function handleText(value) {
  return t(FILTERS.find((item) => item.value === value)?.label ?? "app.gtd.handle.todo");
}

function criticalityText(value) {
  const level = CRITICALITY_COLORS[value] ? value : GTD_CRITICALITY.LEVEL_3;
  return t(`app.gtd.criticality.level${level}`);
}

function criticalityColor(value) {
  return CRITICALITY_COLORS[value] ?? CRITICALITY_COLORS[GTD_CRITICALITY.LEVEL_3];
}

function priorityText(value) {
  const level = PRIORITY_COLORS[value] ? value : GTD_PRIORITY.MEDIUM;
  return t(`app.gtd.priority.level${level}`);
}

function priorityColor(value) {
  return PRIORITY_COLORS[value] ?? PRIORITY_COLORS[GTD_PRIORITY.MEDIUM];
}

function openEdit(row) {
  form.value = {
    id: row.id,
    title: row.title || "",
    remark: row.remark || "",
    criticality: Number(row.criticality ?? GTD_CRITICALITY.LEVEL_3),
    priority: Number(row.priority ?? GTD_PRIORITY.MEDIUM),
    handle: Number(row.handle ?? GTD_HANDLE.TODO),
  };
  dialog.value = "edit";
}

async function save() {
  if (!form.value.title.trim()) {
    error.value = t("app.gtd.titleRequired");
    return;
  }
  try {
    await gtdTaskSave({
      ...form.value,
      title: form.value.title.trim(),
      criticality: Number(form.value.criticality),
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
  <div class="ap-page gtd-page">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <!-- 快速添加：MaterialCardView + EditText + 圆形主色按钮 -->
    <div class="gtd-quick-add">
      <input
        v-model="draft"
        class="gtd-quick-input"
        :placeholder="$t('app.gtd.addPlaceholder')"
        @keyup.enter="quickAdd"
      />
      <button type="button" class="gtd-add-btn" :aria-label="$t('app.add')" @click="quickAdd">
        <AppIcon name="plus" />
      </button>
    </div>

    <!-- 筛选标签：药丸 Chip，选中仅文字与描边变主题色（底色保持白） -->
    <div class="gtd-chips">
      <button
        v-for="item in FILTERS"
        :key="item.value ?? 'all'"
        type="button"
        class="gtd-chip"
        :class="{ active: filter === item.value }"
        @click="selectFilter(item.value)"
      >
        {{ $t(item.label) }}
      </button>
    </div>

    <!-- 任务列表 -->
    <div v-if="visible.length" class="gtd-list">
      <div
        v-for="row in visible"
        :key="row.id"
        class="gtd-task"
        :class="{ done: row.handle === GTD_HANDLE.DONE }"
      >
        <button
          type="button"
          class="gtd-check"
          :class="`h${row.handle}`"
          :aria-label="handleText(row.handle)"
          @click="toggle(row)"
        >
          <AppIcon :name="HANDLE_ICONS[row.handle] ?? HANDLE_ICONS[GTD_HANDLE.TODO]" />
        </button>

        <button type="button" class="gtd-task-main" @click="openEdit(row)">
          <span class="gtd-task-title">
            <span class="gtd-tag" :style="{ background: priorityColor(row.priority) }">
              {{ priorityText(row.priority) }}
            </span>
            <span class="gtd-task-name">{{ row.title }}</span>
          </span>
          <span class="gtd-task-meta">
            <span class="gtd-tag" :style="{ background: criticalityColor(row.criticality) }">
              {{ criticalityText(row.criticality) }}
            </span>
            <span class="gtd-task-time">{{ formatDateTime(row.modifyTime, "") }}</span>
          </span>
        </button>

        <button type="button" class="gtd-del" :aria-label="$t('common.delete')" @click="requestDelete(row)">
          <AppIcon name="delete" />
        </button>
      </div>
    </div>

    <!-- 空态：居中圆形图标 + 提示文案 -->
    <div v-else class="gtd-empty">
      <div class="gtd-empty-icon">
        <AppIcon name="doc-text" />
      </div>
      <p>{{ emptyText }}</p>
    </div>

    <!-- 编辑弹窗：对齐 activity_app_gtd_edit 的双卡片结构 -->
    <div v-if="dialog === 'edit'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog gtd-edit-dialog">
        <h3>{{ form.id ? $t("common.edit") : $t("app.gtd.add") }}</h3>

        <div class="gtd-card">
          <label class="gtd-field">
            <span>{{ $t("app.gtd.titleLabel") }}</span>
            <input v-model="form.title" class="ap-input" :placeholder="$t('app.gtd.addPlaceholder')" />
          </label>
          <label class="gtd-field">
            <span>{{ $t("app.gtd.criticality") }}</span>
            <select v-model.number="form.criticality" class="ap-select">
              <option v-for="n in 4" :key="n" :value="n">{{ $t(`app.gtd.criticality.level${n}`) }}</option>
            </select>
          </label>
          <label class="gtd-field">
            <span>{{ $t("app.gtd.priority") }}</span>
            <select v-model.number="form.priority" class="ap-select">
              <option v-for="n in 3" :key="n" :value="n">{{ $t(`app.gtd.priority.level${n}`) }}</option>
            </select>
          </label>
          <label class="gtd-field">
            <span>{{ $t("app.gtd.handle") }}</span>
            <select v-model.number="form.handle" class="ap-select">
              <option :value="GTD_HANDLE.TODO">{{ $t("app.gtd.handle.todo") }}</option>
              <option :value="GTD_HANDLE.DOING">{{ $t("app.gtd.handle.doing") }}</option>
              <option :value="GTD_HANDLE.DONE">{{ $t("app.gtd.handle.done") }}</option>
            </select>
          </label>
        </div>

        <div class="gtd-card">
          <label class="gtd-field">
            <span>{{ $t("app.gtd.remark") }}</span>
            <textarea v-model="form.remark" class="ap-textarea" :placeholder="$t('app.gtd.remark')" />
          </label>
        </div>

        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="save">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.gtd.deleteConfirm", { name: form.title }) }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 页面：原生 activity_app_gtd 为灰底 + 四周 16dp 内边距，内容纵向铺满 */
.gtd-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding: 16px;
  background: var(--bg);
}

/* ── 快速添加卡片（12dp 圆角 + 1dp 描边，elevation 0） ── */
.gtd-quick-add {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 8px 8px 16px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
}

.gtd-quick-input {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 16px;
}

.gtd-quick-input::placeholder {
  color: var(--muted);
}

.gtd-add-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border: 0;
  border-radius: 50%;
  background: var(--brand);
  color: #ffffff;
}

.gtd-add-btn:active {
  opacity: 0.85;
}

.gtd-add-btn svg {
  width: 22px;
  height: 22px;
}

/* ── 筛选药丸标签（corner_radius_round 全圆角，选中文字+描边变主题色） ── */
.gtd-chips {
  display: flex;
  flex: none;
  gap: 8px;
  margin-top: 12px;
  overflow-x: auto;
  white-space: nowrap;
  scrollbar-width: none;
}

.gtd-chips::-webkit-scrollbar {
  display: none;
}

.gtd-chip {
  flex: none;
  min-height: 34px;
  padding: 0 16px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
}

.gtd-chip.active {
  border-color: var(--brand);
  color: var(--brand);
}

/* ── 任务卡片列表：RecyclerView paddingTop 2dp + paddingBottom 8dp ── */
.gtd-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 6px;
  margin-top: 8px;
  padding: 2px 0 8px;
}

.gtd-task {
  display: flex;
  align-items: center;
  padding: 12px 16px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
}

.gtd-task:active {
  background: var(--hover);
}

.gtd-task.done {
  opacity: 0.65;
}

/* 勾选：44dp 触摸区内 18dp 方形选择器（Material CheckBox 左对齐） */
.gtd-check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
}

.gtd-check.h1 {
  color: var(--brand);
}

.gtd-check.h2 {
  color: var(--notice-text);
}

.gtd-check.h3 {
  color: var(--success);
}

.gtd-check svg {
  width: 24px;
  height: 24px;
}

/* 标题 + 时间 */
.gtd-task-main {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  padding: 0 8px;
  border: 0;
  background: transparent;
  text-align: left;
}

.gtd-task-title {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  color: var(--text);
  font-size: 16px;
  font-weight: 500;
  white-space: nowrap;
}

.gtd-task-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gtd-task.done .gtd-task-title {
  color: var(--muted);
  text-decoration: line-through;
}

.gtd-task-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 4px;
}

.gtd-tag {
  flex: none;
  padding: 0 4px;
  border-radius: 4px;
  color: #ffffff;
  font-size: 11px;
  line-height: 16px;
}

.gtd-task-time {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 删除按钮：原生 list_item_menu_size 20dp */
.gtd-del {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
}

.gtd-del svg {
  width: 20px;
  height: 20px;
}

/* ── 空态：占满剩余高度并居中 ── */
.gtd-empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 24px;
  text-align: center;
}

.gtd-empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 88px;
  height: 88px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}

.gtd-empty-icon svg {
  width: 36px;
  height: 36px;
}

.gtd-empty p {
  margin: 16px 0 0;
  color: var(--muted);
  font-size: 16px;
}

/* ── 编辑弹窗：双卡片 ── */
.gtd-edit-dialog .gtd-card {
  margin-bottom: 12px;
  padding: 16px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
}

.gtd-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 12px;
}

.gtd-field:last-child {
  margin-bottom: 0;
}

.gtd-field > span {
  color: var(--muted);
  font-size: 12px;
}

.gtd-edit-dialog .ap-textarea {
  min-height: 96px;
}
</style>
