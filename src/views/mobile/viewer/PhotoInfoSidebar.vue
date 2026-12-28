<!-- 移动端照片查看器右侧信息栏：按 信息 / 标签 / 备注 / AI 分 TAB 展示，随当前照片切换而更新。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScTabs from "@/components/ScTabs.vue";
import { computed, ref, watch } from "vue";
import { useBackHandler } from "@/composables/useBackHandler";
import { fileMetaCaps, loadFileRemark } from "@/composables/useFileMeta";
import FileTagsEditor from "@/views/mobile/file/FileTagsEditor.vue";
import PhotoInfoContent from "@/views/mobile/app/photo/PhotoInfoContent.vue";

const props = defineProps({
  open: { type: Boolean, default: false },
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
  () => [props.open, ids.value[0], props.remarkVersion],
  async ([open, resId]) => {
    if (!open) {
      return;
    }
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

useBackHandler(() => props.open, () => emit("close"));
</script>

<template>
  <aside v-if="open" class="iv-info" :aria-label="$t('photo.info.title')">
    <div class="iv-info__tabs-row">
      <ScTabs
        v-model="activeTab"
        class="iv-info__tabs"
        :items="tabs"
        :aria-label="$t('photo.info.title')"
      />
      <button
        type="button"
        class="iv-info__close"
        :aria-label="$t('common.action.close')"
        @click="emit('close')"
      >
        <ScIcon name="close" />
      </button>
    </div>

    <div class="iv-info__body">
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
      <div v-else-if="activeTab === 'remark'" class="iv-info__remark">
        <p v-if="remarkText" class="iv-info__remark-text">{{ remarkText }}</p>
        <p v-else class="iv-info__remark-empty">{{ $t("files.meta.noRemark") }}</p>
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
.iv-info {
  /* 侧栏局部深色令牌：比预览底色 #171a20 略亮以形成层次，Teleport 弹窗不受影响 */
  color-scheme: dark;
  --sc-surface: #1e222a;
  --sc-surface-variant: #262c36;
  --sc-on-surface: #e7eaf0;
  --sc-on-surface-variant: #b0b8c4;
  --sc-on-surface-hint: #8b95a4;
  --sc-outline: #343c49;
  --sc-outline-strong: #b0b8c4;
  --sc-hover: #2f3744;
  --sc-primary: #75a8ff;
  --sc-primary-soft: #22375a;
  --sc-primary-border: #3a5b93;
  --sc-primary-strong: #96beff;
  --sc-on-primary: #12161b;
  --sc-primary-container: #22375a;
  --sc-on-primary-container: #d6e5ff;
  --sc-focus-ring: #75a8ff;

  display: flex;
  flex: none;
  flex-direction: column;
  width: min(80vw, 340px);
  height: 100%;
  border-left: 1px solid var(--sc-outline);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  box-shadow: var(--sc-shadow-lg);
}

/* TAB 行与唯一关闭按钮同排，去掉独立标题栏，避免双层顶栏。 */
.iv-info__tabs-row {
  display: flex;
  flex: none;
  align-items: center;
  padding: calc(var(--inset-top) + 10px) 10px 0 12px;
  border-bottom: 1px solid var(--sc-outline);
}

/* 移动端 ScTabs 全局样式去下划线并居中，侧栏内恢复左对齐。 */
.iv-info .iv-info__tabs {
  flex: 1;
  min-width: 0;
  justify-content: flex-start;
  padding: 0 0 8px;
  border-bottom: 0;
}

.iv-info .iv-info__tabs :deep(.sc-tabs__item) {
  padding: 8px 0;
  font-size: 14px;
}

.iv-info__close {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.iv-info__close:active {
  background: var(--sc-hover);
}

.iv-info__close :deep(svg) {
  width: 20px;
  height: 20px;
}

.iv-info__body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.iv-info__remark {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 16px;
}

.iv-info__remark-text {
  margin: 0;
  font-size: 14px;
  line-height: 1.6;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.iv-info__remark-empty {
  margin: 0;
  color: var(--sc-on-surface-hint);
  font-size: 14px;
}
</style>
