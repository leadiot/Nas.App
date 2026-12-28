<!-- 移动端照片查看器右侧信息栏：照片信息 + 标签信息 + 备注信息，随当前照片切换而更新。 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import { computed } from "vue";
import { useBackHandler } from "@/composables/useBackHandler";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileRemarkEditor from "@/views/mobile/file/FileRemarkEditor.vue";
import FileTagsEditor from "@/views/mobile/file/FileTagsEditor.vue";
import PhotoInfoContent from "@/views/mobile/photo/PhotoInfoContent.vue";

const props = defineProps({
  open: { type: Boolean, default: false },
  item: { type: Object, default: null },
  resId: { type: [String, Number], default: "" },
});
const emit = defineEmits(["close", "viewLocation", "viewPerson", "locateDir"]);

const ids = computed(() => (props.resId ? [String(props.resId)] : []));

useBackHandler(() => props.open, () => emit("close"));
</script>

<template>
  <aside v-if="open" class="iv-info" :aria-label="$t('photo.info.title')">
    <header class="iv-info__head">
      <h3 class="iv-info__title">{{ $t("photo.info.title") }}</h3>
      <button
        type="button"
        class="iv-info__close"
        :aria-label="$t('common.action.close')"
        @click="emit('close')"
      >
        <ScIcon name="close" />
      </button>
    </header>

    <div class="iv-info__body">
      <PhotoInfoContent
        :item="item"
        @view-location="(payload) => emit('viewLocation', payload)"
        @view-person="() => emit('viewPerson')"
        @locate-dir="(photo) => emit('locateDir', photo)"
      />

      <section v-if="fileMetaCaps.tags && ids.length" class="iv-info__section">
        <h4 class="iv-info__section-title">{{ $t("files.meta.tagsTitle") }}</h4>
        <FileTagsEditor :res-ids="ids" :show-title="false" />
      </section>

      <section v-if="fileMetaCaps.remark && ids.length" class="iv-info__section">
        <h4 class="iv-info__section-title">{{ $t("files.meta.remarkTitle") }}</h4>
        <FileRemarkEditor :res-id="ids[0]" :show-title="false" />
      </section>
    </div>
  </aside>
</template>

<style scoped>
.iv-info {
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

.iv-info__head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: calc(var(--inset-top) + 10px) 10px 10px 16px;
  border-bottom: 1px solid var(--sc-outline);
}

.iv-info__title {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.iv-info__close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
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
  width: 22px;
  height: 22px;
}

.iv-info__body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 20px;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.iv-info__section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 14px;
  border-top: 1px solid var(--sc-outline);
}

.iv-info__section-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
}
</style>
