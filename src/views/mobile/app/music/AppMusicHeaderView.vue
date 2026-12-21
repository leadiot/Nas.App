<!-- 音乐播放列表：对应 Nas.Android AppMusicHeaderActivity。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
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

const SWIPE_ACTIONS = [
  { key: "edit", label: t("common.action.edit") },
  { key: "delete", label: t("common.action.delete") },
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
    notice.value = t("common.state.saved");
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
      <button type="button" class="appbar-btn" :aria-label="$t('common.action.add')" @click="openCreate">
        <ScIcon name="plus" />
      </button>
      </template>
    </template>

    <ScList :loading="loading && !rows.length" :empty="!loading && !rows.length" :divided="false">
      <ScSwipeRow v-for="row in rows" :key="row.id"
        :actions="SWIPE_ACTIONS" @action="onSwipe(row, $event)" @click="openDetail(row)">
        <ScListItem class="mh-row">
          <template #icon><ScIcon name="music" /></template>
          <span class="cell-title">{{ row.namec || "—" }}</span>
          <span class="cell-meta">{{ row.qty ?? 0 }} {{ $t("app.music.songs") }}</span>
        </ScListItem>
      </ScSwipeRow>
      <template #empty><p>{{ $t("app.music.empty") }}</p></template>
    </ScList>
    <div class="mobile-more">
      <ScButton v-if="page < totalPages" @click="loadMore">{{ $t("common.state.loading") }}</ScButton>
      <span v-else-if="rows.length">{{ $t("common.state.noMore") }}</span>
    </div>

    <ScDialog :open="!!dialog"
      :title="dialog === 'edit' ? (form.id ? $t('app.music.rename') : $t('app.music.add')) : $t('common.action.delete')"
      @close="dialog = null">
      <label v-if="dialog === 'edit'" class="ap-field"><span>{{ $t("app.music.name") }}</span><input v-model="form.namec" class="ap-input" /></label>
      <p v-else class="ap-hint">{{ $t("common.message.deleteConfirm", { name: form.namec }) }}</p>
      <template #actions>
        <template v-if="dialog === 'edit'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" @click="save">{{ $t("common.action.save") }}</ScButton>
        </template>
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
:deep(.mh-row .sc-list-item__icon) {
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

:deep(.mh-row .sc-list-item__icon svg) {
  width: 22px;
  height: 22px;
}
</style>
