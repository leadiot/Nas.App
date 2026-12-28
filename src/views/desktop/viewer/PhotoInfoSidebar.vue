<!-- 桌面端照片查看器右侧信息栏：按 信息 / 标签 / 备注 / AI 分 TAB 展示，随当前照片切换而更新。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScTabs from "@/components/ScTabs.vue";
import { computed, ref, watch } from "vue";
import { fileMetaCaps, loadFileRemark } from "@/composables/useFileMeta";
import FileTagsEditor from "@/views/desktop/file/FileTagsEditor.vue";
import PhotoInfoContent from "@/views/desktop/app/photo/PhotoInfoContent.vue";

const props = defineProps({
  item: { type: Object, default: null },
  resId: { type: [String, Number], default: "" },
  /** 备注对话框保存成功后递增，用于刷新侧栏只读备注。 */
  remarkVersion: { type: Number, default: 0 },
});
const emit = defineEmits(["close", "viewLocation", "viewPerson", "locateDir", "editRemark"]);

const ids = computed(() => (props.resId ? [String(props.resId)] : []));
const activeTab = ref("info");
const remarkText = ref("");

watch(
  () => [ids.value[0], props.remarkVersion],
  async ([resId]) => {
    remarkText.value = resId ? await loadFileRemark(resId).catch(() => "") : "";
  },
  { immediate: true },
);

// AI 先灰显占位，后续接入时去掉 disabled 并补对应面板即可，无需改布局。
const tabs = computed(() => [
  { key: "info", labelKey: "photo.sidebar.tab.info" },
  ...(fileMetaCaps.tags && ids.value.length
    ? [{ key: "tags", labelKey: "photo.sidebar.tab.tags" }]
    : []),
  ...(fileMetaCaps.remark && ids.value.length
    ? [{ key: "remark", labelKey: "photo.sidebar.tab.remark" }]
    : []),
  { key: "ai", labelKey: "photo.sidebar.tab.ai", disabled: true },
]);

watch(tabs, (list) => {
  if (!list.some((tab) => tab.key === activeTab.value)) {
    activeTab.value = "info";
  }
});
</script>

<template>
  <aside class="ip-info" :aria-label="$t('photo.info.title')">
    <header class="ip-info__head">
      <h3 class="ip-info__title">{{ $t("photo.info.title") }}</h3>
      <button
        type="button"
        class="ip-info__close"
        :aria-label="$t('common.action.close')"
        @click="emit('close')"
      >
        <ScIcon name="close" />
      </button>
    </header>

    <ScTabs
      v-model="activeTab"
      class="ip-info__tabs"
      :items="tabs"
      :aria-label="$t('photo.info.title')"
    />

    <div class="ip-info__body">
      <PhotoInfoContent
        v-if="activeTab === 'info'"
        :item="item"
        @view-location="(payload) => emit('viewLocation', payload)"
        @view-person="() => emit('viewPerson')"
        @locate-dir="(photo) => emit('locateDir', photo)"
      />
      <FileTagsEditor
        v-else-if="activeTab === 'tags'"
        :res-ids="ids"
        :show-title="false"
      />
      <div v-else-if="activeTab === 'remark'" class="ip-info__remark">
        <p v-if="remarkText" class="ip-info__remark-text">{{ remarkText }}</p>
        <p v-else class="ip-info__remark-empty">{{ $t("files.meta.noRemark") }}</p>
        <ScButton
          v-if="fileMetaCaps.remark && ids.length"
          type="primary"
          @click="emit('editRemark')"
        >
          {{ $t("photo.sidebar.editRemark") }}
        </ScButton>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.ip-info {
  display: flex;
  flex: none;
  flex-direction: column;
  width: 340px;
  max-width: 42vw;
  align-self: stretch;
  min-height: 0;
  border-left: 1px solid var(--sc-outline);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}

.ip-info__head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  height: 52px;
  padding: 0 12px 0 16px;
}

.ip-info .ip-info__tabs {
  flex: none;
  padding: 0 12px;
}

.ip-info .ip-info__tabs :deep(.sc-tabs__item) {
  font-size: 13px;
}

.ip-info__title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.ip-info__close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.ip-info__close:hover {
  background: var(--sc-hover);
}

.ip-info__close :deep(svg) {
  width: 18px;
  height: 18px;
}

.ip-info__body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.ip-info__remark {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 16px;
}

.ip-info__remark-text {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.ip-info__remark-empty {
  margin: 0;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
}
</style>
