<!-- 移动端照片网格：3 列缩略图、lazy、选择态、解析角标与长按动作。 -->
<script setup>
import ScCheckbox from "@/components/ScCheckbox.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScThumbnail from "@/components/ScThumbnail.vue";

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
let pressTimer = null;
let pressPoint = null;
let suppressClick = false;

function thumbSrc(item) {
  const id = String(item.resId ?? "");
  return props.thumbUrl(id) || props.fallbackUrl(id) || "";
}

function thumbFallback(item) {
  const id = String(item.resId ?? "");
  const first = props.thumbUrl(id) || "";
  const second = props.fallbackUrl(id) || "";
  return first && second && first !== second ? second : "";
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
      <ScThumbnail
        class="mp-card__img"
        :src="thumbSrc(item)"
        :fallback="thumbFallback(item)"
        :alt="item.name || ''"
      />

      <ScCheckbox
        v-if="selectMode"
        class="mp-card__check"
        :checked="isSelected(item)"
        :aria-label="$t('photo.action.select')"
        @click.stop="onClick(item, index)"
      />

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
  gap: 6px;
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
}

.mp-card__check.mp-card__check {
  position: absolute;
  top: 4px;
  left: 4px;
  box-sizing: border-box;
  width: 24px;
  height: 24px;
  padding: 2px;
  border-radius: var(--sc-radius-sm);
  background: rgba(0, 0, 0, 0.45);
  filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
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
