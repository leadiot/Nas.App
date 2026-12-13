<!-- 相册分组：对应 Nas.Android AppPhotoAlbumsActivity（月份/标签/分类/人像）。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import SwipeRow from "@/components/SwipeRow.vue";
import { appRequest } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { setMobileTitle } from "@/mobileNav";
import { openAppDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import { pageOf } from "../shared";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

const TABS = [
  { kind: 0, label: "app.photo.month", icon: "calendar", list: "/NasDocImageDate/Pages", images: "/NasDocImageDate/Images" },
  { kind: 1, label: "app.photo.tag", icon: "label", list: "/NasDocImageTag/Pages", images: "/NasDocImageTag/Images" },
  { kind: 2, label: "app.photo.category", icon: "image", list: "/NasAppPhotoHeader/Pages", images: "/NasAppPhotoHeader/Images" },
  { kind: 3, label: "app.photo.face", icon: "users", list: "/NasDocImageFaceGroup/Pages", images: "/NasDocImageFaceGroup/Images" },
];

const SWIPE_ACTIONS = [
  { key: "edit", label: t("common.edit") },
  { key: "delete", label: t("common.delete") },
];

const tab = ref(0);
const rows = ref([]);
const page = ref(1);
const totalPages = ref(1);
const loading = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const form = ref({ id: "", namec: "" });
useBackHandler(dialog, () => { dialog.value = null; });
usePageToast({ error, notice });

const current = () => TABS.find((item) => item.kind === tab.value) ?? TABS[0];
const canManage = computed(() => tab.value === 2);

async function load(reset = false) {
  if (reset) {
    page.value = 1;
    rows.value = [];
  }
  if (loading.value) {
    return;
  }
  loading.value = true;
  try {
    const data = await appRequest("GET", current().list, {
      query: { page: String(page.value), limit: "50" },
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

function selectTab(kind) {
  tab.value = kind;
  load(true);
}

function displayName(row) {
  return row.namec || row.name || row.title || row.date || row.label || t("app.photo.albums");
}

function openImages(row) {
  setMobileTitle(displayName(row));
  openAppDetail("photo", { headerId: row.id, name: displayName(row), url: current().images });
  goTo(PAGE_KEYS.photoImages);
}

function openCreate() {
  form.value = { id: "", namec: "" };
  dialog.value = "edit";
}

function openEdit(row) {
  form.value = { id: row.id, namec: displayName(row) };
  dialog.value = "edit";
}

async function save() {
  const name = form.value.namec.trim();
  if (!name) {
    error.value = t("app.photo.name");
    return;
  }
  try {
    if (form.value.id) {
      await appRequest("PUT", "/NasAppPhotoHeader", { body: { id: form.value.id, namec: name } });
    } else {
      await appRequest("POST", "/NasAppPhotoHeader", { body: { namec: name } });
    }
    dialog.value = null;
    notice.value = t("app.saved");
    selectTab(2);
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  form.value = { id: row.id, namec: displayName(row) };
  dialog.value = "delete";
}

async function confirmDelete() {
  try {
    await appRequest("DELETE", "/NasAppPhotoHeader", { query: { ids: String(form.value.id) } });
    dialog.value = null;
    selectTab(2);
  } catch (e) {
    error.value = errorText(e);
  }
}

function onSwipe(row, key) {
  if (key === "edit") {
    openEdit(row);
  } else {
    requestDelete(row);
  }
}

onMounted(() => {
  active.value = true;
  load(true);
});
onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  load(true);
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage layout="flush">
    <template #actions>
      <template v-if="active && canManage">
      <button type="button" class="appbar-btn" :aria-label="$t('app.add')" @click="openCreate">
        <ScIcon name="plus" />
      </button>
      </template>
    </template>

    <div class="ap-tabs">
      <button
        v-for="item in TABS"
        :key="item.kind"
        type="button"
        :class="{ active: tab === item.kind }"
        @click="selectTab(item.kind)"
      >
        {{ $t(item.label) }}
      </button>
    </div>

    <p v-if="loading && !rows.length" class="ap-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="!rows.length" class="ap-empty">{{ $t("app.photo.empty") }}</p>
    <ul v-else class="ap-list">
      <li v-for="row in rows" :key="row.id" class="ap-row">
        <SwipeRow v-if="canManage" :actions="SWIPE_ACTIONS" @action="onSwipe(row, $event)" @click="openImages(row)">
          <button type="button" class="ap-row-btn">
            <span class="ap-icon"><ScIcon :name="current().icon" /></span>
            <span class="ap-body">
              <span class="ap-name">{{ displayName(row) }}</span>
              <span class="ap-desc">{{ row.qty ?? row.total ?? 0 }} {{ $t("app.photo.images") }}</span>
            </span>
            <ScIcon class="ap-arrow" name="chevron-right" />
          </button>
        </SwipeRow>
        <button v-else type="button" class="ap-row-btn" @click="openImages(row)">
          <span class="ap-icon"><ScIcon :name="current().icon" /></span>
          <span class="ap-body">
            <span class="ap-name">{{ displayName(row) }}</span>
            <span class="ap-desc">{{ row.qty ?? row.total ?? 0 }} {{ $t("app.photo.images") }}</span>
          </span>
          <ScIcon class="ap-arrow" name="chevron-right" />
        </button>
      </li>
    </ul>
    <div class="mobile-more">
      <button v-if="page < totalPages" type="button" class="btn" @click="loadMore">{{ $t("common.loading") }}</button>
      <span v-else-if="rows.length">{{ $t("common.noMore") }}</span>
    </div>

    <div v-if="dialog === 'edit'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ form.id ? $t("app.photo.rename") : $t("app.photo.add") }}</h3>
        <label class="ap-field"><span>{{ $t("app.photo.name") }}</span><input v-model="form.namec" class="ap-input" /></label>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="save">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.photo.deleteConfirm", { name: form.namec }) }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </ScPage>
</template>
