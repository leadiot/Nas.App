<!-- 桌面端相册图片网格：自适应列数缩略图 + 右键移出相册 + 文件库挑选，不复用移动端长按交互。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScPage from "@/components/ScPage.vue";
import { onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import {
  photoGroupImages,
  photoAlbumAdd,
  photoAlbumRemoveRes,
  docList,
  remoteMediaUrl,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { appDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import { asArray } from "@/utils/array";

const rows = ref([]);
const urls = ref({});
const page = ref(1);
const totalPages = ref(1);
const loading = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const candidates = ref([]);
usePageToast({ error, notice });

const canManage = () => appDetail.group === "album";

// 服务端返回 snake_case 的 res_id；id 是分析记录主键，不可用于预览/删除/分享
function resIdOf(row) {
  return String(row.res_id || row.resId || "");
}

async function load(reset = false) {
  if (!appDetail.group || loading.value) {
    return;
  }
  if (reset) {
    page.value = 1;
    rows.value = [];
    urls.value = {};
  }
  loading.value = true;
  try {
    const result = await photoGroupImages(
      appDetail.group,
      appDetail.headerId,
      appDetail.date,
      page.value,
      50,
    );
    rows.value = reset ? result.items : [...rows.value, ...result.items];
    totalPages.value = result.totalPages;
    const next = { ...urls.value };
    await Promise.all(
      rows.value.map(async (row) => {
        const id = resIdOf(row);
        if (id && !next[id]) {
          try {
            next[id] = await remoteMediaUrl(id);
          } catch {
            next[id] = "";
          }
        }
      }),
    );
    urls.value = next;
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

function nameOf(row) {
  return row.namec || row.name || `#${resIdOf(row)}`;
}

function openImage(index) {
  const entries = rows.value.map((row) => ({
    path: urls.value[resIdOf(row)] || "",
    name: nameOf(row),
  }));
  openFilePreview({ kind: "image", ...entries[index] }, entries);
  goTo(VIEWER_PAGE_KEYS.image);
}

async function openPicker() {
  dialog.value = "picker";
  candidates.value = [];
  try {
    candidates.value = asArray(await docList(FILE_KIND.IMAGE, "0", 1, 100, ""));
  } catch (e) {
    error.value = errorText(e);
  }
}

async function addImage(row) {
  try {
    await photoAlbumAdd(appDetail.headerId, row.id, row.name);
    dialog.value = null;
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function confirmRemove() {
  const row = dialog.value;
  try {
    await photoAlbumRemoveRes(appDetail.headerId, [resIdOf(row)]);
    dialog.value = null;
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

// appDetail 是全局单例：失活的缓存页也会被 token 变化触发。只处理当前激活、
// 且确实属于本页的详情，避免打开音乐详情时相册页发错请求。
let lastToken = appDetail.token;
watch(
  () => appDetail.token,
  (token) => {
    if (!active.value || appDetail.kind !== "photo" || token === lastToken) {
      return;
    }
    lastToken = token;
    load(true);
  },
);

onMounted(() => {
  active.value = true;
  lastToken = appDetail.token;
  load(true);
});
onActivated(() => {
  active.value = true;
  lastToken = appDetail.token;
  load(true);
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage :title="appDetail.name || $t('app.photo.images')" layout="fill">
    <template #actions>
      <ScButton v-if="canManage()" type="primary" @click="openPicker">
        <ScIcon name="add" />
        {{ $t("common.action.addFromFile") }}
      </ScButton>
    </template>

    <div class="photo-images">
      <div v-if="loading && !rows.length" class="photo-images__state">{{ $t("common.state.loading") }}</div>
      <div v-else-if="!rows.length" class="photo-images__state">{{ $t("app.photo.imageEmpty") }}</div>
      <div v-else class="photo-images__grid">
        <button
          v-for="(row, index) in rows"
          :key="row.id"
          type="button"
          class="photo-images__tile"
          @click="openImage(index)"
          @contextmenu.prevent="canManage() && (dialog = row)"
        >
          <img v-if="urls[resIdOf(row)]" :src="urls[resIdOf(row)]" :alt="nameOf(row)" loading="lazy" />
          <ScIcon v-else name="image" />
        </button>
      </div>

      <p v-if="canManage()" class="photo-images__hint">{{ $t("app.photo.imageDeleteHint") }}</p>
      <div v-if="page < totalPages" class="photo-images__more">
        <ScButton @click="loadMore">{{ $t("common.state.loading") }}</ScButton>
      </div>
    </div>

    <ScDialog
      :open="!!dialog"
      :title="dialog === 'picker' ? $t('common.action.addFromFile') : $t('common.action.delete')"
      @close="dialog = null"
    >
      <template v-if="dialog === 'picker'">
        <ScList :empty="!candidates.length" :divided="false">
          <ScListItem v-for="row in candidates" :key="row.id" @click="addImage(row)">
            <template #icon><ScIcon name="image" /></template>
            <span class="cell-title">{{ row.name }}</span>
            <span class="cell-meta">{{ row.path || "—" }}</span>
          </ScListItem>
        </ScList>
      </template>
      <p v-else class="photo-images__hint">{{ $t("common.message.deleteConfirm", { name: nameOf(dialog) }) }}</p>
      <template #actions>
        <template v-if="dialog === 'picker'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        </template>
        <template v-else>
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmRemove">{{ $t("common.action.delete") }}</ScButton>
        </template>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.photo-images {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.photo-images__state {
  padding: 48px 0;
  color: var(--sc-on-surface-hint);
  text-align: center;
}

.photo-images__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 8px;
}

.photo-images__tile {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  overflow: hidden;
  aspect-ratio: 1;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}

.photo-images__tile:hover {
  border-color: var(--sc-primary-border);
}

.photo-images__tile img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.photo-images__tile > svg {
  width: 32px;
  height: 32px;
}

.photo-images__hint {
  margin: 0;
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.photo-images__more {
  display: flex;
  justify-content: center;
}
</style>
