<!-- 歌单曲目：本地歌单的曲目增删，播放走远端直链或本地路径。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { computed, onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { docList, musicAdd, musicItems, musicRemove, remoteDownloadUrl } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { resolveMediaEntries } from "@/views/common/mediaEntries";
import { appDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import { asArray } from "../shared";
import "../app.css";

const SWIPE_ACTIONS = [{ key: "delete", label: t("app.music.remove") }];

const rows = ref([]);
const loading = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const candidates = ref([]);
usePageToast({ error, notice });

const isLocal = (row) => Number(row.local) === 2;

/** 候选歌曲分页：远端音频库可能上千首，按关键词 + 滚动加载，避免一次拉满。 */
const PICKER_PAGE_SIZE = 20;
const pickerKey = ref("");
const pickerPage = ref(1);
const pickerTotal = ref(0);
const pickerLoading = ref(false);
const pickerHasMore = computed(() => candidates.value.length < pickerTotal.value);
/** 已在当前歌单内的远端曲目，候选行置灰并提示，防止重复添加。 */
const addedIds = computed(
  () => new Set(rows.value.filter((row) => resIdOf(row)).map((row) => resIdOf(row))),
);

function resIdOf(row) {
  return isLocal(row) ? "" : String(row.resId || "");
}

async function load() {
  if (!appDetail.headerId || loading.value) {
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

async function loadCandidates(reset) {
  if (pickerLoading.value) {
    return;
  }
  if (reset) {
    pickerPage.value = 1;
    candidates.value = [];
    pickerTotal.value = 0;
  } else if (!pickerHasMore.value) {
    return;
  }

  pickerLoading.value = true;
  try {
    const result = await docList(
      FILE_KIND.AUDIO,
      "0",
      pickerPage.value,
      PICKER_PAGE_SIZE,
      pickerKey.value.trim(),
    );
    const items = asArray(result);
    candidates.value = reset ? items : candidates.value.concat(items);
    pickerTotal.value = Number(result?.totalItems ?? items.length);
    pickerPage.value += 1;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    pickerLoading.value = false;
  }
}

async function openPicker() {
  dialog.value = "picker";
  pickerKey.value = "";
  await loadCandidates(true);
}

async function addSong(row) {
  const resId = String(row.id || "");
  if (addedIds.value.has(resId)) {
    notice.value = t("app.music.added");
    return;
  }
  try {
    await musicAdd({
      headerId: String(appDetail.headerId),
      resId,
      name: row.name || "",
      local: 1,
      url: "",
    });
    notice.value = t("common.state.saved");
    // 弹层保持打开，便于连续挑选；候选列表按 addedIds 自动置灰
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  dialog.value = row;
}

async function confirmDelete() {
  const row = dialog.value;
  try {
    await musicRemove([row.id]);
    dialog.value = null;
    notice.value = t("app.music.removed");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

/** 播放第 index 首：远端取 Df 直链，本地文件用已保存的路径。 */
async function play(index) {
  try {
    const list = rows.value.map((row) => ({
      id: isLocal(row) ? row.url : String(row.resId || ""),
      name: row.name || "",
      resId: isLocal(row) ? "" : String(row.resId || ""),
      local: isLocal(row),
      url: row.url || "",
    }));
    const urlOf = (id) => {
      const item = list.find((entry) => entry.id === id);
      return item?.local ? item.url : remoteDownloadUrl(String(id));
    };
    const resolved = await resolveMediaEntries(list, urlOf, index);
    const current = resolved.entries[resolved.index];
    setMobileTitle(current.name);
    openFilePreview({ kind: "audio", ...current }, resolved.entries);
    goTo(VIEWER_PAGE_KEYS.audio);
  } catch (e) {
    error.value = errorText(e);
  }
}

// appDetail 是全局单例：失活的缓存页也会被 token 变化触发。只处理当前激活、
// 且确实属于本页的详情，避免打开其它详情时音乐页改标题或发错请求。
let lastToken = appDetail.token;
watch(
  () => appDetail.token,
  (token) => {
    if (!active.value || appDetail.kind !== "music" || token === lastToken) {
      return;
    }
    lastToken = token;
    setMobileTitle(appDetail.name || t("app.music.songs"));
    load();
  },
);

onMounted(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.music.songs"));
  load();
});
onActivated(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.music.songs"));
  load();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage layout="flush">
    <template #actions>
      <!-- 添加歌曲入口暂时隐藏：挑选交互方案未定，恢复时取消注释即可（openPicker / 候选弹层均已就绪） -->
      <!-- <template v-if="active">
        <button type="button" class="appbar-btn" :aria-label="$t('common.action.addFromFile')" @click="openPicker">
          <ScIcon name="add" />
        </button>
      </template> -->
    </template>

    <ScList :loading="loading && !rows.length" :empty="!loading && !rows.length" :divided="false">
      <ScSwipeRow v-for="(row, index) in rows" :key="row.id"
        :actions="SWIPE_ACTIONS" @action="requestDelete(row)" @click="play(index)">
        <ScListItem class="md-row">
          <template #icon><ScIcon name="play_arrow" /></template>
          <span class="cell-title">{{ row.name || "—" }}</span>
          <span v-if="isLocal(row)" class="cell-meta">{{ $t("app.music.localFile") }}</span>
        </ScListItem>
      </ScSwipeRow>
      <template #empty><p>{{ $t("app.music.songEmpty") }}</p></template>
    </ScList>

    <ScDialog :open="!!dialog"
      :title="dialog === 'picker' ? $t('common.action.addFromFile') : $t('app.music.remove')"
      @close="dialog = null">
      <template v-if="dialog === 'picker'">
        <input v-model="pickerKey" class="input picker-search" type="search"
          :placeholder="$t('common.placeholder.search')" @keyup.enter="loadCandidates(true)" />
        <ScList :loading="pickerLoading && !candidates.length" :empty="!candidates.length && !pickerLoading"
          :divided="false">
          <ScListItem v-for="row in candidates" :key="row.id" @click="addSong(row)">
            <template #icon><ScIcon name="music_note" /></template>
            <span class="cell-title">{{ row.name }}</span>
            <span class="cell-meta">
              {{ addedIds.has(String(row.id)) ? $t("app.music.added") : row.path || "—" }}
            </span>
          </ScListItem>
        </ScList>
        <ScLoadMore :loading="pickerLoading" :has-more="pickerHasMore" :count="candidates.length"
          @load="loadCandidates(false)" />
      </template>
      <p v-else class="ap-hint">{{ $t("app.music.removeItemConfirm", { name: dialog.name }) }}</p>
      <template #actions>
        <ScButton v-if="dialog === 'picker'" @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <template v-else>
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton @click="confirmDelete" type="danger">{{ $t("app.music.remove") }}</ScButton>
        </template>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 候选歌曲搜索框：弹层内单独一行，不参与列表滚动 */
.picker-search {
  margin-bottom: 8px;
}

/* 沿用旧居中确认框的等宽操作按钮，其余外观交给 ScDialog。 */
:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

/* 原生 40px 圆形浅蓝底图标；ScSwipeRow 包裹时关掉 ScList 通栏线，只留 ScListItem 底线。 */
:deep(.md-row .sc-list-item__icon) {
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

:deep(.md-row .sc-list-item__icon svg) {
  width: 22px;
  height: 22px;
}
</style>
