<!-- 音乐歌单：本地优先存储，同步走 musicSync（对应服务端 NasSyncMusic* 接口）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { musicCreate, musicDelete, musicList, musicRename, musicSync } from "@/api";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { setMobileTitle } from "@/mobileNav";
import { openAppDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";
import "../app.css";

const SWIPE_ACTIONS = [
  { key: "edit", label: t("common.action.edit") },
  { key: "delete", label: t("common.action.delete") },
];
// 默认歌单「我喜欢」不可删除，只保留更名。
const DEFAULT_ACTIONS = [{ key: "edit", label: t("common.action.edit") }];
const MENU_ITEMS = [{ key: "sync", labelKey: "common.action.sync" }];

const rows = ref([]);
const loading = ref(false);
const syncing = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const form = ref({ id: "", name: "", isDefault: false, wasDefault: false });
usePageToast({ error, notice });

const isDefault = (row) => Number(row.isDefault) === 2;

async function load() {
  if (loading.value) {
    return;
  }
  loading.value = true;
  try {
    rows.value = (await musicList(t("app.music.favorite"))) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  } finally {
    loading.value = false;
  }
}

async function sync() {
  if (syncing.value) {
    return;
  }
  syncing.value = true;
  try {
    await musicSync();
    notice.value = t("common.state.syncDone");
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
  }
}

function onMenu(key) {
  if (key === "sync") sync();
}

function openCreate() {
  form.value = { id: "", name: "", isDefault: false, wasDefault: false };
  dialog.value = "edit";
}

function openEdit(row) {
  const defaulted = isDefault(row);
  form.value = {
    id: row.id,
    name: row.name || "",
    isDefault: defaulted,
    wasDefault: defaulted,
  };
  dialog.value = "edit";
}

async function save() {
  const name = form.value.name.trim();
  if (!name) {
    error.value = t("app.music.name");
    return;
  }
  try {
    if (form.value.id) await musicRename(form.value.id, name, form.value.isDefault ? 2 : 1);
    else await musicCreate(name);
    dialog.value = null;
    notice.value = t("common.state.saved");
    useAudioPlayer().refreshFavorites();
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  form.value = { id: row.id, name: row.name || "", isDefault: false, wasDefault: false };
  dialog.value = "delete";
}

async function confirmDelete() {
  try {
    await musicDelete([form.value.id]);
    dialog.value = null;
    await load();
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
  setMobileTitle(row.name || t("app.music.songs"));
  openAppDetail("music", { headerId: row.id, name: row.name });
  goTo(PAGE_KEYS.musicDetail);
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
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
        <button type="button" class="appbar-btn" :aria-label="$t('common.action.add')" @click="openCreate">
          <ScIcon name="add" />
        </button>
        <ScPopupMenu :items="MENU_ITEMS" align="end" @select="onMenu" />
      </template>
    </template>

    <ScList :loading="loading && !rows.length" :empty="!loading && !rows.length" :divided="false">
      <ScSwipeRow v-for="row in rows" :key="row.id" :actions="isDefault(row) ? DEFAULT_ACTIONS : SWIPE_ACTIONS"
        @action="onSwipe(row, $event)" @click="openDetail(row)">
        <ScListItem class="mh-row">
          <template #icon>
            <ScIcon :name="isDefault(row) ? 'favorite' : 'music_note'" />
          </template>
          <span class="cell-title">{{ row.name || "—" }}</span>
          <span class="cell-meta">{{ row.qty ?? 0 }} {{ $t("app.music.songs") }}</span>
        </ScListItem>
      </ScSwipeRow>
      <template #empty>
        <p>{{ $t("app.music.empty") }}</p>
      </template>
    </ScList>

    <ScDialog :open="!!dialog"
      :title="dialog === 'edit' ? (form.id ? $t('app.music.rename') : $t('app.music.add')) : $t('common.action.delete')"
      @close="dialog = null">
      <template v-if="dialog === 'edit'">
        <label class="ap-field"><span>{{ $t("app.music.name") }}</span><input v-model="form.name"
            class="ap-input" /></label>
        <div v-if="form.id" class="ap-switch-row">
          <div class="ap-switch-copy">
            <span>{{ $t("app.music.setDefault") }}</span>
            <small>{{ $t("app.music.setDefaultHint") }}</small>
          </div>
          <ScSwitch v-model="form.isDefault" :disabled="form.wasDefault" />
        </div>
      </template>
      <p v-else class="ap-hint">{{ $t("common.message.deleteConfirm", { name: form.name }) }}</p>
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

.ap-switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 4px;
}

.ap-switch-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  color: var(--sc-on-surface);
  font-size: 14px;
}

.ap-switch-copy small {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}
</style>
