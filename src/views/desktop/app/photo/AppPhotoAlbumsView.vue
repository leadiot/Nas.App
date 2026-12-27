<!-- 桌面端相册分组：卡片网格 + 显式编辑/删除按钮，不复用移动端列表与滑动交互。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScTabs from "@/components/ScTabs.vue";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import {
  photoGroups,
  photoAlbumCreate,
  photoAlbumRename,
  photoAlbumDelete,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openAppDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";

const TABS = [
  { key: 0, labelKey: "app.photo.month", icon: "calendar_month", group: "date" },
  { key: 1, labelKey: "app.photo.tag", icon: "label", group: "tag" },
  { key: 2, labelKey: "app.photo.category", icon: "image", group: "album" },
  { key: 3, labelKey: "app.photo.face", icon: "group", group: "faceGroup" },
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

const current = () => TABS.find((item) => item.key === tab.value) ?? TABS[0];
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
    const result = await photoGroups(current().group, page.value, 50);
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

function selectTab(key) {
  tab.value = Number(key);
  load(true);
}

function displayName(row) {
  return row.namec || row.name || row.title || row.date || row.label || t("app.photo.albums");
}

function openImages(row) {
  openAppDetail("photo", {
    headerId: row.id,
    name: displayName(row),
    group: current().group,
    // 月份分组在演示服务端按 date 过滤，本地源码按 id(shoot_date) 过滤，两者都带上
    date: tab.value === 0 ? row.date || displayName(row) : displayName(row),
  });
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
      await photoAlbumRename(form.value.id, name);
    } else {
      await photoAlbumCreate(name);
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
    await photoAlbumDelete([String(form.value.id)]);
    dialog.value = null;
    selectTab(2);
  } catch (e) {
    error.value = errorText(e);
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
  <ScPage :title="$t('menu.app.photo')" layout="fill">
    <template #actions>
      <ScButton v-if="canManage" type="primary" @click="openCreate">
        <ScIcon name="add" />
        {{ $t("app.photo.add") }}
      </ScButton>
    </template>

    <div class="photo-groups">
      <ScTabs
        :model-value="tab"
        :items="TABS.map((item) => ({ key: item.key, labelKey: item.labelKey }))"
        :aria-label="$t('menu.app.photo')"
        @change="selectTab"
      />

      <div v-if="loading && !rows.length" class="photo-groups__state">{{ $t("common.state.loading") }}</div>
      <div v-else-if="!rows.length" class="photo-groups__state">{{ $t("app.photo.empty") }}</div>
      <div v-else class="photo-groups__grid">
        <div v-for="row in rows" :key="row.id" class="photo-group-card" @click="openImages(row)">
          <span class="photo-group-card__icon"><ScIcon :name="current().icon" /></span>
          <span class="photo-group-card__body">
            <span class="photo-group-card__name">{{ displayName(row) }}</span>
            <span class="photo-group-card__meta">{{ row.qty ?? row.total ?? 0 }} {{ $t("app.photo.images") }}</span>
          </span>
          <span v-if="canManage" class="photo-group-card__actions" @click.stop>
            <ScButton variant="text" icon :aria-label="$t('common.action.edit')" @click="openEdit(row)">
              <ScIcon name="edit" />
            </ScButton>
            <ScButton variant="text" icon :aria-label="$t('common.action.delete')" @click="requestDelete(row)">
              <ScIcon name="delete" />
            </ScButton>
          </span>
        </div>
      </div>

      <div v-if="page < totalPages" class="photo-groups__more">
        <ScButton @click="loadMore">{{ $t("common.state.loading") }}</ScButton>
      </div>
    </div>

    <ScDialog
      :open="!!dialog"
      :title="
        dialog === 'edit'
          ? form.id
            ? $t('app.photo.rename')
            : $t('app.photo.add')
          : $t('common.action.delete')
      "
      @close="dialog = null"
    >
      <label v-if="dialog === 'edit'" class="photo-groups__field">
        <span>{{ $t("app.photo.name") }}</span>
        <input v-model="form.namec" class="photo-groups__input" @keyup.enter="save" />
      </label>
      <p v-else class="photo-groups__hint">{{ $t("common.message.deleteConfirm", { name: form.namec }) }}</p>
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
.photo-groups {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.photo-groups__state {
  padding: 48px 0;
  color: var(--sc-on-surface-hint);
  text-align: center;
}

.photo-groups__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 12px;
}

.photo-group-card {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  cursor: pointer;
  transition: background 150ms ease, border-color 150ms ease;
}

.photo-group-card:hover {
  border-color: var(--sc-primary-border);
  background: var(--hover);
}

.photo-group-card__icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  background: var(--sc-primary-container);
  color: var(--sc-on-primary-container);
}

.photo-group-card__icon svg {
  width: 22px;
  height: 22px;
}

.photo-group-card__body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.photo-group-card__name {
  overflow: hidden;
  font-size: 15px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.photo-group-card__meta {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.photo-group-card__actions {
  display: inline-flex;
  flex: none;
  gap: 2px;
}

.photo-groups__more {
  display: flex;
  justify-content: center;
  padding: 8px 0 16px;
}

.photo-groups__field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.photo-groups__input {
  min-height: 36px;
  padding: 6px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}

.photo-groups__hint {
  margin: 0;
  color: var(--sc-on-surface);
}
</style>
