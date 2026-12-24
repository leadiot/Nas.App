<!-- 歌单曲目：本地歌单的曲目增删，播放走远端直链或本地路径。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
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

async function openPicker() {
  dialog.value = "picker";
  candidates.value = [];
  try {
    const result = await docList(FILE_KIND.AUDIO, "0", 1, 100, "");
    candidates.value = asArray(result);
  } catch (e) {
    error.value = errorText(e);
  }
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
    dialog.value = null;
    notice.value = t("common.state.saved");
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
      <template v-if="active">
      <button type="button" class="appbar-btn" :aria-label="$t('common.action.addFromFile')" @click="openPicker">
        <ScIcon name="plus" />
      </button>
      </template>
    </template>

    <ScList :loading="loading && !rows.length" :empty="!loading && !rows.length" :divided="false">
      <ScSwipeRow v-for="(row, index) in rows" :key="row.id"
        :actions="SWIPE_ACTIONS" @action="requestDelete(row)" @click="play(index)">
        <ScListItem class="md-row">
          <template #icon><ScIcon name="play" /></template>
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
        <ScList :empty="!candidates.length" :divided="false">
          <ScListItem v-for="row in candidates" :key="row.id" @click="addSong(row)">
            <template #icon><ScIcon name="music" /></template>
            <span class="cell-title">{{ row.name }}</span>
            <span class="cell-meta">{{ row.path || "—" }}</span>
          </ScListItem>
        </ScList>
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
