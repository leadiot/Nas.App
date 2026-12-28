<!-- 桌面端照片网格：自适应列数、缩略图 lazy、选择态、解析角标与行内弹出菜单。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { ref } from "vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { t } from "@/i18n";

const props = defineProps({
  photos: { type: Array, default: () => [] },
  selected: { type: Object, default: () => new Set() },
  selectMode: { type: Boolean, default: false },
  thumbUrl: { type: Function, required: true },
  fallbackUrl: { type: Function, required: true },
  parseStatus: { type: Function, required: true },
  /** 是否处于自建相册分组内（提供「移出相册」）。 */
  inAlbum: { type: Boolean, default: false },
  /** 角标 Map：resId -> { tagged, remark } */
  badges: { type: Object, default: () => ({}) },
});

const emit = defineEmits(["open", "select", "action"]);
const broken = ref(new Set());
const useFallback = ref(new Set());

function srcOf(item) {
  const id = String(item.resId ?? "");
  if (broken.value.has(id)) {
    return "";
  }
  if (useFallback.value.has(id)) {
    return props.fallbackUrl(id) || "";
  }
  return props.thumbUrl(id) || props.fallbackUrl(id);
}

function onImageError(item) {
  const id = String(item.resId ?? "");
  const first = props.thumbUrl(id);
  const fallback = props.fallbackUrl(id);
  if (first && fallback && first !== fallback && !useFallback.value.has(id)) {
    useFallback.value.add(id);
    return;
  }
  broken.value.add(id);
}

function menuItems(item) {
  const items = [
    { key: "info", labelKey: "photo.action.info" },
    { key: "addAlbum", labelKey: "photo.action.addAlbum" },
  ];
  if (props.inAlbum) {
    items.push({ key: "removeAlbum", labelKey: "photo.action.removeAlbum" });
  }
  if (fileMetaCaps.tags) {
    items.push({ key: "tags", labelKey: "photo.action.tags" });
  }
  if (fileMetaCaps.remark) {
    items.push({ key: "remark", labelKey: "photo.action.remark" });
  }
  items.push(
    { key: "share", labelKey: "photo.action.share" },
    { key: "wallpaper", labelKey: "photo.action.wallpaper" },
    { key: "delete", labelKey: "photo.action.delete" },
  );
  return items;
}

function onMenu(key, item) {
  emit("action", { key, item });
}

function onClick(item, index) {
  if (props.selectMode) {
    emit("select", String(item.resId));
  } else {
    emit("open", { item, index });
  }
}

function labelOf(item, index) {
  return item.name || `${t("photo.tab.all")} ${index + 1}`;
}

function isSelected(item) {
  return props.selected.has(String(item.resId));
}
</script>

<template>
  <div v-if="photos.length" class="photo-grid">
    <div
      v-for="(item, index) in photos"
      :key="String(item.resId)"
      class="photo-card"
      :class="{ 'photo-card--selected': isSelected(item) }"
      @click="onClick(item, index)"
    >
      <img
        v-if="srcOf(item)"
        class="photo-card__img"
        :src="srcOf(item)"
        :alt="labelOf(item, index)"
        loading="lazy"
        @error="onImageError(item)"
      />
      <span v-else class="photo-card__broken"><ScIcon name="image" /></span>

      <span
        v-if="selectMode"
        class="photo-card__check"
        :class="{ 'photo-card__check--on': isSelected(item) }"
        role="checkbox"
        :aria-checked="isSelected(item)"
        :aria-label="$t('photo.action.select')"
      >
        <ScIcon v-if="isSelected(item)" name="check" :size="16" />
      </span>

      <span class="photo-card__badges">
        <span v-if="parseStatus(item) === 'processing'" class="photo-card__badge">
          {{ $t("photo.status.processing") }}
        </span>
        <span v-else-if="parseStatus(item) === 'failed'" class="photo-card__badge photo-card__badge--error">
          {{ $t("photo.status.failed") }}
        </span>
        <ScIcon v-if="badges[String(item.resId)]?.tagged" name="label" class="photo-card__mark" />
        <ScIcon v-if="badges[String(item.resId)]?.remark" name="description" class="photo-card__mark" />
      </span>

      <div class="photo-card__menu" @click.stop>
        <ScPopupMenu
          :items="menuItems(item)"
          align="end"
          placement="top"
          @select="(key) => onMenu(key, item)"
        >
          <template #trigger="{ bind }">
            <ScButton v-bind="bind" variant="text" icon :aria-label="$t('common.field.actions')">
              <ScIcon name="more_vert" />
            </ScButton>
          </template>
        </ScPopupMenu>
      </div>

      <span class="photo-card__name" :title="labelOf(item, index)">{{ labelOf(item, index) }}</span>
    </div>
  </div>
</template>

<style scoped>
.photo-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
  gap: 10px;
}

.photo-card {
  position: relative;
  display: flex;
  flex-direction: column;
  aspect-ratio: 1 / 1;
  /* 不能 overflow: hidden：行内弹出菜单会被卡片裁剪，圆角改由内容自身承担。 */
  border: 2px solid transparent;
  border-radius: 8px;
  background: var(--sc-surface-variant);
  cursor: pointer;
  transition: border-color 150ms ease, transform 150ms ease;
}

.photo-card:hover,
.photo-card:focus-within {
  z-index: 20;
  border-color: var(--sc-primary-border);
}

/* 展开菜单的卡片抬到最上层，避免菜单被相邻卡片盖住 */
.photo-card:has(.sc-popup-menu__pop) {
  z-index: 30;
}

.photo-card--selected {
  border-color: var(--sc-primary);
}

.photo-card__img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  border-radius: 6px;
}

.photo-card__broken {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  color: var(--sc-on-surface-hint);
}

.photo-card__check {
  position: absolute;
  top: 6px;
  left: 6px;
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

.photo-card__check--on {
  border-color: var(--sc-primary);
  background: var(--sc-primary);
}

.photo-card__badges {
  position: absolute;
  top: 6px;
  right: 6px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  max-width: calc(100% - 48px);
}

.photo-card__badge {
  padding: 2px 6px;
  border-radius: 4px;
  background: rgba(0, 0, 0, 0.62);
  color: #fff;
  font-size: 10px;
  white-space: nowrap;
}

.photo-card__badge--error {
  background: rgba(180, 42, 42, 0.85);
}

.photo-card__mark {
  width: 16px;
  height: 16px;
  color: #fff;
  filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
}

.photo-card__menu {
  position: absolute;
  right: 4px;
  bottom: 24px;
  opacity: 0;
  transition: opacity 150ms ease;
}

.photo-card:hover .photo-card__menu,
.photo-card__menu:focus-within,
.photo-card:has(.sc-popup-menu__pop) .photo-card__menu {
  opacity: 1;
}

.photo-card__menu :deep(.sc-button) {
  min-width: 28px;
  min-height: 28px;
  padding: 0;
  background: rgba(0, 0, 0, 0.5);
  color: #fff;
}

.photo-card__name {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  border-radius: 0 0 6px 6px;
  padding: 14px 8px 5px;
  overflow: hidden;
  background: linear-gradient(transparent, rgba(0, 0, 0, 0.65));
  color: #fff;
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
