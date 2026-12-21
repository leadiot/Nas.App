<!-- 播放列表歌曲：对应 Nas.Android AppMusicDetailActivity / AppMusicPickerActivity。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { appRequest, docList, remoteDownloadUrl } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { resolveMediaEntries } from "@/views/common/mediaEntries";
import { appDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import { asArray, pageOf } from "../shared";
import "../app.css";

const SWIPE_ACTIONS = [{ key: "delete", label: t("common.action.delete") }];

const rows = ref([]);
const page = ref(1);
const totalPages = ref(1);
const loading = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const candidates = ref([]);
usePageToast({ error, notice });


async function load(reset = false) {
  if (!appDetail.headerId || loading.value) {
    return;
  }
  if (reset) {
    page.value = 1;
    rows.value = [];
  }
  loading.value = true;
  try {
    const data = await appRequest("GET", "/NasAppMusicDetail/Pages", {
      query: { headerId: String(appDetail.headerId), page: String(page.value), limit: "50" },
    });
    const result = pageOf(data);
    rows.value = reset ? result.items : [...rows.value, ...result.items];
    totalPages.value = result.totalPages;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

async function loadMore() {
  if (loading.value || page.value >= totalPages.value) {
    return;
  }
  page.value += 1;
  await load();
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
    await appRequest("POST", "/NasAppMusicDetail", {
      body: {
        headerId: Number(appDetail.headerId),
        resId: Number(row.id),
        namec: row.name,
      },
    });
    dialog.value = null;
    notice.value = t("common.state.saved");
    await load(true);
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
    await appRequest("DELETE", "/NasAppMusicDetail", { query: { ids: String(row.id) } });
    dialog.value = null;
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function play(index) {
  try {
    const resolved = await resolveMediaEntries(
      rows.value.map((row) => ({
        id: row.resId,
        name: row.namec || t("app.music.songs"),
      })),
      (id) => remoteDownloadUrl(id),
      index,
    );
    const current = resolved.entries[resolved.index];
    setMobileTitle(current.name);
    openFilePreview({ kind: "audio", ...current }, resolved.entries);
    goTo(VIEWER_PAGE_KEYS.audio);
  } catch (e) {
    error.value = errorText(e);
  }
}

// appDetail 是全局单例：失活的缓存页也会被 token 变化触发。只处理当前激活、
// 且确实属于本页的详情，避免打开相册详情时音乐页改标题或发错请求。
let lastToken = appDetail.token;
watch(
  () => appDetail.token,
  (token) => {
    if (!active.value || appDetail.kind !== "music" || token === lastToken) {
      return;
    }
    lastToken = token;
    setMobileTitle(appDetail.name || t("app.music.songs"));
    load(true);
  },
);

onMounted(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.music.songs"));
  load(true);
});
onActivated(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.music.songs"));
  load(true);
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
          <span class="cell-title">{{ row.namec || "—" }}</span>
        </ScListItem>
      </ScSwipeRow>
      <template #empty><p>{{ $t("app.music.songEmpty") }}</p></template>
    </ScList>
    <div class="mobile-more">
      <ScButton v-if="page < totalPages" @click="loadMore">{{ $t("common.state.loading") }}</ScButton>
      <span v-else-if="rows.length">{{ $t("common.state.noMore") }}</span>
    </div>

    <ScDialog :open="!!dialog"
      :title="dialog === 'picker' ? $t('common.action.addFromFile') : $t('common.action.delete')"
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
      <p v-else class="ap-hint">{{ $t("common.message.deleteConfirm", { name: dialog.namec }) }}</p>
      <template #actions>
        <ScButton v-if="dialog === 'picker'" @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <template v-else>
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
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
