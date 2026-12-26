<!-- 相册分组：对应 Nas.Android AppPhotoAlbumsActivity（月份/标签/分类/人像）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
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

const TABS = [
  { kind: 0, label: "app.photo.month", icon: "calendar_month", list: "/NasDocImageDate/Pages", images: "/NasDocImageDate/Images" },
  { kind: 1, label: "app.photo.tag", icon: "label", list: "/NasDocImageTag/Pages", images: "/NasDocImageTag/Images" },
  { kind: 2, label: "app.photo.category", icon: "image", list: "/NasAppPhotoHeader/Pages", images: "/NasAppPhotoHeader/Images" },
  { kind: 3, label: "app.photo.face", icon: "group", list: "/NasDocImageFaceGroup/Pages", images: "/NasDocImageFaceGroup/Images" },
];

const SWIPE_ACTIONS = [
  { key: "edit", label: t("common.action.edit") },
  { key: "delete", label: t("common.action.delete") },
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
    notice.value = t("common.state.saved");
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
      <button type="button" class="appbar-btn" :aria-label="$t('common.action.add')" @click="openCreate">
        <ScIcon name="add" />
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

    <ScList :loading="loading && !rows.length" :empty="!loading && !rows.length" :divided="false">
      <ScSwipeRow v-for="row in rows" :key="row.id"
        :actions="canManage ? SWIPE_ACTIONS : []" @action="onSwipe(row, $event)" @click="openImages(row)">
        <ScListItem class="pa-row">
          <template #icon><ScIcon :name="current().icon" /></template>
          <span class="cell-title">{{ displayName(row) }}</span>
          <span class="cell-meta">{{ row.qty ?? row.total ?? 0 }} {{ $t("app.photo.images") }}</span>
        </ScListItem>
      </ScSwipeRow>
      <template #empty><p>{{ $t("app.photo.empty") }}</p></template>
    </ScList>
    <div class="mobile-more">
      <ScButton v-if="page < totalPages" @click="loadMore">{{ $t("common.state.loading") }}</ScButton>
      <span v-else-if="rows.length">{{ $t("common.state.noMore") }}</span>
    </div>

    <ScDialog :open="!!dialog"
      :title="dialog === 'edit' ? (form.id ? $t('app.photo.rename') : $t('app.photo.add')) : $t('common.action.delete')"
      @close="dialog = null">
      <label v-if="dialog === 'edit'" class="ap-field"><span>{{ $t("app.photo.name") }}</span><input v-model="form.namec" class="ap-input" /></label>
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

/* 原生 item_app_* 是 40px 圆形浅蓝底图标，ScListItem 默认是 34px 圆角方块，这里覆盖回来。
   ScSwipeRow 包裹时 ScList 的通栏顶线会命中外层，故 :divided=false，由 ScListItem 自带底线画线。 */
:deep(.pa-row .sc-list-item__icon) {
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

:deep(.pa-row .sc-list-item__icon svg) {
  width: 22px;
  height: 22px;
}
</style>
