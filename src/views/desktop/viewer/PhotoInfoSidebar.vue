<!-- 桌面端照片查看器右侧信息栏：照片信息 + 标签信息 + 备注信息，随当前照片切换而更新。 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import { computed } from "vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileRemarkEditor from "@/views/desktop/file/FileRemarkEditor.vue";
import FileTagsEditor from "@/views/desktop/file/FileTagsEditor.vue";
import PhotoInfoContent from "@/views/desktop/photo/PhotoInfoContent.vue";

const props = defineProps({
  item: { type: Object, default: null },
  resId: { type: [String, Number], default: "" },
});
const emit = defineEmits(["close", "viewLocation", "viewPerson", "locateDir"]);

const ids = computed(() => (props.resId ? [String(props.resId)] : []));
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

    <div class="ip-info__body">
      <PhotoInfoContent
        :item="item"
        @view-location="(payload) => emit('viewLocation', payload)"
        @view-person="() => emit('viewPerson')"
        @locate-dir="(photo) => emit('locateDir', photo)"
      />

      <section v-if="fileMetaCaps.tags && ids.length" class="ip-info__section">
        <h4 class="ip-info__section-title">{{ $t("files.meta.tagsTitle") }}</h4>
        <FileTagsEditor :res-ids="ids" :show-title="false" />
      </section>

      <section v-if="fileMetaCaps.remark && ids.length" class="ip-info__section">
        <h4 class="ip-info__section-title">{{ $t("files.meta.remarkTitle") }}</h4>
        <FileRemarkEditor :res-id="ids[0]" :show-title="false" />
      </section>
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
  height: 100%;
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
  border-bottom: 1px solid var(--sc-outline);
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
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 20px;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.ip-info__section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 14px;
  border-top: 1px solid var(--sc-outline);
}

.ip-info__section-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
}
</style>
