<!-- 移动端照片网格：3 列缩略图、lazy、选择态、解析角标与长按动作。 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import { reactive } from "vue";

const props = defineProps({
  photos: { type: Array, default: () => [] },
  selected: { type: Object, default: () => new Set() },
  selectMode: { type: Boolean, default: false },
  thumbUrl: { type: Function, required: true },
  fallbackUrl: { type: Function, required: true },
  parseStatus: { type: Function, required: true },
  badges: { type: Object, default: () => ({}) },
});

const emit = defineEmits(["open", "select", "longpress"]);
const broken = reactive(new Set());
const useFallback = reactive(new Set());
let pressTimer = null;
let pressPoint = null;
let suppressClick = false;

function srcOf(item) {
  const id = String(item.resId ?? "");
  if (broken.has(id)) {
    return "";
  }
  if (useFallback.has(id)) {
    return props.fallbackUrl(id) || "";
  }
  return props.thumbUrl(id) || props.fallbackUrl(id);
}

function onImageError(item) {
  const id = String(item.resId ?? "");
  const first = props.thumbUrl(id);
  const fallback = props.fallbackUrl(id);
  if (first && fallback && first !== fallback && !useFallback.has(id)) {
    useFallback.add(id);
    return;
  }
  broken.add(id);
}

function cancelPress() {
  clearTimeout(pressTimer);
  pressTimer = null;
  pressPoint = null;
}

function startPress(item, event) {
  cancelPress();
  const point = event.touches?.[0] ?? event;
  pressPoint = { x: point.clientX, y: point.clientY };
  pressTimer = setTimeout(() => {
    pressTimer = null;
    suppressClick = true;
    emit("longpress", item);
  }, 450);
}

function movePress(event) {
  if (!pressPoint) return;
  const point = event.touches?.[0] ?? event;
  if (Math.abs(point.clientX - pressPoint.x) > 10 || Math.abs(point.clientY - pressPoint.y) > 10) {
    cancelPress();
  }
}

function onClick(item, index) {
  if (suppressClick) {
    suppressClick = false;
    return;
  }
  if (props.selectMode) {
    emit("select", String(item.resId));
  } else {
    emit("open", { item, index });
  }
}

function isSelected(item) {
  return props.selected.has(String(item.resId));
}
</script>

<template>
  <div class="mp-grid" @pointermove="movePress">
    <div
      v-for="(item, index) in photos"
      :key="String(item.resId)"
      class="mp-card"
      :class="{ 'mp-card--selected': isSelected(item) }"
      @click="onClick(item, index)"
      @pointerdown="startPress(item, $event)"
      @pointerup="cancelPress"
      @pointerleave="cancelPress"
      @pointercancel="cancelPress"
    >
      <img
        v-if="srcOf(item)"
        class="mp-card__img"
        :src="srcOf(item)"
        :alt="item.name || ''"
        loading="lazy"
        @error="onImageError(item)"
      />
      <span v-else class="mp-card__broken"><ScIcon name="image" /></span>

      <span
        v-if="selectMode"
        class="mp-card__check"
        :class="{ 'mp-card__check--on': isSelected(item) }"
        role="checkbox"
        :aria-checked="isSelected(item)"
        :aria-label="$t('photo.action.select')"
      >
        <ScIcon v-if="isSelected(item)" name="check" :size="16" />
      </span>

      <span class="mp-card__badges">
        <span v-if="parseStatus(item) === 'processing'" class="mp-card__badge">{{ $t("photo.status.processing") }}</span>
        <span v-else-if="parseStatus(item) === 'failed'" class="mp-card__badge mp-card__badge--error">{{ $t("photo.status.failed") }}</span>
        <ScIcon v-if="badges[String(item.resId)]?.tagged" name="label" class="mp-card__mark" />
        <ScIcon v-if="badges[String(item.resId)]?.remark" name="description" class="mp-card__mark" />
      </span>
    </div>
  </div>
</template>

<style scoped>
.mp-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
}

.mp-card {
  position: relative;
  aspect-ratio: 1 / 1;
  overflow: hidden;
  border: 2px solid transparent;
  border-radius: 6px;
  background: var(--sc-surface-variant);
  user-select: none;
  -webkit-user-select: none;
}

.mp-card--selected {
  border-color: var(--sc-primary);
}

.mp-card__img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.mp-card__broken {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--sc-on-surface-hint);
}

.mp-card__check {
  position: absolute;
  top: 4px;
  left: 4px;
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 1.5px solid #fff;
  border-radius: 4px;
  background: rgba(0, 0, 0, 0.36);
  color: #fff;
  filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
}

.mp-card__check--on {
  border-color: var(--sc-primary);
  background: var(--sc-primary);
}

.mp-card__badges {
  position: absolute;
  top: 4px;
  right: 4px;
  display: inline-flex;
  align-items: center;
  gap: 3px;
}

.mp-card__badge {
  padding: 1px 4px;
  border-radius: 3px;
  background: rgba(0, 0, 0, 0.62);
  color: #fff;
  font-size: 9px;
  white-space: nowrap;
}

.mp-card__badge--error {
  background: rgba(180, 42, 42, 0.85);
}

.mp-card__mark {
  width: 14px;
  height: 14px;
  color: #fff;
  filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
}
</style>
