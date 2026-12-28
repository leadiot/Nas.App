<!-- 桌面端照片解析信息内容：供独立照片信息对话框与查看器信息侧栏共用，不含标签/备注编辑。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, ref, watch } from "vue";
import { photoAutoTags } from "@/api";
import { parseExifFields, photoLocationText, photoName } from "@/composables/usePhotoActions";
import { formatDateTime, formatSize } from "@/utils/format";

const props = defineProps({
  item: { type: Object, default: null },
});
const emit = defineEmits(["viewLocation", "viewPerson", "locateDir"]);

const autoTags = ref([]);
const item = computed(() => props.item ?? null);
// 弹层预览会把 path 用作图片地址，服务器目录另存 photoPath；独立信息对话框仍直接用 path。
const photoPath = computed(() => String(item.value?.photoPath ?? item.value?.path ?? ""));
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

function onViewLocation() {
  emit("viewLocation", {
    location: String(item.value?.location ?? "").trim(),
    locationId: String(item.value?.locationId ?? ""),
  });
}

watch(
  () => [item.value?.id, item.value?.resId],
  async ([id, resId]) => {
    const key = id || resId;
    if (!key) {
      autoTags.value = [];
      return;
    }
    autoTags.value = await photoAutoTags(key).catch(() => []);
  },
  { immediate: true },
);
</script>

<template>
  <div v-if="item" class="pic-body">
    <p class="pic-name">{{ photoName(item) }}</p>

    <dl class="pic-list">
      <div v-if="shootTime || modified" class="pic-row">
        <dt>{{ $t("photo.info.shootTime") }}</dt>
        <dd>
          {{ shootTime || modified }}
          <span v-if="!shootTime" class="pic-hint">（{{ $t("photo.info.fileTime") }}）</span>
        </dd>
      </div>
      <div v-if="location" class="pic-row">
        <dt>{{ $t("photo.info.location") }}</dt>
        <dd class="pic-link-row">
          <span>{{ location }}</span>
          <ScButton v-if="item.location" variant="text" @click="onViewLocation">
            {{ $t("photo.action.viewLocation") }}
          </ScButton>
        </dd>
      </div>
      <div v-if="coords" class="pic-row">
        <dt>{{ $t("photo.info.coords") }}</dt>
        <dd>{{ coords }}</dd>
      </div>
      <div v-if="resolution" class="pic-row">
        <dt>{{ $t("photo.info.resolution") }}</dt>
        <dd>{{ resolution }}</dd>
      </div>
      <div v-if="format || item.size" class="pic-row">
        <dt>{{ $t("photo.info.format") }} / {{ $t("photo.info.size") }}</dt>
        <dd>{{ [format, item.size ? formatSize(item.size) : ""].filter(Boolean).join(" · ") }}</dd>
      </div>
      <div v-if="Number(item.faceCount) > 0" class="pic-row">
        <dt>{{ $t("photo.info.people") }}</dt>
        <dd class="pic-link-row">
          <span>{{ item.faceCount }}</span>
          <ScButton variant="text" @click="emit('viewPerson')">
            {{ $t("photo.action.viewPerson") }}
          </ScButton>
        </dd>
      </div>
      <div v-if="item.errorMessage" class="pic-row">
        <dt>{{ $t("photo.info.parseError") }}</dt>
        <dd>{{ item.errorMessage }}</dd>
      </div>
      <div v-if="photoPath" class="pic-row">
        <dt>{{ $t("photo.info.dir") }}</dt>
        <dd class="pic-link-row">
          <span class="pic-path" :title="photoPath">{{ photoPath }}</span>
          <ScButton variant="text" @click="emit('locateDir', item)">
            {{ $t("photo.action.locateDir") }}
          </ScButton>
        </dd>
      </div>
    </dl>

    <section v-if="exif.length" class="pic-section">
      <h4>{{ $t("photo.info.camera") }}</h4>
      <div class="pic-exif">
        <span v-for="field in exif" :key="field.label" class="pic-exif__item">
          {{ field.label }}: {{ field.value }}
        </span>
      </div>
    </section>

    <section v-if="autoTags.length" class="pic-section">
      <h4>{{ $t("photo.info.autoTags") }}</h4>
      <div class="pic-chips">
        <span v-for="tag in autoTags" :key="tag" class="pic-chip">{{ tag }}</span>
      </div>
    </section>
  </div>
</template>

<style scoped>
.pic-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.pic-name {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.pic-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
}

.pic-row {
  display: grid;
  grid-template-columns: 120px 1fr;
  gap: 8px;
  font-size: 13px;
}

.pic-row dt {
  color: var(--sc-on-surface-hint);
}

.pic-row dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.pic-hint {
  color: var(--sc-on-surface-hint);
  font-size: 11px;
}

.pic-link-row {
  display: flex;
  align-items: center;
  gap: 8px;
  justify-content: space-between;
}

.pic-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pic-section h4 {
  margin: 0 0 8px;
  font-size: 13px;
  font-weight: 600;
}

.pic-exif,
.pic-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.pic-exif__item,
.pic-chip {
  padding: 3px 8px;
  border-radius: 4px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
