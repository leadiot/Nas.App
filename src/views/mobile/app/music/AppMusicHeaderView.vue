<!-- 音乐播放列表：对应 Nas.Android AppMusicHeaderActivity。 -->
<script setup>
import { onActivated, onDeactivated, onMounted, ref } from "vue";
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

const SWIPE_ACTIONS = [
  { key: "edit", label: t("common.edit") },
  { key: "delete", label: t("common.delete") },
];

const rows = ref([]);
const page = ref(1);
const totalPages = ref(1);
const loading = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const form = ref({ id: "", namec: "" });
usePageToast({ error, notice });

useBackHandler(dialog, () => { dialog.value = null; });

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
    const data = await appRequest("GET", "/NasAppMusicHeader/Pages", {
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

function openCreate() {
  form.value = { id: "", namec: "" };
  dialog.value = "edit";
}

function openEdit(row) {
  form.value = { id: row.id, namec: row.namec || "" };
  dialog.value = "edit";
}

async function save() {
  const name = form.value.namec.trim();
  if (!name) {
    error.value = t("app.music.name");
    return;
  }
  try {
    if (form.value.id) {
      await appRequest("PUT", "/NasAppMusicHeader", { body: { id: form.value.id, namec: name } });
    } else {
      await appRequest("POST", "/NasAppMusicHeader", { body: { namec: name } });
    }
    dialog.value = null;
    notice.value = t("app.saved");
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  form.value = { id: row.id, namec: row.namec || "" };
  dialog.value = "delete";
}

async function confirmDelete() {
  try {
    await appRequest("DELETE", "/NasAppMusicHeader", { query: { ids: String(form.value.id) } });
    dialog.value = null;
    await load(true);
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

function openDetail(row) {
  setMobileTitle(row.namec || t("app.music.songs"));
  openAppDetail("music", { headerId: row.id, name: row.namec });
  goTo(PAGE_KEYS.musicDetail);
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
      <template v-if="active">
      <button type="button" class="appbar-btn" :aria-label="$t('app.add')" @click="openCreate">
        <ScIcon name="plus" />
      </button>
      </template>
    </template>

    <p v-if="loading && !rows.length" class="ap-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="!rows.length" class="ap-empty">{{ $t("app.music.empty") }}</p>
    <ul v-else class="ap-list">
      <li v-for="row in rows" :key="row.id" class="ap-row">
        <SwipeRow :actions="SWIPE_ACTIONS" @action="onSwipe(row, $event)" @click="openDetail(row)">
          <button type="button" class="ap-row-btn">
            <span class="ap-icon"><ScIcon name="music" /></span>
            <span class="ap-body">
              <span class="ap-name">{{ row.namec || "—" }}</span>
              <span class="ap-desc">{{ row.qty ?? 0 }} {{ $t("app.music.songs") }}</span>
            </span>
            <ScIcon class="ap-arrow" name="chevron-right" />
          </button>
        </SwipeRow>
      </li>
    </ul>
    <div class="mobile-more">
      <button v-if="page < totalPages" type="button" class="btn" @click="loadMore">{{ $t("common.loading") }}</button>
      <span v-else-if="rows.length">{{ $t("common.noMore") }}</span>
    </div>

    <div v-if="dialog === 'edit'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ form.id ? $t("app.music.rename") : $t("app.music.add") }}</h3>
        <label class="ap-field"><span>{{ $t("app.music.name") }}</span><input v-model="form.namec" class="ap-input" /></label>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="save">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.music.deleteConfirm", { name: form.namec }) }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </ScPage>
</template>
