<!--
 * 加入歌单弹层（桌面 / 移动共用）：多选歌单后把当前曲目加入，已在某歌单内的条目不再列出。
 * 长按心形与桌面完整播放器的「加入歌单」都走这里，避免两端各写一份选择逻辑。
-->
<script setup>
import { computed, ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { musicAdd, musicItems, musicList } from "@/api";
import { toastError, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const props = defineProps({
  open: { type: Boolean, default: false },
  /** 当前曲目：{ name, resId, local, url }。 */
  track: { type: Object, default: null },
});
const emit = defineEmits(["update:open"]);

const rows = ref([]);
const selected = ref([]);
const loading = ref(false);
const saving = ref(false);

/** 曲目标识：远端用文件编号，本地文件用路径，与默认歌单的口径一致。 */
function trackKey(item) {
  if (!item) return "";
  return String(item.resId || item.url || "");
}

const track = computed(() => props.track);
const target = computed(() => ({
  resId: String(track.value?.resId || ""),
  name: track.value?.name || "",
  local: track.value?.local ? 2 : 1,
  url: String(track.value?.url || ""),
}));

async function load() {
  loading.value = true;
  try {
    const list = (await musicList(t("app.music.favorite"))) ?? [];
    const key = trackKey(target.value);
    const filled = await Promise.all(
      list.map(async (row) => {
        const items = (await musicItems(row.id)) ?? [];
        return { ...row, filled: items.some((item) => trackKey(item) === key) };
      }),
    );
    rows.value = filled.filter((row) => !row.filled);
    selected.value = [];
  } catch (e) {
    rows.value = [];
    toastError(errorText(e));
  } finally {
    loading.value = false;
  }
}

function toggle(id) {
  const index = selected.value.indexOf(id);
  if (index >= 0) selected.value.splice(index, 1);
  else selected.value.push(id);
}

async function submit() {
  if (!selected.value.length || saving.value) return;
  saving.value = true;
  try {
    for (const headerId of selected.value) {
      await musicAdd({ headerId, ...target.value });
    }
    toastSuccess(t("common.state.saved"));
    emit("update:open", false);
  } catch (e) {
    toastError(errorText(e));
  } finally {
    saving.value = false;
  }
}

watch(
  () => props.open,
  (value) => {
    if (value) load();
  },
);
</script>

<template>
  <ScDialog :open="open" :title="$t('app.music.addTo')" @close="emit('update:open', false)">
    <ScList :loading="loading" :empty="!loading && !rows.length" divided>
      <ScListItem v-for="row in rows" :key="row.id" :arrow="false" :title="row.name"
        :subtitle="`${row.qty ?? 0} ${$t('app.music.songs')}`" @click="toggle(row.id)">
        <template #leading>
          <ScIcon :name="selected.includes(row.id) ? 'check' : 'circle'" :size="18"
            :color="selected.includes(row.id) ? 'var(--sc-primary)' : 'var(--sc-on-surface-hint)'" />
        </template>
      </ScListItem>
      <template #empty><p class="picker-empty">{{ $t("app.music.pickerEmpty") }}</p></template>
    </ScList>
    <template #actions>
      <ScButton @click="emit('update:open', false)">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :loading="saving" :disabled="!selected.length" @click="submit">
        {{ $t("common.action.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.picker-empty {
  margin: 0;
  padding: 16px 4px;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
  text-align: center;
}
</style>
