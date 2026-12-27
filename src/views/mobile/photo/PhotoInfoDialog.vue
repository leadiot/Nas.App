<!-- 移动端照片详情全屏页：后台解析结果 + 本端文件级标签/备注组件。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import { computed, ref, watch } from "vue";
import { photoAutoTags } from "@/api";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { parseExifFields, photoLocationText, photoName } from "@/composables/usePhotoActions";
import { formatDateTime, formatSize } from "@/utils/format";
import FileRemarkEditor from "@/views/mobile/file/FileRemarkEditor.vue";
import FileTagsEditor from "@/views/mobile/file/FileTagsEditor.vue";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  item: { type: Object, default: null },
});
const emit = defineEmits(["viewCity", "viewPerson", "locateDir"]);

const autoTags = ref([]);
const item = computed(() => props.item ?? null);
const exif = computed(() => parseExifFields(item.value?.exifJson));
const location = computed(() => photoLocationText(item.value));
const shootTime = computed(() => {
  const value = Number(item.value?.shootTime) || 0;
  return value > 0 ? formatDateTime(value) : "";
});
const modified = computed(() => {
  const value = Number(item.value?.updateTime) || 0;
  return value > 0 ? formatDateTime(value) : "";
});
const resolution = computed(() => {
  const w = Number(item.value?.width) || 0;
  const h = Number(item.value?.height) || 0;
  return w && h ? `${w} × ${h}` : "";
});
const format = computed(() => photoName(item.value).split(".").pop()?.toUpperCase() ?? "");
const coords = computed(() => {
  const lng = Number(item.value?.lng) || 0;
  const lat = Number(item.value?.lat) || 0;
  return lng || lat ? `${lng.toFixed(6)}, ${lat.toFixed(6)}` : "";
});

watch(
  () => [open.value, item.value?.id],
  async ([visible, id]) => {
    if (!visible || !id) {
      autoTags.value = [];
      return;
    }
    autoTags.value = await photoAutoTags(id).catch(() => []);
  },
  { immediate: true },
);
</script>

<template>
  <ScFullscreenDialog v-model:open="open" :title="$t('photo.info.title')">
    <div v-if="item" class="mi-body">
      <p class="mi-name">{{ photoName(item) }}</p>

      <dl class="mi-list">
        <div v-if="shootTime || modified" class="mi-row">
          <dt>{{ $t("photo.info.shootTime") }}</dt>
          <dd>
            {{ shootTime || modified }}
            <span v-if="!shootTime" class="mi-hint">（{{ $t("photo.info.fileTime") }}）</span>
          </dd>
        </div>
        <div v-if="location" class="mi-row">
          <dt>{{ $t("photo.info.location") }}</dt>
          <dd>
            <span>{{ location }}</span>
            <ScButton variant="text" @click="emit('viewCity', item.city || item.province)">
              {{ $t("photo.action.viewCity") }}
            </ScButton>
          </dd>
        </div>
        <div v-if="coords" class="mi-row">
          <dt>{{ $t("photo.info.coords") }}</dt>
          <dd>{{ coords }}</dd>
        </div>
        <div v-if="resolution" class="mi-row">
          <dt>{{ $t("photo.info.resolution") }}</dt>
          <dd>{{ resolution }}</dd>
        </div>
        <div v-if="format || item.size" class="mi-row">
          <dt>{{ $t("photo.info.format") }} / {{ $t("photo.info.size") }}</dt>
          <dd>{{ [format, item.size ? formatSize(item.size) : ""].filter(Boolean).join(" · ") }}</dd>
        </div>
        <div v-if="Number(item.faceCount) > 0" class="mi-row">
          <dt>{{ $t("photo.info.people") }}</dt>
          <dd>
            <span>{{ item.faceCount }}</span>
            <ScButton variant="text" @click="emit('viewPerson')">
              {{ $t("photo.action.viewPerson") }}
            </ScButton>
          </dd>
        </div>
        <div v-if="item.errorMessage" class="mi-row">
          <dt>{{ $t("photo.info.parseError") }}</dt>
          <dd>{{ item.errorMessage }}</dd>
        </div>
        <div v-if="item.path" class="mi-row">
          <dt>{{ $t("photo.info.dir") }}</dt>
          <dd>
            <span class="mi-path" :title="item.path">{{ item.path }}</span>
            <ScButton variant="text" @click="emit('locateDir', item)">
              {{ $t("photo.action.locateDir") }}
            </ScButton>
          </dd>
        </div>
      </dl>

      <section v-if="exif.length" class="mi-section">
        <h4>{{ $t("photo.info.camera") }}</h4>
        <div class="mi-exif">
          <span v-for="field in exif" :key="field.label" class="mi-exif__item">{{ field.label }}: {{ field.value }}</span>
        </div>
      </section>

      <section v-if="autoTags.length" class="mi-section">
        <h4>{{ $t("photo.info.autoTags") }}</h4>
        <div class="mi-chips">
          <span v-for="tag in autoTags" :key="tag" class="mi-chip">{{ tag }}</span>
        </div>
      </section>

      <FileTagsEditor
        v-if="fileMetaCaps.tags && item.resId"
        :res-ids="[String(item.resId)]"
        :auto-tags="autoTags.map((namec) => ({ namec }))"
      />
      <FileRemarkEditor v-if="fileMetaCaps.remark && item.resId" :res-id="item.resId" />
    </div>
  </ScFullscreenDialog>
</template>

<style scoped>
.mi-body {
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 16px;
}

.mi-name {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.mi-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 0;
}

.mi-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 13px;
}

.mi-row dt {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.mi-row dd {
  display: flex;
  align-items: center;
  gap: 8px;
  justify-content: space-between;
  margin: 0;
  overflow-wrap: anywhere;
}

.mi-hint {
  color: var(--sc-on-surface-hint);
  font-size: 11px;
}

.mi-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mi-section h4 {
  margin: 0 0 8px;
  font-size: 13px;
  font-weight: 600;
}

.mi-exif,
.mi-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.mi-exif__item,
.mi-chip {
  padding: 4px 8px;
  border-radius: 5px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
