<!-- 桌面端歌单曲目：与移动端共用本地歌单，播放走远端直链或本地路径。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScTable from "@/components/ScTable.vue";
import ScPage from "@/components/ScPage.vue";
import { docList, musicAdd, musicItems, musicRemove, remoteDownloadUrl } from "@/api";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { appDetail } from "@/views/common/appDetail";
import { asArray } from "@/utils/array";
import { errorText } from "@/utils/format";

const PAGE_SIZE = 10;
const columns = [
  { key: "name", label: "common.field.name", width: 300 },
  { key: "source", label: "app.music.source", width: 110 },
  { key: "actions", label: "common.field.actions", width: 90, class: "col-actions" },
];

const audio = useAudioPlayer();
const rows = ref([]);
const selected = ref([]);
const keyword = ref("");
const key = ref("");
const page = ref(1);
const loading = ref(false);
const error = ref("");
const notice = ref("");
const pickerOpen = ref(false);
const candidates = ref([]);
const pickerLoading = ref(false);
/** 候选歌曲分页：远端音频库可能上千首，按关键词 + 翻页挑选。 */
const PICKER_PAGE_SIZE = 20;
const pickerKey = ref("");
const pickerQuery = ref("");
const pickerPage = ref(1);
const pickerTotal = ref(0);
const pickerPages = computed(() => Math.max(1, Math.ceil(pickerTotal.value / PICKER_PAGE_SIZE)));
const deleteOpen = ref(false);
const active = ref(false);
usePageToast({ error, notice });

const isLocal = (row) => Number(row.local) === 2;
const filteredRows = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return rows.value;
  return rows.value.filter((row) => String(row.name || "").toLowerCase().includes(search));
});
const totalPages = computed(() => Math.ceil(filteredRows.value.length / PAGE_SIZE));
const pagedRows = computed(() =>
  filteredRows.value.slice((page.value - 1) * PAGE_SIZE, page.value * PAGE_SIZE),
);
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
const selectedRows = computed(() => rows.value.filter((row) => selected.value.includes(row.id)));
const existingResIds = computed(() => new Set(rows.value.map((row) => String(row.resId || ""))));

watch(totalPages, (pages) => {
  if (page.value > pages) page.value = pages || 1;
});

function applySearch() {
  key.value = keyword.value.trim();
  page.value = 1;
}

function clearSearch() {
  keyword.value = "";
  applySearch();
}

function changePage(delta) {
  page.value = Math.min(Math.max(1, page.value + delta), totalPages.value || 1);
}

async function load() {
  if (!appDetail.headerId) {
    rows.value = [];
    return;
  }
  loading.value = true;
  try {
    rows.value = (await musicItems(String(appDetail.headerId))) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  } finally {
    loading.value = false;
  }
}

/** 播放第 index 首：远端取 Df 直链，本地文件用已保存的路径。 */
async function play(index) {
  try {
    const tracks = await Promise.all(
      filteredRows.value.map(async (row) => {
        const local = isLocal(row);
        const resId = String(row.resId || "");
        return {
          name: row.name || "",
          resId: local ? "" : resId,
          local,
          path: local ? row.url || "" : await remoteDownloadUrl(resId),
        };
      }),
    );
    audio.loadQueue(tracks, index);
    audio.openOverlay();
  } catch (e) {
    error.value = errorText(e);
  }
}

/** 双击行时按所属页内序号播放，避免过滤后索引错位。 */
function playRow(row) {
  play(filteredRows.value.findIndex((item) => item.id === row.id));
}

async function openPicker() {
  pickerOpen.value = true;
  pickerKey.value = "";
  pickerQuery.value = "";
  pickerPage.value = 1;
  await loadCandidates();
}

/** 拉取一页候选歌曲；关键词走后端搜索，避免把整个音频库扛到前端。 */
async function loadCandidates() {
  pickerLoading.value = true;
  try {
    const result = await docList(FILE_KIND.AUDIO, "0", pickerPage.value, PICKER_PAGE_SIZE, pickerQuery.value);
    candidates.value = asArray(result);
    pickerTotal.value = Number(result?.totalItems ?? candidates.value.length);
  } catch (e) {
    error.value = errorText(e);
    candidates.value = [];
    pickerTotal.value = 0;
  } finally {
    pickerLoading.value = false;
  }
}

function applyPickerSearch() {
  pickerQuery.value = pickerKey.value.trim();
  pickerPage.value = 1;
  loadCandidates();
}

function changePickerPage(delta) {
  pickerPage.value = Math.min(Math.max(1, pickerPage.value + delta), pickerPages.value);
  loadCandidates();
}

async function addSong(row) {
  try {
    await musicAdd({
      headerId: String(appDetail.headerId),
      resId: String(row.id),
      name: row.name || "",
      local: 1,
      url: "",
    });
    notice.value = t("common.state.saved");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function removeSelected() {
  if (!selected.value.length) return;
  try {
    await musicRemove(selected.value.map(String));
    deleteOpen.value = false;
    selected.value = [];
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

let lastToken = appDetail.token;
watch(
  () => appDetail.token,
  (token) => {
    if (!active.value || appDetail.kind !== "music" || token === lastToken) {
      return;
    }
    lastToken = token;
    selected.value = [];
    load();
  },
);

onMounted(() => {
  active.value = true;
  lastToken = appDetail.token;
  load();
});
onActivated(() => {
  active.value = true;
  lastToken = appDetail.token;
  load();
});
onDeactivated(() => {
  active.value = false;
  selected.value = [];
});
</script>

<template>
  <ScPage fill :title="appDetail.name || $t('app.music.songs')" :description="$t('app.music.detailDescription')">
    <template #actions>
      <ScInputGroup>
        <input v-model="keyword" class="input" type="search" :placeholder="$t('common.placeholder.search')"
          @keyup.enter="applySearch" @keyup.esc="clearSearch" />
        <ScButton @click="applySearch">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
      <!-- 添加歌曲入口暂时隐藏：挑选交互方案未定，恢复时取消注释即可（openPicker / 候选弹层均已就绪） -->
      <!-- <ScButton @click="openPicker">{{ $t("app.music.addSong") }}</ScButton> -->
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton type="danger" :disabled="!selected.length" @click="deleteOpen = true">
          {{ $t("app.music.remove") }}
        </ScButton>
      </div>
    </div>
    <ScTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading"
      :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.music.songEmpty')" @row-dblclick="playRow">
      <template #cell-name="{ row }">
        <span class="music-name">{{ row.name || "—" }}</span>
      </template>
      <template #cell-source="{ row }">
        {{ isLocal(row) ? $t("app.music.localFile") : $t("app.music.remoteFile") }}
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton icon :title="$t('common.action.play')" :aria-label="$t('common.action.play')"
            @click.stop="playRow(row)">
            <ScIcon name="play_arrow" />
          </ScButton>
          <ScButton icon type="danger" :title="$t('app.music.remove')" :aria-label="$t('app.music.remove')"
            @click.stop="selected = [row.id]; deleteOpen = true">
            <ScIcon name="delete" />
          </ScButton>
        </div>
      </template>
    </ScTable>
    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{ $t("files.table.summary", { total: filteredRows.length, selected: selected.length }) }}
        </span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ $t("files.list.prevPage") }}
          </ScButton>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.list.nextPage") }}
          </ScButton>
        </div>
      </div>
    </div>

    <ScDialog v-model:open="pickerOpen" :title="$t('app.music.addSong')" width="720px">
      <div class="toolbar picker-toolbar">
        <span class="toolbar-text">
          {{ $t("files.table.summary", { total: pickerTotal, selected: 0 }) }}
        </span>
        <div class="toolbar-group">
          <ScInputGroup>
            <input v-model="pickerKey" class="input" type="search" :placeholder="$t('common.placeholder.search')"
              @keyup.enter="applyPickerSearch" @keyup.esc="pickerKey = ''; applyPickerSearch()" />
            <ScButton @click="applyPickerSearch">{{ $t("common.action.search") }}</ScButton>
          </ScInputGroup>
        </div>
      </div>
      <ScTable :columns="[
        { key: 'name', label: 'common.field.name', width: 360 },
        { key: 'path', label: 'common.field.path', width: 260 },
        { key: 'actions', label: 'common.field.actions', width: 60, class: 'col-actions' },
      ]" :rows="candidates" :loading="pickerLoading" :empty-text="$t('app.music.noAudio')">
        <template #cell-name="{ row }">{{ row.name || "—" }}</template>
        <template #cell-path="{ row }">{{ row.path || "—" }}</template>
        <template #cell-actions="{ row }">
          <div class="row-actions">
            <ScButton icon :title="existingResIds.has(String(row.id)) ? $t('app.music.added') : $t('common.action.add')"
              :aria-label="existingResIds.has(String(row.id)) ? $t('app.music.added') : $t('common.action.add')"
              :disabled="existingResIds.has(String(row.id))" @click.stop="addSong(row)">
              <ScIcon name="add" />
            </ScButton>
          </div>
        </template>
      </ScTable>
      <div class="toolbar table-footer">
        <div class="toolbar-group">
          <div class="pager">
            <ScButton :disabled="pickerPage <= 1 || pickerLoading" @click="changePickerPage(-1)">
              {{ $t("files.list.prevPage") }}
            </ScButton>
            <span class="pager-text">
              {{ $t("files.table.pageInfo", { page: pickerPage, pages: pickerPages }) }}
            </span>
            <ScButton :disabled="pickerPage >= pickerPages || pickerLoading" @click="changePickerPage(1)">
              {{ $t("files.list.nextPage") }}
            </ScButton>
          </div>
        </div>
      </div>
      <template #actions>
        <ScButton @click="pickerOpen = false">{{ $t("common.action.close") }}</ScButton>
      </template>
    </ScDialog>
    <ScDialog v-model:open="deleteOpen" :title="$t('app.music.remove')">
      <p class="dialog-text">
        {{ $t("app.music.removeConfirm", { count: selectedRows.length }) }}
      </p>
      <template #actions>
        <ScButton @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="removeSelected">{{ $t("app.music.remove") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.music-name {
  color: var(--sc-on-surface);
}

.row-actions {
  display: flex;
  gap: 6px;
}

.row-actions :deep(.sc-button) {
  height: 26px;
  padding: 0 8px;
  font-size: 12px;
}
</style>
