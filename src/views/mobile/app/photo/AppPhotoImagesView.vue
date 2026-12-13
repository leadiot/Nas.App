<!-- 相册图片网格：对应 Nas.Android AppPhotoAlbumImagesActivity。 -->
<script setup>
import { onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import { appRequest, docList, remoteMediaUrl } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { appDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import { asArray, pageOf } from "../shared";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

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
useBackHandler(dialog, () => { dialog.value = null; });
usePageToast({ error, notice });

let longPressTimer = null;
let suppressClick = false;

const canManage = () => appDetail.url === "/NasAppPhotoHeader/Images";

async function load(reset = false) {
  if (!appDetail.url || loading.value) {
    return;
  }
  if (reset) {
    page.value = 1;
    rows.value = [];
    urls.value = {};
  }
  loading.value = true;
  try {
    const data = await appRequest("GET", appDetail.url, {
      query: { id: String(appDetail.headerId), page: String(page.value), limit: "50" },
    });
    const result = pageOf(data);
    rows.value = reset ? result.items : [...rows.value, ...result.items];
    totalPages.value = result.totalPages;
    const next = { ...urls.value };
    await Promise.all(
      rows.value.map(async (row) => {
        const id = row.resId ?? row.id;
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
  return row.namec || row.name || `#${row.resId ?? row.id}`;
}

function openImage(index) {
  if (suppressClick) {
    suppressClick = false;
    return;
  }
  const entries = rows.value.map((row) => ({
    path: urls.value[row.resId ?? row.id] || "",
    name: nameOf(row),
  }));
  setMobileTitle(entries[index].name);
  openFilePreview({ kind: "image", ...entries[index] }, entries);
  goTo(VIEWER_PAGE_KEYS.image);
}

function onTileDown(row) {
  if (!canManage()) {
    return;
  }
  clearTimeout(longPressTimer);
  longPressTimer = setTimeout(() => {
    suppressClick = true;
    dialog.value = row;
  }, 600);
}

function onTileUp() {
  clearTimeout(longPressTimer);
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
    await appRequest("POST", "/NasAppPhotoDetail", {
      body: {
        headerId: Number(appDetail.headerId),
        resId: Number(row.id),
        namec: row.name,
      },
    });
    dialog.value = null;
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function confirmDelete() {
  const row = dialog.value;
  try {
    await appRequest("DELETE", "/NasAppPhotoDetail", { query: { ids: String(row.id) } });
    dialog.value = null;
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

// appDetail 是全局单例：失活的缓存页也会被 token 变化触发。只处理当前激活、
// 且确实属于本页的详情，避免打开音乐详情时相册页改标题或发错请求。
let lastToken = appDetail.token;
watch(
  () => appDetail.token,
  (token) => {
    if (!active.value || appDetail.kind !== "photo" || token === lastToken) {
      return;
    }
    lastToken = token;
    setMobileTitle(appDetail.name || t("app.photo.images"));
    load(true);
  },
);

onMounted(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.photo.images"));
  load(true);
});
onActivated(() => {
  active.value = true;
  lastToken = appDetail.token;
  setMobileTitle(appDetail.name || t("app.photo.images"));
  load(true);
});
onDeactivated(() => {
  active.value = false;
});
onBeforeUnmount(() => clearTimeout(longPressTimer));
</script>

<template>
  <ScPage layout="flush">
    <template #actions>
      <template v-if="active && canManage()">
      <button type="button" class="appbar-btn" :aria-label="$t('app.photo.addImage')" @click="openPicker">
        <ScIcon name="plus" />
      </button>
      </template>
    </template>

    <p v-if="loading && !rows.length" class="ap-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="!rows.length" class="ap-empty">{{ $t("app.photo.imageEmpty") }}</p>
    <div v-else class="ap-grid">
      <button
        v-for="(row, index) in rows"
        :key="row.id"
        type="button"
        class="ap-tile"
        @click="openImage(index)"
        @touchstart.passive="onTileDown(row)"
        @touchend="onTileUp"
        @touchcancel="onTileUp"
        @contextmenu.prevent="canManage() && (dialog = row)"
      >
        <img v-if="urls[row.resId ?? row.id]" :src="urls[row.resId ?? row.id]" :alt="nameOf(row)" loading="lazy" />
        <ScIcon v-else name="image" />
      </button>
    </div>
    <p v-if="canManage()" class="ap-hint">{{ $t("app.photo.imageDeleteHint") }}</p>
    <div class="mobile-more">
      <button v-if="page < totalPages" type="button" class="btn" @click="loadMore">{{ $t("common.loading") }}</button>
      <span v-else-if="rows.length">{{ $t("common.noMore") }}</span>
    </div>

    <div v-if="dialog === 'picker'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog">
        <h3>{{ $t("app.photo.addImage") }}</h3>
        <p v-if="!candidates.length" class="ap-empty">{{ $t("common.empty") }}</p>
        <ul v-else class="ap-list">
          <li v-for="row in candidates" :key="row.id" class="ap-row">
            <button type="button" class="ap-row-btn" @click="addImage(row)">
              <span class="ap-icon"><ScIcon name="image" /></span>
              <span class="ap-body"><span class="ap-name">{{ row.name }}</span><span class="ap-desc">{{ row.path || "—" }}</span></span>
            </button>
          </li>
        </ul>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog && typeof dialog === 'object'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.photo.deleteConfirm", { name: nameOf(dialog) }) }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </ScPage>
</template>

<style scoped>
.ap-grid {
  gap: 2px;
  padding: 2px;
}

.ap-tile {
  aspect-ratio: 1;
  border-radius: 8px;
}

.ap-tile > svg {
  width: 32px;
  height: 32px;
}
</style>
