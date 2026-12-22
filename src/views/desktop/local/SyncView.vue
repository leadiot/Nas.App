<!-- 桌面版同步文件：接收目录管理传入的目录，按本地资源台账浏览已同步的文件，预览走桌面公共预览弹层。 -->
<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScTable from "@/components/ScTable.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import ScPage from "@/components/ScPage.vue";
import { syncFileList } from "@/api";
import { useFilePreview } from "@/composables/useFilePreview";
import { buildRuleFromEntry } from "@/composables/syncRuleText";
import { useQuickRule } from "@/composables/useQuickRule";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText, formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";
import { activeFolder } from "@/views/common/folderFiles";
import { joinLocalPath, recordAccess } from "@/views/common/openFile";

// 目录栈：根层不带 dirId，由后端解析成根记录编号；进入子目录时按记录 id 下钻。
const stack = ref([]);
const entries = ref([]);
const loading = ref(false);
const error = ref("");
const detail = ref(null);
// 搜索框输入值与实际提交的关键词分开，避免边输入边触发后端查询
const keyword = ref("");
const appliedKeyword = ref("");

const folderName = computed(() => activeFolder.name || t("menu.space.syncFiles"));

/** 台账里存的是虚拟路径（nas:/ 开头），预览与详情需要同步根下的真实路径。 */
function realPathOf(row) {
  return joinLocalPath(activeFolder.localPath, row?.path);
}

// 预览复用桌面公共弹层：兄弟列表取当前目录同类文件，打开后写入访问历史
const {
  viewer,
  viewerImages,
  viewerAudios,
  viewerSrc,
  textContent,
  textName,
  textLoading,
  openMedia,
  closeViewer,
} = useFilePreview({
  getSiblings: (row, kind) =>
    entries.value.filter((item) => !item.isDir && mediaKind(item.name) === kind),
  onOpened: async (row) => {
    await recordAccess({
      resType: 0,
      resId: "",
      kind: 0,
      name: row.name,
      path: row.path,
      realPath: row.realPath,
    });
  },
  onError: (message) => {
    error.value = message;
  },
});

const columns = [
  { key: "name", label: "common.field.name", width: 0 },
  { key: "type", label: "common.field.type", width: 100, class: "col-type" },
  { key: "size", label: "common.field.size", width: 110, class: "col-size" },
  { key: "modified", label: "common.field.modified", width: 170, class: "col-time" },
  { key: "actions", label: "common.field.actions", width: 150, class: "col-actions" },
];

// 行尾「加规则」对话框：ScSegmented 切换类型、预览规则，可勾选同时移除远端文件。
const FILE_RULE_KINDS = [
  { key: "ext", labelKey: "sync.quickRule.ext" },
  { key: "name", labelKey: "sync.quickRule.name" },
  { key: "path", labelKey: "sync.quickRule.path" },
];
const DIR_RULE_KINDS = [
  { key: "dir-any", labelKey: "sync.quickRule.dirAny" },
  { key: "dir-path", labelKey: "sync.quickRule.dirPath" },
];
const { busy: ruleBusy, scanning: ruleScanning, previewDelete, addRule } = useQuickRule();

const ruleEntry = ref(null);
const ruleKind = ref("ext");
const ruleDelete = ref(false);
const ruleScan = ref(false);
const deleteConfirmOpen = ref(false);
const deleteCount = ref(0);
const deleteDirs = ref(0);

const ruleKinds = computed(() => (ruleEntry.value?.isDir ? DIR_RULE_KINDS : FILE_RULE_KINDS));
const rulePreview = computed(() =>
  ruleEntry.value ? buildRuleFromEntry(ruleEntry.value, ruleKind.value) : "",
);

function openRule(row) {
  ruleKind.value = row.isDir ? "dir-any" : "ext";
  ruleDelete.value = false;
  ruleScan.value = false;
  deleteConfirmOpen.value = false;
  ruleEntry.value = row;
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

async function load() {
  const folderId = activeFolder.id;
  if (!folderId) {
    entries.value = [];
    return;
  }

  const dirId = stack.value.at(-1)?.dirId ?? activeFolder.dirId ?? "1";
  loading.value = true;
  error.value = "";

  try {
    const rows = (await syncFileList(folderId, dirId, appliedKeyword.value)) ?? [];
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

function applySearch() {
  appliedKeyword.value = keyword.value.trim();
  load();
}

function clearSearch() {
  if (!keyword.value && !appliedKeyword.value) {
    return;
  }
  keyword.value = "";
  appliedKeyword.value = "";
  load();
}

function resetSearch() {
  keyword.value = "";
  appliedKeyword.value = "";
}

function enter(entry) {
  // 后端只检索当前目录，进入子目录时清除上一层的关键字，避免结果含义不清
  resetSearch();
  stack.value = [...stack.value, { dirId: entry.id, name: entry.name }];
  load();
}

// 桌面宽屏保留完整层级、不折叠（任意一级均可点击回跳）
const crumbItems = computed(() => stack.value.map((crumb, index) => ({
  label: crumb.name,
  index,
  current: index === stack.value.length - 1,
})));

function goToCrumb(index) {
  if (index >= stack.value.length - 1) return;
  resetSearch();
  stack.value = stack.value.slice(0, index + 1);
  load();
}

function goUp() {
  // 上钻一层；目录栈清空后回到同步目录列表。
  resetSearch();
  stack.value = stack.value.slice(0, -1);
  if (stack.value.length === 0) {
    goTo(PAGE_KEYS.folders);
    return;
  }
  load();
}

function refresh() {
  load();
}

async function openPreview(entry) {
  // 可预览格式由弹层打开；不支持的类型提示无法预览（本地文件没有系统应用打开入口）
  const opened = await openMedia(entry);
  if (!opened) {
    showToast(t("files.remote.unsupported"), "error");
  }
}

function openEntry(entry) {
  if (entry.isDir) enter(entry);
  else openPreview(entry);
}

let appliedToken = -1;
let skipFirstActivate = true;

function applyFolder() {
  if (activeFolder.token === appliedToken) {
    refresh();
    return;
  }
  appliedToken = activeFolder.token;
  detail.value = null;
  resetSearch();
  // 相册备份走 MediaStore，没有本地台账可查。
  if (!activeFolder.id || String(activeFolder.localPath ?? "").startsWith("media://")) {
    stack.value = [];
    entries.value = [];
    return;
  }
  stack.value = [{ dirId: activeFolder.dirId || "1", name: activeFolder.name || folderName.value }];
  load();
}

onMounted(applyFolder);
onActivated(() => {
  if (skipFirstActivate) {
    skipFirstActivate = false;
    return;
  }
  applyFolder();
});
</script>

<template>
  <ScPage fill :title="folderName" :description="$t('sync.files.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton @click="goUp">{{ $t("common.action.up") }}</ScButton>
        <ScButton :disabled="loading || !stack.length" @click="refresh">{{ $t("common.action.refresh") }}</ScButton>
      </div>
      <div class="toolbar-group">
        <ScInputGroup>
          <input v-model="keyword" class="input" type="search" :placeholder="$t('files.table.searchPlaceholder')"
            :disabled="!activeFolder.id" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <ScButton :disabled="loading || !activeFolder.id" @click="applySearch">
            {{ $t("common.action.search") }}
          </ScButton>
        </ScInputGroup>
      </div>
    </div>

    <div class="path-nav">
      <ScBreadcrumb :items="crumbItems" :max-items="0" @select="goToCrumb" />
    </div>

    <div v-if="error" class="notice">{{ error }}</div>

    <ScTable class="table-body" row-key="path" :columns="columns" :rows="entries" :selectable="false" :loading="loading"
      :clickable="true" :empty-text="appliedKeyword ? $t('files.table.emptyFiltered') : $t('files.list.empty')"
      @row-dblclick="openEntry">
      <template #cell-name="{ row }">
        <span class="file-mark" :class="row.isDir ? 'dir' : 'doc'">
          <ScIcon :name="fileIconName(row)" />
        </span>
        <span class="file-name" :title="row.name">{{ row.name }}</span>
      </template>
      <template #cell-type="{ row }">{{ row.isDir ? $t("common.resource.folder") : $t("common.resource.file") }}</template>
      <template #cell-size="{ row }">{{ row.isDir ? "—" : formatSize(row.size) }}</template>
      <template #cell-modified="{ row }">{{ formatTime(row.modifyTime) }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton v-if="!row.isDir" @click.stop="detail = row">{{ $t("common.action.details") }}</ScButton>
          <ScButton @click.stop="openEntry(row)">{{ $t("common.action.open") }}</ScButton>
          <ScButton @click.stop="openRule(row)">{{ $t("sync.quickRule.add") }}</ScButton>
        </div>
      </template>
    </ScTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("files.list.itemCount", { count: entries.length }) }}</span>
      </div>
    </div>

    <ScDialog :open="!!detail" :title="$t('common.action.details')" @close="detail = null">
      <dl class="detail-list">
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
        <ScButton @click="detail = null">{{ $t("common.action.close") }}</ScButton>
      </template>
    </ScDialog>

    <!-- 加规则：切换类型并预览，可勾选同时移除远端文件 -->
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

    <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios"
      :viewer-src="viewerSrc" :text-content="textContent" :text-name="textName" :text-loading="textLoading"
      @close="closeViewer" @delete="load" />
  </ScPage>
</template>

<style scoped>
.current-path {
  min-width: 0;
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.detail-list {
  display: grid;
  grid-template-columns: 90px minmax(0, 1fr);
  gap: 10px 14px;
  margin: 0;
  font-size: 13px;
}

.detail-list dt {
  color: var(--muted);
}

.detail-list dd {
  margin: 0;
  word-break: break-all;
}

/* 加规则弹窗：类型切换 + 预览 + 删除勾选 */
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
