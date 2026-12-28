/**
 * 我的分享（桌面 / 移动共用）：查看访问次数、下载次数、到期时间与状态，支持复制链接与撤销。
 */
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScInput from "@/components/ScInput.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import ScTable from "@/components/ScTable.vue";
import ScTag from "@/components/ScTag.vue";
import { closeOpenSwipe } from "@/composables/useSwipe";
import {
  copyShareLink,
  fetchShares,
  formatExpiry,
  formatShareTime,
  formatVisits,
  openShareLink,
  revokeShares,
  stateLabelKey,
} from "@/composables/useFileShare";
import { usePageToast, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { isMobile } from "@/platform";
import { errorText } from "@/utils/format";

const mobile = isMobile();

const COLUMNS = [
  { key: "fileName", label: "share.table.fileName" },
  { key: "note", label: "share.table.note" },
  { key: "visits", label: "share.table.visits" },
  { key: "downloads", label: "share.table.downloads" },
  { key: "expire", label: "share.table.expire" },
  { key: "status", label: "share.table.status" },
  { key: "created", label: "share.table.created" },
  { key: "actions", label: "common.field.actions", width: 90, class: "col-actions" },
];

const SWIPE_ACTIONS = [
  { key: "copy", label: t("share.action.copy") },
  { key: "open", label: t("share.action.open") },
  { key: "revoke", label: t("share.action.revoke"), variant: "danger" },
];

const PAGE_SIZE = 50;
const items = ref([]);
const selectedIds = ref([]);
const keyword = ref("");
const key = ref("");
const page = ref(1);
const totalItems = ref(0);
const loading = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const revokeOpen = ref(false);
const revokeIds = ref([]);

usePageToast({ error, notice });

const canPrev = computed(() => page.value > 1);
const canNext = computed(() => items.value.length < totalItems.value);
const totalPages = computed(() => Math.ceil(totalItems.value / PAGE_SIZE));
const canNextPage = computed(() => page.value < totalPages.value);
const visibleItems = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return items.value;
  return items.value.filter((row) =>
    [row.fileName, row.note, row.url].some((value) => String(value || "").toLowerCase().includes(search)),
  );
});

function applySearch() {
  key.value = keyword.value.trim().toLowerCase();
}

function clearSearch() {
  keyword.value = "";
  applySearch();
}

async function load(targetPage = 1, append = false) {
  if (loading.value) return;
  loading.value = true;
  error.value = "";
  try {
    const data = await fetchShares(targetPage, PAGE_SIZE);
    const rows = data?.items || [];
    items.value = append ? [...items.value, ...rows] : rows;
    totalItems.value = Number(data?.totalItems || 0);
    page.value = targetPage;
    if (!append) {
      selectedIds.value = [];
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

function changePage(delta) {
  const next = page.value + delta;
  if (next < 1 || next > (totalPages.value || 1)) return;
  load(next, false);
}

function loadMore() {
  if (canNext.value) load(page.value + 1, true);
}

async function copyRow(row) {
  await copyShareLink(row?.url);
  toastSuccess(t("share.hint.copySuccess"));
}

function openRow(row) {
  openShareLink(row?.url);
}

function askRevoke(ids) {
  closeOpenSwipe();
  revokeIds.value = ids;
  revokeOpen.value = true;
}

async function confirmRevoke() {
  if (busy.value || revokeIds.value.length === 0) return;
  busy.value = true;
  error.value = "";
  try {
    await revokeShares(revokeIds.value);
    notice.value = t("share.hint.revoked");
    revokeOpen.value = false;
    revokeIds.value = [];
    await load(1, false);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function onSwipeAction(row, key) {
  if (key === "copy") {
    copyRow(row);
  } else if (key === "open") {
    openRow(row);
  } else if (key === "revoke") {
    askRevoke([row.id]);
  }
}

function stateTone(state) {
  if (state === 1) return "success";
  if (state === 2 || state === 3) return "warning";
  return "danger";
}

onMounted(() => load(1, false));
onActivated(() => load(1, false));
</script>

<template>
  <ScPage fill :title="$t('share.myShares')" :description="$t('share.description')">
    <!-- 桌面：搜索 + 图标刷新入页头；移动端：刷新走宿主顶栏图标按钮 -->
    <template #actions>
      <ScInputGroup v-if="!mobile">
        <input v-model="keyword" class="input" type="search" :placeholder="$t('common.placeholder.search')"
          @keyup.enter="applySearch" @keyup.esc="clearSearch" />
        <ScButton @click="applySearch">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
      <ScButton :variant="mobile ? 'on-primary' : ''" icon :disabled="loading"
        :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" @click="load(1, false)">
        <ScIcon name="refresh" />
      </ScButton>
    </template>

    <div v-if="!mobile" class="toolbar">
      <div class="toolbar-group">
        <ScButton type="danger" :disabled="selectedIds.length === 0" @click="askRevoke(selectedIds)">
          {{ $t("share.action.revoke") }}
        </ScButton>
      </div>
    </div>

    <div v-if="!mobile" class="shares-desktop">
      <ScTable v-model="selectedIds" class="table-body" :columns="COLUMNS" :rows="visibleItems" :loading="loading"
        :empty-text="$t('share.hint.empty')">
        <template #cell-fileName="{ row }">
          <span class="share-name" :title="row.fileName">{{ row.fileName }}</span>
        </template>
        <template #cell-note="{ row }">
          <span class="share-note" :title="row.note">{{ row.note || "—" }}</span>
        </template>
        <template #cell-visits="{ row }">{{ formatVisits(row) }}</template>
        <template #cell-downloads="{ row }">{{ row.downloadCount || 0 }}</template>
        <template #cell-expire="{ row }">{{ formatExpiry(row.expireTime) }}</template>
        <template #cell-status="{ row }">
          <ScTag :type="stateTone(row.state)">{{ $t(stateLabelKey(row.state)) }}</ScTag>
        </template>
        <template #cell-created="{ row }">{{ formatShareTime(row.createTime) }}</template>
        <template #cell-actions="{ row }">
          <div class="row-actions">
            <ScButton icon :title="$t('share.action.copy')" :aria-label="$t('share.action.copy')"
              @click.stop="copyRow(row)">
              <ScIcon name="content_copy" />
            </ScButton>
            <ScButton icon :title="$t('share.action.open')" :aria-label="$t('share.action.open')"
              @click.stop="openRow(row)">
              <ScIcon name="open_in_new" />
            </ScButton>
          </div>
        </template>
      </ScTable>

      <div class="toolbar table-footer">
        <div class="toolbar-group">
          <span class="toolbar-text">{{ t("files.table.summary", { total: totalItems, selected: selectedIds.length }) }}</span>
          <div class="pager">
            <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
              {{ t("files.list.prevPage") }}
            </ScButton>
            <span class="pager-text">{{ t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
            <ScButton :disabled="!canNextPage || loading" @click="changePage(1)">
              {{ t("files.list.nextPage") }}
            </ScButton>
          </div>
        </div>
      </div>
    </div>

    <ScList v-else class="shares-mobile-list" :loading="loading && items.length === 0"
      :empty="!loading && items.length === 0" :divided="false">
      <template #empty>
        <p>{{ $t("share.hint.empty") }}</p>
      </template>
      <ScSwipeRow v-for="row in items" :key="row.id" :actions="SWIPE_ACTIONS" @action="onSwipeAction(row, $event)">
        <ScListItem :title="row.fileName">
          <template #trailing>
            <ScTag :type="stateTone(row.state)">{{ $t(stateLabelKey(row.state)) }}</ScTag>
          </template>
          <p v-if="row.note" class="share-meta share-note">{{ row.note }}</p>
          <p class="share-meta">{{ formatVisits(row) }} · {{ $t("share.table.downloads") }} {{ row.downloadCount || 0 }}</p>
          <p class="share-meta">{{ $t("share.table.expire") }}：{{ formatExpiry(row.expireTime) }}</p>
        </ScListItem>
      </ScSwipeRow>
    </ScList>

    <ScLoadMore v-if="mobile" :loading="loading" :has-more="canNext" :count="items.length" @load="loadMore" />

    <ScDialog :open="revokeOpen" :title="$t('share.action.revoke')" @close="revokeOpen = false">
      <p class="dialog-text">{{ $t("share.confirm.revoke", { count: revokeIds.length }) }}</p>
      <template #actions>
        <ScButton :disabled="busy" @click="revokeOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" :loading="busy" :aria-busy="busy" @click="confirmRevoke">
          {{ $t("share.action.revoke") }}
        </ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 移动端仅数据列表贴边，抵消 ScPage normal 的上、左右页边衬；空态与加载更多仍保留页边衬 */
.shares-mobile-list {
  margin-top: calc(-1 * var(--sc-space-3));
  margin-inline: calc(-1 * var(--sc-space-4));
}

.shares-desktop {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
}

.share-name {
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  vertical-align: middle;
}

.share-note {
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  vertical-align: middle;
}

.share-meta {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--sc-on-surface-variant);
}
</style>
