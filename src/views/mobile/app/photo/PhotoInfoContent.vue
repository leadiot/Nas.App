<!-- 移动端照片解析信息内容：供独立照片信息全屏页与查看器信息侧栏共用，不含标签/备注编辑。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import { computed, ref, watch } from "vue";
import { photoAutoTags } from "@/api";
import { parseExifFields, photoLocationText, photoName } from "@/composables/usePhotoActions";
import { formatDateTime, formatSize } from "@/utils/format";

const props = defineProps({
  item: { type: Object, default: null },
});
const emit = defineEmits(["viewLocation", "viewPerson", "locateDir"]);

const autoTags = ref([]);
const exifOpen = ref(false);
const item = computed(() => props.item ?? null);
// 查看器会把 path 用作图片地址，服务器虚拟路径另存 photoPath；独立信息对话框仍直接用 path。
const photoPath = computed(() => {
  const path = String(item.value?.photoPath ?? item.value?.path ?? "").trim();
  return /^https?:\/\//i.test(path) ? "" : path;
});
const exif = computed(() => parseExifFields(item.value?.exifJson));
const location = computed(() => photoLocationText(item.value));
const shootTime = computed(() => {
  const value = Number(item.value?.shootTime) || 0;
  return value > 0 ? formatDateTime(value) : "";
});
const modified = computed(() => {
  const times = String(item.value?.updateTimes ?? "").trim();
  if (times) {
    return times;
  }
  const value = Number(item.value?.updateTime) || 0;
  return value > 0 ? formatDateTime(value) : "";
});
const resolution = computed(() => {
  const w = Number(item.value?.width) || 0;
  const h = Number(item.value?.height) || 0;
  return w && h ? `${w} × ${h}` : "";
});
const format = computed(() => {
  const name = photoName(item.value);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toUpperCase() : "";
});
const sizeText = computed(() => {
  const value = Number(item.value?.size) || 0;
  return value > 0 ? formatSize(value) : "";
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
    exifOpen.value = false;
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
      <div v-if="shootTime" class="pic-row">
        <dt>{{ $t("photo.info.shootTime") }}</dt>
        <dd>{{ shootTime }}</dd>
      </div>
      <div v-if="modified" class="pic-row">
        <dt>{{ $t("photo.info.fileTime") }}</dt>
        <dd>{{ modified }}</dd>
      </div>
      <div v-if="location" class="pic-row">
        <dt>{{ $t("photo.info.location") }}</dt>
        <dd class="pic-stack">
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
      <div v-if="format" class="pic-row">
        <dt>{{ $t("photo.info.format") }}</dt>
        <dd>{{ format }}</dd>
      </div>
      <div v-if="sizeText" class="pic-row">
        <dt>{{ $t("photo.info.size") }}</dt>
        <dd>{{ sizeText }}</dd>
      </div>
      <div v-if="Number(item.faceCount) > 0" class="pic-row">
        <dt>{{ $t("photo.info.people") }}</dt>
        <dd class="pic-stack">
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
        <dd class="pic-stack">
          <span class="pic-path" :title="photoPath">{{ photoPath }}</span>
          <ScButton variant="text" @click="emit('locateDir', item)">
            {{ $t("photo.action.locateDir") }}
          </ScButton>
        </dd>
      </div>
    </dl>

    <section v-if="exif.length" class="pic-section">
      <button
        type="button"
        class="pic-exif__toggle"
        :aria-expanded="exifOpen"
        @click="exifOpen = !exifOpen"
      >
        <span class="pic-exif__title">{{ $t("photo.info.exif") }}</span>
        <span class="pic-exif__count">{{ exif.length }}</span>
        <ScIcon
          name="chevron_right"
          :size="16"
          class="pic-exif__arrow"
          :class="{ 'is-open': exifOpen }"
        />
      </button>
      <dl v-if="exifOpen" class="pic-list pic-exif__list">
        <div v-for="(field, index) in exif" :key="index" class="pic-row">
          <dt>{{ field.label }}</dt>
          <dd>{{ field.value }}</dd>
        </div>
      </dl>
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
  gap: 20px;
}

.pic-name {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.pic-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 0;
}

/* 与桌面端信息区一致：左标签、右内容两列对齐，窄屏用更紧凑的标签列宽。 */
.pic-row {
  display: grid;
  grid-template-columns: 92px 1fr;
  gap: 8px;
  align-items: start;
  font-size: 13px;
}

.pic-row dt {
  color: var(--sc-on-surface-hint);
}

.pic-row dd {
  margin: 0;
  overflow-wrap: anywhere;
}

/* 动作按钮换行左对齐，避免与地点或长路径挤在同一行。 */
.pic-stack {
  display: flex;
  align-items: flex-start;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.pic-path {
  display: block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pic-section h4 {
  margin: 0 0 8px;
  font-size: 13px;
  font-weight: 600;
}

.pic-exif__toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 6px 0;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 14px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}

.pic-exif__title {
  flex: 1;
}

.pic-exif__count {
  padding: 1px 8px;
  border-radius: 10px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  font-weight: 500;
}

.pic-exif__arrow {
  transition: transform 0.16s ease;
}

.pic-exif__arrow.is-open {
  transform: rotate(90deg);
}

.pic-exif__list {
  margin-top: 8px;
}

.pic-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.pic-chip {
  padding: 4px 8px;
  border-radius: 5px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
