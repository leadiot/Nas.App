<!--
 * 待办：布局与风格对齐 Nas.Android activity_app_gtd / activity_app_gtd_edit / item_app_gtd_task。
 * 顶部快速添加卡片 + 药丸筛选 + 卡片列表（勾选 / 标题 / 时间 / 删除），空态按筛选切换文案；
 * 编辑界面使用 ScFullscreenDialog，表单拆为「标题/紧要性/优先级/状态」与「备注」两张卡片，
 * 紧要性显示语义标签；删除仍使用居中确认对话框。
-->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, nextTick, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScCard from "@/components/ScCard.vue";
import ScPage from "@/components/ScPage.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { gtdTaskDelete, gtdTaskList, gtdTaskSave, gtdTaskSync, gtdTaskToggle } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { GTD_HANDLE, GTD_CRITICALITY, GTD_CRITICALITY_COLOR, GTD_PRIORITY } from "@/enums";
import { t } from "@/i18n";
import { errorText, formatDateTime } from "@/utils/format";
import "../app.css";

const FILTERS = [
  { value: 0, label: "common.option.all" },
  { value: GTD_HANDLE.TODO, label: "app.gtd.handleTodo" },
  { value: GTD_HANDLE.DOING, label: "app.gtd.handleDoing" },
  { value: GTD_HANDLE.DONE, label: "common.state.done" },
];

const HANDLE_ICONS = {
  [GTD_HANDLE.TODO]: "check_box_outline_blank",
  [GTD_HANDLE.DOING]: "indeterminate_check_box_outline",
  [GTD_HANDLE.DONE]: "check_box_outline",
};

const rows = ref([]);
const filter = ref(GTD_HANDLE.TODO);
const draft = ref("");
const quickInputRef = ref(null);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const editor = ref(false);
const active = ref(false);
const form = ref({
  id: "",
  title: "",
  remark: "",
  criticality: GTD_CRITICALITY.LEVEL_3,
  priority: GTD_PRIORITY.MEDIUM,
  handle: GTD_HANDLE.TODO,
});
usePageToast({ error, notice });


const menuItems = computed(() => [
  { key: "sync", labelKey: "common.action.sync" },
  { key: "clear", labelKey: "app.gtd.clearDone" },
]);

// 与桌面端一致：后端已按 handle / criticality / modifyTime / id 排好序，
// 前端不再按 createTime 二次重排，避免两端列表顺序不一致。
const visible = computed(() => rows.value);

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
  // 点「+」按钮会把焦点移到按钮上，先拉回输入框，避免软键盘收起打断连续录入。
  quickInputRef.value?.focus();
  const title = draft.value.trim();
  if (!title) {
    return;
  }
  try {
    await gtdTaskSave({
      title,
      remark: "",
      criticality: GTD_CRITICALITY.LEVEL_3,
      priority: GTD_PRIORITY.MEDIUM,
      handle: GTD_HANDLE.TODO,
    });
    draft.value = "";
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    // 列表刷新后输入框仍在，显式聚焦保证回车/点击两条路径都以可输入状态结束。
    await nextTick();
    quickInputRef.value?.focus();
  }
}

function openCreate() {
  form.value = {
    id: "",
    title: draft.value.trim(),
    remark: "",
    criticality: GTD_CRITICALITY.LEVEL_3,
    priority: GTD_PRIORITY.MEDIUM,
    handle: GTD_HANDLE.TODO,
  };
  editor.value = true;
}

function handleText(value) {
  return t(FILTERS.find((item) => item.value === value)?.label ?? "app.gtd.handleTodo");
}

// 复选框是二态开关：未完成（待处理/进行中）→ 已完成，已完成 → 待处理。
function toggleTarget(handle) {
  return handle === GTD_HANDLE.DONE ? GTD_HANDLE.TODO : GTD_HANDLE.DONE;
}

function criticalityText(value) {
  const level = GTD_CRITICALITY_COLOR[value] ? value : GTD_CRITICALITY.LEVEL_3;
  return t(`app.gtd.criticalityLevel${level}`);
}

function criticalityColor(value) {
  return GTD_CRITICALITY_COLOR[value] ?? GTD_CRITICALITY_COLOR[GTD_CRITICALITY.LEVEL_3];
}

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

function openEdit(row) {
  form.value = {
    id: row.id,
    title: row.title || "",
    remark: row.remark || "",
    criticality: Number(row.criticality ?? GTD_CRITICALITY.LEVEL_3),
    priority: Number(row.priority ?? GTD_PRIORITY.MEDIUM),
    handle: Number(row.handle ?? GTD_HANDLE.TODO),
  };
  editor.value = true;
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
    editor.value = false;
    draft.value = "";
    notice.value = t("common.state.saved");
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
    notice.value = t("common.state.syncDone");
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
  <ScPage :title="$t('menu.app.gtd')" :back="true" body-class="gtd-page">
    <template #actions>
      <template v-if="active">
        <ScPopupMenu :items="menuItems" align="end" @select="onMenu" />
      </template>
    </template>

    <!-- 快速添加：MaterialCardView + EditText + 圆形主色按钮 -->
    <ScCard bare class="gtd-quick-add">
      <input ref="quickInputRef" v-model="draft" class="gtd-quick-input" :placeholder="$t('app.gtd.addPlaceholder')"
        @keyup.enter="quickAdd" />
      <button type="button" class="gtd-add-btn" :aria-label="$t('common.action.add')" @click="quickAdd">
        <ScIcon name="add" />
      </button>
    </ScCard>

    <!-- 筛选标签：药丸 Chip，选中仅文字与描边变主题色（底色保持白） -->
    <div class="gtd-chips">
      <button v-for="item in FILTERS" :key="item.value ?? 'all'" type="button" class="gtd-chip"
        :class="{ active: filter === item.value }" @click="selectFilter(item.value)">
        {{ $t(item.label) }}
      </button>
    </div>

    <!-- 任务列表 -->
    <div v-if="visible.length" class="gtd-list">
      <ScCard bare v-for="row in visible" :key="row.id" class="gtd-task"
        :class="{ done: row.handle === GTD_HANDLE.DONE }">
        <span class="cell-rail" :class="priorityRail(row.priority)"></span>
        <button type="button" class="gtd-check" :class="`h${row.handle}`"
          :title="$t('app.gtd.toggleTitle', { status: handleText(toggleTarget(row.handle)) })"
          :aria-label="$t('app.gtd.toggleTitle', { status: handleText(toggleTarget(row.handle)) })"
          @click="toggle(row)">
          <ScIcon :name="HANDLE_ICONS[row.handle] ?? HANDLE_ICONS[GTD_HANDLE.TODO]" />
        </button>

        <button type="button" class="gtd-task-main cell-body" @click="openEdit(row)">
          <span class="cell-title" :title="row.title">{{ row.title }}</span>
          <span class="cell-meta">
            <span class="cell-tag solid" :style="{ background: criticalityColor(row.criticality) }">
              {{ criticalityText(row.criticality) }}
            </span>
            <span>{{ formatDateTime(row.modifyTime, "") }}</span>
          </span>
        </button>

        <button type="button" class="gtd-del" :aria-label="$t('common.action.delete')" @click="requestDelete(row)">
          <ScIcon name="delete" />
        </button>
      </ScCard>
    </div>

    <!-- 空态：居中圆形图标 + 提示文案 -->
    <div v-else class="gtd-empty">
      <div class="gtd-empty-icon">
        <ScIcon name="description" />
      </div>
      <p>{{ emptyText }}</p>
    </div>

    <!-- 新增 / 编辑任务：全屏对话框，返回与保存放在 appbar -->
    <ScFullscreenDialog :open="editor" :title='form.id ? $t("common.action.edit") : $t("app.gtd.add")'
      :back="() => (editor = false)" body-class="gtd-edit-body">
      <template #actions>
        <button type="button" :aria-label="$t('common.action.save')" @click="save">
          <ScIcon name="check" />
        </button>
      </template>
      <ScCard bare class="gtd-card">
        <label class="gtd-field">
          <span>{{ $t("app.gtd.titleLabel") }}</span>
          <input v-model="form.title" class="ap-input" :placeholder="$t('app.gtd.addPlaceholder')" />
        </label>
        <label class="gtd-field">
          <span>{{ $t("app.gtd.criticality") }}</span>
          <ScSelect v-model.number="form.criticality" class="ap-select">
            <option v-for="n in 4" :key="n" :value="n">{{ $t(`app.gtd.criticalityLevel${n}`) }}</option>
          </ScSelect>
        </label>
        <label class="gtd-field">
          <span>{{ $t("common.field.priority") }}</span>
          <ScSelect v-model.number="form.priority" class="ap-select">
            <option v-for="n in 3" :key="n" :value="n">{{ $t(`app.gtd.priorityLevel${n}`) }}</option>
          </ScSelect>
        </label>
        <label class="gtd-field">
          <span>{{ $t("common.field.status") }}</span>
          <ScSelect v-model.number="form.handle" class="ap-select">
            <option :value="GTD_HANDLE.TODO">{{ $t("app.gtd.handleTodo") }}</option>
            <option :value="GTD_HANDLE.DOING">{{ $t("app.gtd.handleDoing") }}</option>
            <option :value="GTD_HANDLE.DONE">{{ $t("common.state.done") }}</option>
          </ScSelect>
        </label>
      </ScCard>

      <ScCard bare class="gtd-card">
        <label class="gtd-field">
          <span>{{ $t("app.gtd.remark") }}</span>
          <textarea v-model="form.remark" class="ap-textarea" :placeholder="$t('app.gtd.remark')" />
        </label>
      </ScCard>
    </ScFullscreenDialog>

    <!-- 删除确认保持居中对话框，层级高于全屏编辑页 -->
    <ScDialog :open="dialog === 'delete'" :title="$t('common.action.delete')" @close="dialog = null">
      <p class="ap-hint">{{ $t("common.message.deleteConfirmIrreversible", { name: form.title }) }}</p>
      <template #actions>
        <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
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

/* 页面：原生 activity_app_gtd 为灰底 + 四周 16dp 内边距，内容纵向铺满 */
:deep(.gtd-page) {
  display: flex;
  flex-direction: column;
  padding: 16px;
  gap: 6px;
}

/* ── 快速添加卡片（12dp 圆角 + 1dp 描边，elevation 0） ── */
.gtd-quick-add {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 8px 8px 16px;
}

.gtd-quick-input {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 16px;
}

.gtd-quick-input::placeholder {
  color: var(--sc-on-surface-hint);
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
  background: var(--sc-primary);
  color: var(--sc-on-primary);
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
  border: 1px solid var(--sc-outline);
  border-radius: 999px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 14px;
}

.gtd-chip.active {
  border-color: var(--sc-primary);
  color: var(--sc-primary);
}

/* ── 任务卡片列表：RecyclerView paddingTop 2dp + paddingBottom 8dp ── */
.gtd-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 6px;
  margin-top: 8px;
}

.gtd-task {
  display: flex;
  align-items: center;
  padding: 12px 16px;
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
  color: var(--sc-on-surface-hint);
}

.gtd-check.h1 {
  color: var(--sc-primary);
}

.gtd-check.h2 {
  color: var(--notice-text);
}

.gtd-check.h3 {
  color: var(--sc-success);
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
  overflow: hidden;
  padding: 0 8px;
  border: 0;
  background: transparent;
  text-align: left;
}

/* 按钮内纵向 flex 的标题不保证按父级宽度收缩，显式锁宽保证省略号生效 */
.gtd-task-main .cell-title {
  display: block;
  width: 100%;
  min-width: 0;
}

.gtd-task.done .cell-title {
  color: var(--sc-on-surface-hint);
  text-decoration: line-through;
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
  color: var(--sc-on-surface-hint);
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
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.gtd-empty-icon svg {
  width: 36px;
  height: 36px;
}

.gtd-empty p {
  margin: 16px 0 0;
  color: var(--sc-on-surface-hint);
  font-size: 16px;
}

/* ── 编辑全屏对话框：双卡片 ── */
:deep(.sc-fullscreen-dialog__body.gtd-edit-body) {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
}

.gtd-card {
  padding: 16px;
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

.gtd-field>span {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

:deep(.sc-fullscreen-dialog__body.gtd-edit-body) .ap-textarea {
  min-height: 96px;
}
</style>
