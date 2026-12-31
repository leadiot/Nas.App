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
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import ScPage from "@/components/ScPage.vue";
import QuickRuleDialog from "@/views/common/QuickRuleDialog.vue";
import { syncFileList } from "@/api";
import { useFilePreview } from "@/composables/useFilePreview";
import { showToast, usePageToast } from "@/composables/useToast";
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
usePageToast({ error });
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
    entries.value.filter((item) => !item.isDir && mediaKind(item.kind, item.name) === kind),
  onOpened: async (row) => {
    await recordAccess({
      resType: 0,
      resId: "",
      kind: Number(row.kind ?? 0),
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
  { key: "actions", label: "common.field.actions", width: 120, class: "col-actions" },
];

// 行尾「加规则」按钮只负责打开共用弹窗，规则写入与删除确认由 QuickRuleDialog 处理。
const quickRuleOpen = ref(false);
const quickRuleEntry = ref(null);

function openRule(row) {
  quickRuleEntry.value = row;
  quickRuleOpen.value = true;
}

async function load() {
  const folderId = activeFolder.id;
  if (!folderId) {
    entries.value = [];
    return;
  }

  const dirId = stack.value[stack.value.length - 1]?.dirId ?? activeFolder.dirId ?? "1";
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
    <template #actions>
      <ScInputGroup>
        <input v-model="keyword" class="input" type="search" :placeholder="$t('files.table.searchPlaceholder')"
          :disabled="!activeFolder.id" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
        <ScButton :disabled="loading || !activeFolder.id" @click="applySearch">
          {{ $t("common.action.search") }}
        </ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading || !stack.length" @click="refresh">
        <ScIcon name="refresh" />
      </ScButton>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton @click="goUp">
          <ScIcon name="arrow_upward" />
          {{ $t("common.action.up") }}
        </ScButton>
      </div>
    </div>

    <div class="path-nav">
      <ScBreadcrumb :items="crumbItems" :max-items="0" @select="goToCrumb" />
    </div>

    <ScTable class="table-body" row-key="path" :columns="columns" :rows="entries" :selectable="false" :loading="loading"
      :clickable="true" :empty-text="appliedKeyword ? $t('files.table.emptyFiltered') : $t('files.list.empty')"
      @row-dblclick="openEntry">
      <template #cell-name="{ row }">
        <span class="file-mark" :class="row.isDir ? 'dir' : 'doc'">
          <ScIcon :name="fileIconName(row)" />
        </span>
        <span class="file-name" :title="row.name">{{ row.name }}</span>
      </template>
      <template #cell-type="{ row }">{{ row.isDir ? $t("common.resource.folder") : $t("common.resource.file")
        }}</template>
      <template #cell-size="{ row }">{{ row.isDir ? "—" : formatSize(row.size) }}</template>
      <template #cell-modified="{ row }">{{ formatTime(row.modifyTime) }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton v-if="!row.isDir" icon :title="$t('common.action.details')"
            :aria-label="$t('common.action.details')" @click.stop="detail = row">
            <ScIcon name="info" />
          </ScButton>
          <ScButton icon :title="$t('common.action.open')" :aria-label="$t('common.action.open')"
            @click.stop="openEntry(row)">
            <ScIcon name="folder_open" />
          </ScButton>
          <ScButton icon :title="$t('sync.quickRule.add')" :aria-label="$t('sync.quickRule.add')"
            @click.stop="openRule(row)">
            <ScIcon name="rule" />
          </ScButton>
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

    <QuickRuleDialog v-model:open="quickRuleOpen" :folder-id="activeFolder.id" :entry="quickRuleEntry" />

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
</style>
