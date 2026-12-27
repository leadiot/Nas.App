<!-- 桌面端照片详情抽屉：后台解析结果 + 文件级 TAG/备注，支持地点与人物跳转。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, ref, watch } from "vue";
import { photoAutoTags } from "@/api";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { parseExifFields, photoLocationText, photoName } from "@/composables/usePhotoActions";
import { formatDateTime, formatSize } from "@/utils/format";
import FileMetaPanel from "@/views/desktop/file/FileMetaPanel.vue";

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
const format = computed(() => {
  const name = photoName(item.value);
  return name.split(".").pop()?.toUpperCase() ?? "";
});
const resolution = computed(() => {
  const w = Number(item.value?.width) || 0;
  const h = Number(item.value?.height) || 0;
  return w && h ? `${w} × ${h}` : "";
});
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
  <ScDialog
    v-model:open="open"
    :title="$t('photo.info.title')"
    width="520px"
    @close="open = false"
  >
    <div v-if="item" class="pi-body">
      <p class="pi-name">{{ photoName(item) }}</p>

      <dl class="pi-list">
        <div v-if="shootTime || modified" class="pi-row">
          <dt>{{ $t("photo.info.shootTime") }}</dt>
          <dd>
            {{ shootTime || modified }}
            <span v-if="!shootTime" class="pi-hint">（{{ $t("photo.info.fileTime") }}）</span>
          </dd>
        </div>
        <div v-if="location" class="pi-row">
          <dt>{{ $t("photo.info.location") }}</dt>
          <dd class="pi-link-row">
            <span>{{ location }}</span>
            <ScButton variant="text" @click="emit('viewCity', item.city || item.province)">
              {{ $t("photo.action.viewCity") }}
            </ScButton>
          </dd>
        </div>
        <div v-if="coords" class="pi-row">
          <dt>{{ $t("photo.info.coords") }}</dt>
          <dd>{{ coords }}</dd>
        </div>
        <div v-if="resolution" class="pi-row">
          <dt>{{ $t("photo.info.resolution") }}</dt>
          <dd>{{ resolution }}</dd>
        </div>
        <div v-if="format || item.size" class="pi-row">
          <dt>{{ $t("photo.info.format") }} / {{ $t("photo.info.size") }}</dt>
          <dd>{{ [format, item.size ? formatSize(item.size) : ""].filter(Boolean).join(" · ") }}</dd>
        </div>
        <div v-if="Number(item.faceCount) > 0" class="pi-row">
          <dt>{{ $t("photo.info.people") }}</dt>
          <dd class="pi-link-row">
            <span>{{ item.faceCount }}</span>
            <ScButton variant="text" @click="emit('viewPerson')">
              {{ $t("photo.action.viewPerson") }}
            </ScButton>
          </dd>
        </div>
        <div v-if="item.errorMessage" class="pi-row">
          <dt>{{ $t("photo.info.parseError") }}</dt>
          <dd>{{ item.errorMessage }}</dd>
        </div>
        <div v-if="item.path" class="pi-row">
          <dt>{{ $t("photo.info.dir") }}</dt>
          <dd class="pi-link-row">
            <span class="pi-path" :title="item.path">{{ item.path }}</span>
            <ScButton variant="text" @click="emit('locateDir', item)">
              {{ $t("photo.action.locateDir") }}
            </ScButton>
          </dd>
        </div>
      </dl>

      <section v-if="exif.length" class="pi-section">
        <h4>{{ $t("photo.info.camera") }}</h4>
        <div class="pi-exif">
          <span v-for="field in exif" :key="field.label" class="pi-exif__item">
            {{ field.label }}: {{ field.value }}
          </span>
        </div>
      </section>

      <section v-if="autoTags.length" class="pi-section">
        <h4>{{ $t("photo.info.autoTags") }}</h4>
        <div class="pi-chips">
          <span v-for="tag in autoTags" :key="tag" class="pi-chip">{{ tag }}</span>
        </div>
      </section>

      <FileMetaPanel
        v-if="fileMetaCaps.tags || fileMetaCaps.remark"
        :res-id="item.resId"
        :auto-tags="autoTags.map((namec) => ({ namec }))"
      />
    </div>

    <template #actions>
      <ScButton type="primary" @click="open = false">{{ $t("common.action.close") }}</ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.pi-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-height: 62vh;
  overflow-y: auto;
}

.pi-name {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.pi-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
}

.pi-row {
  display: grid;
  grid-template-columns: 120px 1fr;
  gap: 8px;
  font-size: 13px;
}

.pi-row dt {
  color: var(--sc-on-surface-hint);
}

.pi-row dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.pi-hint {
  color: var(--sc-on-surface-hint);
  font-size: 11px;
}

.pi-link-row {
  display: flex;
  align-items: center;
  gap: 8px;
  justify-content: space-between;
}

.pi-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pi-section h4 {
  margin: 0 0 8px;
  font-size: 13px;
  font-weight: 600;
}

.pi-exif,
.pi-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.pi-exif__item,
.pi-chip {
  padding: 3px 8px;
  border-radius: 4px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
