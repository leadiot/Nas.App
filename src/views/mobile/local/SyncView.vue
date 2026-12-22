<!--
 * 移动版「同步文件」：对齐 Nas.Android 的 ResLocalActivity ——
 * 按本地资源台账浏览某个同步目录下已同步的文件，目录栈下钻；
 * 顶部浅灰面包屑区显示当前目录与条目数，列表为圆形图标 + 加粗文件名 +
 * 单行描述 + 右箭头 + 通栏分隔线，文件项左滑露出「详情」，底部固定「返回上层」；
 * 加载 / 空态由 ScList 内建承担。点击文件按类型压栈打开 views/mobile/viewer 下的独立查看器，
 * 列表页由 KeepAlive 保留目录层级。提示统一走全局 Toast。
 -->
<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { closeOpenSwipe } from "@/composables/useSwipe";
import { buildRuleFromEntry } from "@/composables/syncRuleText";
import { useQuickRule } from "@/composables/useQuickRule";
import { syncFileList } from "@/api";
import { showToast, usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack, setMobileTitle } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText, formatShortTime, formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";
import { activeFolder } from "@/views/common/folderFiles";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { joinLocalPath, recordAccess } from "@/views/common/openFile";
import { useBackHandler } from "@/composables/useBackHandler";

// 左滑动作：文件项「加规则 / 详情」，目录项「加规则」（对齐桌面行操作）。
const FILE_SWIPE_ACTIONS = computed(() => [
  { key: "rule", label: t("sync.quickRule.add") },
  { key: "detail", label: t("common.action.details") },
]);
const DIR_SWIPE_ACTIONS = computed(() => [{ key: "rule", label: t("sync.quickRule.add") }]);

// 规则助手弹窗：先选类型、预览将写入的规则，再确认。
const RULE_KINDS = [
  { key: "ext", labelKey: "sync.quickRule.ext" },
  { key: "name", labelKey: "sync.quickRule.name" },
  { key: "path", labelKey: "sync.quickRule.path" },
];
const DIR_RULE_KINDS = [
  { key: "dir-any", labelKey: "sync.quickRule.dirAny" },
  { key: "dir-path", labelKey: "sync.quickRule.dirPath" },
];

const root = ref(null);
// 目录栈：根层不带 dirId，由后端解析成根记录编号；进入子目录时按记录 id 下钻。
const stack = ref([]);
const entries = ref([]);
const loading = ref(false);
const error = ref("");

// 移动端统一用全局 Toast 展示错误，不渲染内联提示
usePageToast({ error });

const active = ref(false); // 控制 ScPage #actions 中刷新按钮的显示（由宿主 ScAppBar 渲染）
const detail = ref(null); // 左滑「详情」弹窗的条目
const ruleEntry = ref(null); // 左滑「加规则」弹窗的条目
const ruleKind = ref("ext");
const ruleDelete = ref(false);
const ruleScan = ref(false);
const deleteConfirmOpen = ref(false);
const deleteCount = ref(0);
const deleteDirs = ref(0);
const { busy: ruleBusy, scanning: ruleScanning, previewDelete, addRule } = useQuickRule();

const ruleKinds = computed(() => (ruleEntry.value?.isDir ? DIR_RULE_KINDS : RULE_KINDS));
const rulePreview = computed(() =>
  ruleEntry.value ? buildRuleFromEntry(ruleEntry.value, ruleKind.value) : "",
);

// 系统返回键：目录下钻时回上一级，根目录交由布局退页面（详情弹层由 ScDialog 接管）
useBackHandler(() => stack.value.length > 1, () => goToCrumb(stack.value.length - 2));

const folderName = computed(() => activeFolder.name || t("menu.space.syncFiles"));
// 目录栈直接映射为路径导航项：末级为当前层，其余可点击回跳
const crumbItems = computed(() => stack.value.map((crumb, index) => ({
  label: crumb.name,
  index,
  current: index === stack.value.length - 1,
})));
const countText = computed(() => t("files.list.itemCount", { count: entries.value.length }));

/** 台账里存的是虚拟路径（nas:/ 开头），预览与详情需要同步根下的真实路径。 */
function realPathOf(row) {
  return joinLocalPath(activeFolder.localPath, row?.path);
}

function entryDesc(entry) {
  if (entry.isDir) {
    return t("common.resource.folder");
  }

  const size = formatSize(entry.size, "");
  const time = formatShortTime(entry.modifyTime, "");
  return [size, time].filter(Boolean).join(" · ") || t("common.resource.file");
}

function rowAriaLabel(entry) {
  return `${t("common.action.open")} ${entry.name}`;
}

async function loadDir() {
  const folderId = activeFolder.id;
  if (!folderId) {
    entries.value = [];
    return;
  }

  const dirId = stack.value.at(-1)?.dirId ?? activeFolder.dirId ?? "1";
  loading.value = true;
  error.value = "";

  try {
    const rows = (await syncFileList(folderId, dirId)) ?? [];
    entries.value = rows.map((row) => ({
      ...row,
      isDir: Number(row.fileType) === 10,
      realPath: realPathOf(row),
    }));
  } catch (e) {
    error.value = errorText(e);
    entries.value = [];
  } finally {
    loading.value = false;
  }
}

function scrollToTop() {
  // 宿主 chrome 方案后滚动层是 ScPanel 的 .sc-panel__body（旧 .view 已删除），
  // 未用 ScPanel 时退回宿主 .host-body。
  const el = root.value?.$el;
  (el?.querySelector(".sc-panel__body") || el?.closest(".host-body"))?.scrollTo({ top: 0 });
}

function enter(entry) {
  stack.value = [...stack.value, { dirId: entry.id, name: entry.name }];
  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

function goToCrumb(index) {
  if (index >= stack.value.length - 1) {
    return;
  }

  stack.value = stack.value.slice(0, index + 1);
  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

// 底部固定「返回上层」：子目录弹出一级，根目录退回同步目录列表
// （对齐原生 selectLast：目录栈清空后 finish 回到配置页）
function goUp() {
  // 上钻一层；目录栈清空后回到同步目录列表。
  stack.value = stack.value.slice(0, -1);
  if (stack.value.length === 0) {
    if (!goBack()) {
      goTo(PAGE_KEYS.folders);
    }
    return;
  }

  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

// 预览改为压栈打开独立页面（对齐原生启动独立 Activity），列表页由 KeepAlive 保留状态
function openPreview(entry) {
  const kind = mediaKind(entry.name);
  if (!kind) {
    showToast(t("files.remote.unsupported"));
    return;
  }

  // 原生图片/音频播放器会重建同目录同类列表并按当前文件定位索引，这里对齐该行为
  const siblings = ["image", "audio"].includes(kind)
    ? entries.value
      .filter((item) => !item.isDir && mediaKind(item.name) === kind)
      .map((item) => ({ path: item.realPath, name: item.name }))
    : [];
  recordAccess({
    resType: 0,
    resId: "",
    kind: 0,
    name: entry.name,
    path: entry.path,
    realPath: entry.realPath,
  });
  openFilePreview({ kind, path: entry.realPath, name: entry.name, local: true }, siblings);
  // 查看器页顶栏显示文件名，返回/切页时由导航统一清空
  setMobileTitle(entry.name);
  goTo(VIEWER_PAGE_KEYS[kind]);
}

function onRowClick(entry) {
  if (entry.isDir) {
    enter(entry);
    return;
  }

  openPreview(entry);
}

function showDetail(entry) {
  closeOpenSwipe();
  detail.value = entry;
}

function openRule(entry) {
  closeOpenSwipe();
  ruleKind.value = entry.isDir ? "dir-any" : "ext";
  ruleDelete.value = false;
  ruleScan.value = false;
  deleteConfirmOpen.value = false;
  ruleEntry.value = entry;
}

async function commitRule(deleteRule = "") {
  const ok = await addRule(
    activeFolder.id,
    ruleEntry.value,
    ruleKind.value,
    deleteRule,
    ruleScan.value,
  );
  if (ok) {
    ruleEntry.value = null;
    deleteConfirmOpen.value = false;
  }
}

async function confirmRule() {
  if (!ruleEntry.value || !rulePreview.value || ruleBusy.value) return;
  if (!ruleDelete.value) {
    await commitRule();
    return;
  }
  const preview = await previewDelete(activeFolder.id, rulePreview.value);
  if (!preview) return;
  deleteCount.value = Number(preview.matched ?? 0);
  deleteDirs.value = Number(preview.dirs ?? 0);
  if (deleteCount.value === 0) {
    showToast(t("sync.quickRule.deleteNoMatch"), "info");
    await commitRule();
    return;
  }
  deleteConfirmOpen.value = true;
}

function onSwipeAction(entry, key) {
  if (key === "rule") openRule(entry);
  else showDetail(entry);
}

function refresh() {
  loadDir();
}

// KeepAlive 缓存下按 token 区分「切换了另一个目录」与「切回同一目录」。
let appliedToken = -1;
let skipFirstActivate = true;

function applyFolder() {
  if (activeFolder.token === appliedToken) {
    // 同一目录切回：刷新当前层级，不重置目录栈
    refresh();
    return;
  }

  appliedToken = activeFolder.token;
  detail.value = null;
  closeOpenSwipe();

  // 相册数据源没有本地台账，文件列表保持为空而不是报路径错误。
  if (!activeFolder.id || String(activeFolder.localPath ?? "").trim().startsWith("media://")) {
    stack.value = [];
    entries.value = [];
    return;
  }
  stack.value = [{ dirId: activeFolder.dirId || "1", name: activeFolder.name || folderName.value }];
  loadDir();
}

onMounted(() => {
  active.value = true;
  applyFolder();
});

// 首次挂载紧跟的 onActivated 由 onMounted 负责，跳过以免重复请求
onActivated(() => {
  active.value = true;
  if (skipFirstActivate) {
    skipFirstActivate = false;
    return;
  }
  applyFolder();
});

onDeactivated(() => {
  active.value = false;
  closeOpenSwipe();
});

onBeforeUnmount(() => {
  active.value = false;
});
</script>

<template>
  <ScPage ref="root" layout="flush" fill>
    <template #actions>
      <template v-if="active">
        <button type="button" class="appbar-btn" :aria-label="$t('common.action.refresh')" :disabled="loading"
          @click="refresh">
          <ScIcon name="refresh" />
        </button>
      </template>
    </template>

    <ScPanel surface>
      <template #header>
        <div class="path-nav sc-margin">
          <ScBreadcrumb :items="crumbItems" @select="goToCrumb" />
        </div>
      </template>

      <ScList :loading="loading && entries.length === 0" :empty="!loading && entries.length === 0" :divided="false">
        <template #empty>
          <div class="ms-empty">
            <span class="mobile-empty-icon" aria-hidden="true">
              <ScIcon name="folder" />
            </span>
            <p class="mobile-empty-text">{{ $t("files.list.empty") }}</p>
          </div>
        </template>
        <ScSwipeRow v-for="entry in entries" :key="entry.path"
          :actions="entry.isDir ? DIR_SWIPE_ACTIONS : FILE_SWIPE_ACTIONS" :width="entry.isDir ? 88 : 176"
          @action="(key) => onSwipeAction(entry, key)" @click="onRowClick(entry)">
          <ScListItem class="ms-row" :aria-label="rowAriaLabel(entry)" :icon-tone="entry.isDir ? 'folder' : 'default'">
            <template #icon>
              <ScIcon :name="fileIconName(entry)" />
            </template>
            <span class="ms-name" :title="entry.name">{{ entry.name }}</span>
            <span class="ms-desc">{{ entryDesc(entry) }}</span>
          </ScListItem>
        </ScSwipeRow>
      </ScList>

      <!-- 一次性列完即「没有更多数据了」；刷新期间显示加载中。 -->
      <ScLoadMore v-if="entries.length" :loading="loading" :has-more="false" :count="entries.length" />

      <template #footer>
        <!-- 底部左右分布：左侧条目计数，右侧「返回上层」（根目录禁用） -->
        <div class="mobile-footer">
          <span class="ms-summary">{{ countText }}</span>
          <ScButton type="primary" :disabled="stack.length <= 1" @click="goUp">
            <ScIcon name="go-up" />
            <span>{{ $t("common.action.up") }}</span>
          </ScButton>
        </div>
      </template>
    </ScPanel>

    <!-- 左滑「详情」：只读展示文件属性（原生另一项「删除」涉及物理删除，本工程暂不提供） -->
    <ScDialog :open="!!detail" :title="$t('common.action.details')" @close="detail = null">
      <dl class="ms-detail">
        <dt>{{ $t("common.field.name") }}</dt>
        <dd>{{ detail.name }}</dd>
        <dt>{{ $t("common.field.type") }}</dt>
        <dd>{{ detail.isDir ? $t("common.resource.folder") : $t("common.resource.file") }}</dd>
        <dt>{{ $t("files.field.virtualPath") }}</dt>
        <dd>{{ detail.path }}</dd>
        <dt>{{ $t("files.field.localPath") }}</dt>
        <dd>{{ detail.realPath }}</dd>
        <dt>{{ $t("common.field.size") }}</dt>
        <dd>{{ detail.isDir ? "—" : formatSize(detail.size, "0 B") }}</dd>
        <dt>{{ $t("common.field.modified") }}</dt>
        <dd>{{ formatTime(detail.modifyTime) }}</dd>
      </dl>
      <template #actions>
        <ScButton @click="detail = null">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDialog>

    <!-- 左滑「加规则」：选类型并预览将写入的规则，确认后走与桌面相同的写入逻辑 -->
    <ScDialog :open="!!ruleEntry" :title="$t('sync.quickRule.add')" @close="ruleEntry = null; deleteConfirmOpen = false">
      <div class="rule-form">
        <ScSegmented v-model="ruleKind" :items="ruleKinds" :aria-label="$t('sync.quickRule.kind')" />
        <p class="rule-preview">{{ $t("sync.quickRule.preview", { rule: rulePreview }) }}</p>
        <p class="rule-hint">{{ $t("sync.quickRule.hint") }}</p>
        <label class="rule-delete">
          <input v-model="ruleDelete" type="checkbox" />
          <span>{{ $t("sync.quickRule.delete") }}</span>
        </label>
        <p v-if="ruleDelete" class="rule-hint">{{ $t("sync.quickRule.deleteHint") }}</p>
        <label class="rule-delete">
          <input v-model="ruleScan" type="checkbox" />
          <span>{{ $t("sync.quickRule.scanNow") }}</span>
        </label>
        <p v-if="ruleScan" class="rule-hint">{{ $t("sync.quickRule.scanHint") }}</p>
        <p v-if="ruleScanning" class="rule-hint rule-loading">
          <span class="rule-spinner" aria-hidden="true" />
          {{ $t("sync.quickRule.scanning") }}
        </p>
      </div>
      <template #actions>
        <ScButton @click="ruleEntry = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" :disabled="!rulePreview" :loading="ruleBusy" @click="confirmRule">
          {{ $t("sync.quickRule.confirm") }}
        </ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="deleteConfirmOpen" :title="$t('sync.quickRule.deleteConfirmTitle')"
      @close="deleteConfirmOpen = false">
      <div class="rule-form">
        <p class="rule-hint">
          {{ $t("sync.quickRule.deleteConfirmContent", {
            rule: rulePreview, count: deleteCount, dirs: deleteDirs,
          }) }}
        </p>
        <p v-if="deleteCount >= 100" class="rule-hint rule-danger">
          {{ $t("sync.quickRule.deleteConfirmWarning") }}
        </p>
      </div>
      <template #actions>
        <ScButton @click="deleteConfirmOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" :loading="ruleBusy" @click="commitRule(rulePreview)">
          {{ $t("sync.quickRule.deleteConfirm") }}
        </ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 底部栏：左侧计数 / 右侧返回上层，左右分布 */
.ms-summary {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.ms-name {
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ms-desc {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ms-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--sc-space-2);
}

/* 详情弹窗 */
.ms-detail {
  display: grid;
  grid-template-columns: 84px minmax(0, 1fr);
  gap: 8px 12px;
  margin: 4px 0 0;
  font-size: 13px;
}

.ms-detail dt {
  color: var(--sc-on-surface-hint);
}

.ms-detail dd {
  margin: 0;
  color: var(--sc-on-surface);
  word-break: break-all;
}

/* 加规则弹窗：类型选择 + 规则预览 */
.rule-form {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
}

.rule-preview {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  word-break: break-all;
}

.rule-hint {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

.rule-danger {
  color: var(--sc-error);
  font-weight: 600;
}

.rule-delete {
  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  cursor: pointer;
}

.rule-loading {
  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-2);
}

.rule-spinner {
  width: 14px;
  height: 14px;
  border: 2px solid var(--sc-outline);
  border-top-color: var(--sc-primary);
  border-radius: 50%;
  animation: rule-spin 0.8s linear infinite;
}

@keyframes rule-spin {
  to { transform: rotate(360deg); }
}
</style>
